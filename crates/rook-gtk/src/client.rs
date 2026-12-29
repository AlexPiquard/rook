use anyhow::{Context, Result};
use relm4::{AsyncComponentSender, Sender};
use rook_core::filter::Filter;
use rook_core::mail::Folder;
use std::pin::Pin;

use rook_core::clients::{self, MailClient};
use rook_core::session::Session;

use crate::app::AppCmd;
use crate::{App, sidebar};

type BoxFut<'a, T> = Pin<Box<dyn Future<Output = Result<T>> + Send + 'a>>;

pub fn fetch_threads(
    sender: AsyncComponentSender<App>,
    session: Session,
    filter: Option<Filter>,
    folders: Vec<Folder>,
) {
    command(&sender, session, move |tx, mut session| async move {
        fetch_folders_and_threads(tx, &mut session, filter, folders).await
    });
}

pub fn connect_and_fetch_threads(sender: AsyncComponentSender<App>, client_name: String) {
    command(&sender, client_name, |tx, client_name| async move {
        let mut session = match connect_client(&client_name).await {
            Ok(session) => session,
            Err(e) => return AppCmd::ConnectionFailed(format!("{e:#}")),
        };
        let _ = tx.send(AppCmd::ClientConnected(session.clone()));
        fetch_folders_and_threads(
            tx,
            &mut session,
            Some(sidebar::DEFAULT_FILTER.clone()),
            Vec::new(),
        )
        .await
    });
}

async fn fetch_folders_and_threads(
    tx: Sender<AppCmd>,
    session: &mut Session,
    filter: Option<Filter>,
    folders: Vec<Folder>,
) -> AppCmd {
    let folders = if folders.is_empty() {
        match get(&tx, session, (), |s, c, _| c.list_folders(s)).await {
            Ok(folders) => folders,
            Err(e) => return AppCmd::ConnectionFailed(format!("{e:#}")),
        }
    } else {
        folders
    };
    match get(&tx, session, &folders, |s, c, f| {
        c.list_threads(s, 25, filter.clone(), f)
    })
    .await
    {
        Ok(threads) => AppCmd::Loaded { threads, folders },
        Err(e) => AppCmd::ConnectionFailed(format!("{e:#}")),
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
    if let Err(e) = session.refresh(client.token_url().to_owned()).await {
        // TODO: tell back to connectionfailed and ask to login again (another view?)
        // TODO: add a "valid/expired" attribute du session? and check expiration of refresh token earlier
    }
    let _ = tx.send(AppCmd::RefreshedSession(session.clone()));
    Ok(())
}

async fn api_call<Arg, T>(
    tx: &Sender<AppCmd>,
    session: &mut Session,
    arg: Arg,
    mut call: impl for<'s> FnMut(&'s Session, &'s Arg) -> BoxFut<'s, T>,
) -> Result<T> {
    match call(session, &arg).await {
        Ok(v) => Ok(v),
        Err(e) if clients::is_unauthorized(&e) => {
            request_refresh(tx, session).await?;
            call(session, &arg).await
        }
        Err(e) => Err(e),
    }
}

async fn get<Arg, T>(
    tx: &Sender<AppCmd>,
    session: &mut Session,
    arg: Arg,
    mut call: impl for<'s> FnMut(&'s Session, &'s dyn MailClient, &'s Arg) -> BoxFut<'s, T>,
) -> Result<T> {
    let client = clients::from_session(session);
    let result = api_call(tx, session, arg, |s, a| call(s, client, a)).await?;
    Ok(result)
}
