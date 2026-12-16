use anyhow::{Context, Result};
use relm4::Sender;
use std::pin::Pin;

use rook_core::clients::{self};
use rook_core::session::Session;

use crate::app::AppMsg;

type BoxFut<'a, T> = Pin<Box<dyn Future<Output = Result<T>> + Send + 'a>>;

/// Fetches the latest mail subjects in a background thread and sends the
/// result (or the error) back to the UI.
pub fn fetch_email_subjects(tx: Sender<AppMsg>, mut session: Session) {
    relm4::spawn(async move {
        let msg = match fetch_subjects(&tx, &mut session).await {
            Ok(titles) => AppMsg::MailsLoaded(titles),
            Err(e) => AppMsg::ConnectionFailed(format!("{e:#}")),
        };
        let _ = tx.send(msg);
    });
}

pub async fn connect_client(client_name: &str) -> Result<Session> {
    let client = clients::get(client_name).expect("client with this name should exist");
    // TODO: test with vars undefined
    let client_id =
        std::env::var(client.client_id_env()).context("GMAIL_CLIENT_ID env var undefined")?;
    let client_secret = std::env::var(client.client_secret_env())
        .context("GMAIL_CLIENT_SECRET env var undefined")?;
    // TODO: run it async, with fetch_subjects
    let session = client
        .auth(&client_id, &client_secret)
        .await
        .context("client auth failed")?;
    Ok(session)
}

async fn request_refresh(tx: &Sender<AppMsg>, name: &str) -> anyhow::Result<Session> {
    let (reply, recv) = tokio::sync::oneshot::channel();
    tx.send(AppMsg::RefreshSession {
        name: name.to_owned(),
        reply,
    })
    .map_err(|_| anyhow::anyhow!("app dropped"))?;
    // TODO: errors here
    recv.await.context("refresh canceled")?
}

pub async fn api_call<T>(
    tx: &Sender<AppMsg>,
    session: &mut Session,
    mut call: impl for<'s> FnMut(&'s Session) -> BoxFut<'s, T>,
) -> Result<T> {
    match call(session).await {
        Ok(v) => Ok(v),
        Err(e) if is_401(&e) => {
            *session = request_refresh(tx, session.name()).await?;
            call(session).await
        }
        Err(e) => Err(e),
    }
}

fn is_401(error: &anyhow::Error) -> bool {
    // TODO: better test
    error.to_string().contains("401")
}

async fn fetch_subjects(tx: &Sender<AppMsg>, session: &mut Session) -> Result<Vec<String>> {
    let client = clients::from_session(session);
    // TODO: show the "connecting..." here too, common code?
    let mails = api_call(tx, session, |s| client.list_messages(s, 10)).await?;

    Ok(mails
        .into_iter()
        .map(|mail| {
            let mut from = "(no author)".to_string();
            if let Some(author) = mail.from {
                from = format!(
                    "{} ({})",
                    author.name.unwrap_or("test".to_string()),
                    author.address
                );
            }
            if mail.subject.is_empty() {
                "(no subject)".to_string()
            } else {
                format!("{} {}", mail.subject, from)
            }
        })
        .collect())
}
