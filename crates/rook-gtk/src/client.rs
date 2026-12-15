use anyhow::{Context, Result};
use relm4::Sender;

use rook_core::clients::{self};
use rook_core::session::Session;

use crate::app::AppMsg;

/// Fetches the latest mail subjects in a background thread and sends the
/// result (or the error) back to the UI.
pub fn fetch_email_subjects(tx: Sender<AppMsg>, mut session: Session) {
    relm4::spawn(async move {
        let msg = match fetch_subjects(&mut session).await {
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

async fn fetch_subjects(session: &mut Session) -> Result<Vec<String>> {
    let client = clients::from_session(session);
    let mails = match client.list_messages(session, 10).await {
        Ok(mails) => mails,
        Err(e) if e.to_string().contains("401") => {
            // TODO: show the "connecting..." here too, common code?
            // TODO: the 401 test is bad
            client.refresh(session).await?;
            client.list_messages(session, 10).await?
        }
        Err(e) => return Err(e),
    };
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
