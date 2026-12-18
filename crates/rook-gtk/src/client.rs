use anyhow::{Context, Result};
use relm4::{AsyncComponentSender, Sender};
use rook_core::mail::Email;
use std::pin::Pin;

use rook_core::clients::{self};
use rook_core::session::Session;

use crate::App;
use crate::app::AppCmd;

type BoxFut<'a, T> = Pin<Box<dyn Future<Output = Result<T>> + Send + 'a>>;

/// Fetches the latest mail subjects in a background thread and sends the
/// result (or the error) back to the UI.
pub fn fetch_email_list(sender: AsyncComponentSender<App>, session: Session) {
    command(&sender, session, |tx, mut session| async move {
        match fetch_emails(&tx, &mut session).await {
            Ok(list) => AppCmd::MailsLoaded(list),
            Err(e) => AppCmd::ConnectionFailed(format!("{e:#}")),
        }
    });
}

pub fn connect_and_fetch_email_list(sender: AsyncComponentSender<App>, client_name: String) {
    command(&sender, client_name, |tx, client_name| async move {
        let mut session = match connect_client(&client_name).await {
            Ok(session) => session,
            Err(e) => return AppCmd::ConnectionFailed(format!("{e:#}")),
        };
        let _ = tx.send(AppCmd::ClientConnected(session.clone()));
        match fetch_emails(&tx, &mut session).await {
            Ok(list) => AppCmd::MailsLoaded(list),
            Err(e) => AppCmd::ConnectionFailed(format!("{e:#}")),
        }
    });
}

fn command<F, Fut, Arg>(sender: &AsyncComponentSender<App>, arg: Arg, f: F)
where
    F: FnOnce(Sender<AppCmd>, Arg) -> Fut + Send + 'static,
    Fut: Future<Output = AppCmd> + Send,
    Arg: Send + 'static,
{
    let tx = sender.command_sender().clone();
    sender.oneshot_command(async move { f(tx, arg).await });
}

async fn connect_client(client_name: &str) -> Result<Session> {
    let client = clients::get(client_name).expect("client with this name should exist");
    // TODO: test with vars undefined
    let client_id =
        std::env::var(client.client_id_env()).context("GMAIL_CLIENT_ID env var undefined")?;
    let client_secret = std::env::var(client.client_secret_env())
        .context("GMAIL_CLIENT_SECRET env var undefined")?;
    let session = client
        .auth(&client_id, &client_secret)
        .await
        .context("client auth failed")?;
    Ok(session)
}

async fn request_refresh(tx: &Sender<AppCmd>, session: &mut Session) -> anyhow::Result<()> {
    let client = clients::from_session(session);
    session.refresh(client.token_url().to_owned()).await?;
    tx.send(AppCmd::RefreshedSession(session.clone()))
        .map_err(|_| anyhow::anyhow!("app dropped"))
}

async fn api_call<T>(
    tx: &Sender<AppCmd>,
    session: &mut Session,
    mut call: impl for<'s> FnMut(&'s Session) -> BoxFut<'s, T>,
) -> Result<T> {
    match call(session).await {
        Ok(v) => Ok(v),
        Err(e) if is_401(&e) => {
            request_refresh(tx, session).await?;
            call(session).await
        }
        Err(e) => Err(e),
    }
}

fn is_401(error: &anyhow::Error) -> bool {
    // TODO: better test
    error.to_string().contains("401")
}

async fn fetch_emails(tx: &Sender<AppCmd>, session: &mut Session) -> Result<Vec<Email>> {
    let client = clients::from_session(session);
    // TODO: show the "connecting..." here too, common code?
    let mails = api_call(tx, session, |s| client.list_messages(s, 10)).await?;
    Ok(mails)
}
