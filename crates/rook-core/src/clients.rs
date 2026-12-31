use std::sync::OnceLock;
use std::time::Duration;

use async_trait::async_trait;
use oauth2::HttpClientError;
use reqwest::tls::Version;

use crate::filter::Filter;
use crate::mail::{Label, Message};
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
        labels: &[Label],
    ) -> Result<Vec<Message>, ClientError>;
    async fn list_threads(
        &self,
        session: &Session,
        limit: usize,
        filter: Option<Filter>,
        labels: &[Label],
    ) -> Result<Vec<Thread>, ClientError>;
    async fn list_labels(&self, session: &Session) -> Result<Vec<Label>, ClientError>;

    async fn auth(
        &self,
        session: Option<Session>,
        client_id: &str,
        client_secret: &str,
    ) -> Result<Session, ClientError>;

    async fn get(&self, session: &Session, url: String) -> Result<String, ClientError> {
        let response = self
            .handle_response(
                get_client()
                    .get(url)
                    .bearer_auth(session.access_token())
                    .send()
                    .await,
            )
            .await?;
        Ok(response.text().await.map_err(|e| self.parse_error(e))?)
    }

    fn parse_error(&self, error: reqwest::Error) -> ClientError {
        ClientError::ApiResponse {
            client_name: self.client_name().to_string(),
            source: error,
        }
    }

    fn batch_error(&self, error: String) -> ClientError {
        ClientError::Batch {
            client_name: self.client_name().to_string(),
            error,
        }
    }

    async fn handle_response(
        &self,
        response: Result<reqwest::Response, reqwest::Error>,
    ) -> Result<reqwest::Response, ClientError> {
        let response = response
            .map_err(|e| self.parse_error(e))?
            .error_for_status()
            .map_err(|e| self.parse_error(e))?;
        Ok(response)
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ClientError {
    #[error("{client_name} API error: {source}")]
    ApiResponse {
        client_name: String,
        #[source]
        source: reqwest::Error,
    },

    #[error("{client_name} batch error: {error}")]
    Batch { client_name: String, error: String },

    #[error(transparent)]
    OAuthUrlParse(#[from] oauth2::url::ParseError),

    #[error(transparent)]
    OAuthToken(
        #[from]
        oauth2::RequestTokenError<
            HttpClientError<reqwest::Error>,
            oauth2::StandardErrorResponse<oauth2::basic::BasicErrorResponseType>,
        >,
    ),

    #[error(transparent)]
    Io(#[from] std::io::Error),

    #[error(transparent)]
    Json(#[from] serde_json::Error),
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

pub fn get_client() -> &'static reqwest::Client {
    HTTP_CLIENT.get().expect("http client should be defined")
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

pub fn is_unauthorized(error: &ClientError) -> bool {
    matches!(error, ClientError::ApiResponse { source, .. } if source.status() == Some(reqwest::StatusCode::UNAUTHORIZED))
}
