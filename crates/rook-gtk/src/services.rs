use relm4::{AsyncComponentSender, Sender};
use rook_core::filter::Filter;
use rook_core::mail::Label;
use std::pin::Pin;

use rook_core::clients::{self, ClientError, MailClient};
use rook_core::session::{Session, SessionError};

use crate::App;
use crate::app::AppCmd;

type BoxFut<'a, T> = Pin<Box<dyn Future<Output = Result<T, ClientError>> + Send + 'a>>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ServiceError {
    ReauthRequired,
    MissingEnv(String),
    Other(String),
}

pub fn fetch_threads(
    sender: AsyncComponentSender<App>,
    session: Session,
    filter: Option<Filter>,
    labels: Vec<Label>,
) {
    command(&sender, session, move |tx, mut session| async move {
        fetch_labels_and_threads(tx, &mut session, filter, labels).await
    });
}

pub fn connect_and_fetch_threads(
    sender: AsyncComponentSender<App>,
    client_name: String,
    session: Option<Session>,
    filter: Option<Filter>,
) {
    command(&sender, client_name, |tx, client_name| async move {
        let mut session = match connect_client(&client_name, session).await {
            Ok(session) => session,
            Err(e) => return AppCmd::ConnectionFailed(e),
        };
        let _ = tx.send(AppCmd::ClientConnected(session.clone()));
        fetch_labels_and_threads(tx, &mut session, filter, Vec::new()).await
    });
}

async fn fetch_labels_and_threads(
    tx: Sender<AppCmd>,
    session: &mut Session,
    filter: Option<Filter>,
    labels: Vec<Label>,
) -> AppCmd {
    let labels = if labels.is_empty() {
        match get(&tx, session, (), |s, c, _| c.list_labels(s)).await {
            Ok(labels) => labels,
            Err(e) => return AppCmd::ConnectionFailed(e),
        }
    } else {
        labels
    };
    match get(&tx, session, &labels, |s, c, f| {
        c.list_threads(s, 25, filter.clone(), f)
    })
    .await
    {
        Ok(threads) => AppCmd::Loaded { threads, labels },
        Err(e) => AppCmd::ConnectionFailed(e),
    }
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

async fn connect_client(
    client_name: &str,
    session: Option<Session>,
) -> Result<Session, ServiceError> {
    let client = clients::get(client_name).expect("client with this name should exist");
    // TODO: test with vars undefined
    let client_id = std::env::var(client.client_id_env())
        .map_err(|_| ServiceError::MissingEnv("GMAIL_CLIENT_ID".to_string()))?;
    let client_secret = std::env::var(client.client_secret_env())
        .map_err(|_| ServiceError::MissingEnv("GMAIL_CLIENT_SECRET".to_string()))?;
    let session = client
        .auth(session, &client_id, &client_secret)
        .await
        .map_err(|e| ServiceError::Other(e.to_string()))?;
    Ok(session)
}

async fn request_refresh(tx: &Sender<AppCmd>, session: &mut Session) -> Result<(), ServiceError> {
    let client = clients::from_session(session);
    match session.refresh(client.token_url().to_owned()).await {
        Ok(_) => {
            let _ = tx.send(AppCmd::RefreshedSession(session.clone()));
            Ok(())
        }
        Err(SessionError::ReauthRequired) => Err(ServiceError::ReauthRequired),
        Err(other) => Err(ServiceError::Other(other.to_string())),
    }
}

async fn api_call<Arg, T>(
    tx: &Sender<AppCmd>,
    session: &mut Session,
    arg: Arg,
    mut call: impl for<'s> FnMut(&'s Session, &'s Arg) -> BoxFut<'s, T>,
) -> Result<T, ServiceError> {
    match call(session, &arg).await {
        Ok(v) => Ok(v),
        Err(e) if clients::is_unauthorized(&e) => {
            request_refresh(tx, session).await?;
            call(session, &arg)
                .await
                .map_err(|e| ServiceError::Other(e.to_string()))
        }
        Err(e) => Err(ServiceError::Other(e.to_string())),
    }
}

async fn get<Arg, T>(
    tx: &Sender<AppCmd>,
    session: &mut Session,
    arg: Arg,
    mut call: impl for<'s> FnMut(&'s Session, &'s dyn MailClient, &'s Arg) -> BoxFut<'s, T>,
) -> Result<T, ServiceError> {
    let client = clients::from_session(session);
    let result = api_call(tx, session, arg, |s, a| call(s, client, a)).await?;
    Ok(result)
}
