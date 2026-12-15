use anyhow::Result;
use async_trait::async_trait;

use crate::mail::Email;
use crate::session::Session;

pub mod gmail;

#[async_trait]
pub trait MailClient: Send + Sync {
    fn client_name(&self) -> &'static str;
    fn auth_url(&self) -> &'static str;
    fn token_url(&self) -> &'static str;
    fn client_id_env(&self) -> &'static str;
    fn client_secret_env(&self) -> &'static str;

    async fn list_messages(&self, session: &Session, limit: usize) -> Result<Vec<Email>>;

    async fn auth(&self, client_id: &str, client_secret: &str) -> Result<Session>;

    async fn refresh(&self, session: &mut Session) -> Result<()> {
        session.refresh(self.token_url().to_string()).await
    }
}

pub static GMAIL: gmail::GmailClient = gmail::GmailClient;
static CLIENTS: &[&'static dyn MailClient] = &[&GMAIL];

pub fn get(name: &str) -> Option<&'static dyn MailClient> {
    CLIENTS.iter().copied().find(|c| c.client_name() == name)
}

pub fn from_session(session: &Session) -> &'static dyn MailClient {
    get(session.client_name()).expect("session should reference an existing client")
}
