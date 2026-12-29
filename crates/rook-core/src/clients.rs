use std::sync::OnceLock;
use std::time::Duration;

use anyhow::{Context, Result};
use async_trait::async_trait;
use reqwest::tls::Version;

use crate::filter::Filter;
use crate::mail::{Folder, Message};
use crate::session::Session;
use crate::thread::Thread;

pub mod gmail;

#[async_trait]
pub trait MailClient: Send + Sync {
    fn client_name(&self) -> &'static str;
    fn auth_url(&self) -> &'static str;
    fn token_url(&self) -> &'static str;
    fn client_id_env(&self) -> &'static str;
    fn client_secret_env(&self) -> &'static str;

    async fn list_messages(
        &self,
        session: &Session,
        limit: usize,
        filter: Option<Filter>,
        folders: &[Folder],
    ) -> Result<Vec<Message>>;
    async fn list_threads(
        &self,
        session: &Session,
        limit: usize,
        filter: Option<Filter>,
        folders: &[Folder],
    ) -> Result<Vec<Thread>>;
    async fn list_folders(&self, session: &Session) -> Result<Vec<Folder>>;

    async fn auth(&self, client_id: &str, client_secret: &str) -> Result<Session>;

    async fn get(&self, session: &Session, url: String) -> Result<String> {
        let response = self
            .handle_response(
                get_client()?
                    .get(url)
                    .bearer_auth(session.access_token())
                    .send()
                    .await?,
            )
            .await?;
        Ok(response.text().await?)
    }

    async fn handle_response(&self, response: reqwest::Response) -> Result<reqwest::Response> {
        let response = response
            .error_for_status()
            .with_context(|| format!("{} API error", self.client_name()))?;

        Ok(response)
    }
}

pub static GMAIL: gmail::GmailClient = gmail::GmailClient;
static CLIENTS: &[&'static dyn MailClient] = &[&GMAIL];
static HTTP_CLIENT: OnceLock<reqwest::Client> = OnceLock::new();

pub fn get(name: &str) -> Option<&'static dyn MailClient> {
    CLIENTS.iter().copied().find(|c| c.client_name() == name)
}

pub fn from_session(session: &Session) -> &'static dyn MailClient {
    get(session.client_name()).expect("session should reference an existing client")
}

pub fn get_client() -> Result<&'static reqwest::Client> {
    HTTP_CLIENT.get().context("undefined http client")
}

pub fn init_http_client(app_name: &str, app_version: &str) {
    let ua = format!("{app_name}/{app_version}");
    let _ = HTTP_CLIENT.set(build_client(&ua));
}

fn build_client(user_agent: &str) -> reqwest::Client {
    reqwest::Client::builder()
        .user_agent(user_agent)
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(15))
        .https_only(true)
        .min_tls_version(Version::TLS_1_2)
        .pool_idle_timeout(Duration::from_secs(90))
        .build()
        .expect("failed to build HTTP client")
}

pub fn is_unauthorized(error: &anyhow::Error) -> bool {
    if let Some(reqwest_err) = error.downcast_ref::<reqwest::Error>()
        && reqwest_err.status() == Some(reqwest::StatusCode::UNAUTHORIZED)
    {
        return true;
    }
    false
}
