use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::Arc,
};

use oauth2::{
    ClientId, ClientSecret, HttpClientError, RefreshToken, RequestTokenError, TokenResponse,
    TokenUrl,
    basic::{BasicClient, BasicErrorResponseType},
};
use rand::RngExt;
use tokio::fs;

use crate::secrets::{CredentialError, CredentialStore, StoredCredential};

#[derive(serde::Serialize, serde::Deserialize, Clone)]
pub struct SessionStore {
    #[serde(skip)]
    file_path: PathBuf,
    #[serde(skip)]
    creds: Arc<CredentialStore>,
    active: Option<String>,
    sessions: HashMap<String, Session>,
}

impl SessionStore {
    pub fn default(file_path: PathBuf) -> SessionStore {
        SessionStore {
            file_path,
            creds: Arc::new(CredentialStore::new()),
            active: None,
            sessions: HashMap::new(),
        }
    }

    async fn load_file(path: &Path) -> Result<Option<SessionStore>, SessionError> {
        if !path.exists() {
            return Ok(None);
        }
        let content = fs::read_to_string(path).await?;
        let mut store: SessionStore = serde_json::from_str(&content)?;
        store.file_path = path.to_owned();
        for session in store.sessions.values_mut() {
            let session_creds = store.creds.get(&session.name).await?;
            session.load_credentials(session_creds).await?;
        }

        Ok(Some(store))
    }

    pub fn file_path(data_dir: PathBuf) -> PathBuf {
        data_dir.join("rook/sessions.json")
    }

    pub async fn load(data_dir: PathBuf) -> Result<SessionStore, SessionError> {
        let file_path = Self::file_path(data_dir);
        match Self::load_file(&file_path).await {
            Ok(Some(s)) => Ok(s),
            Ok(None) => Ok(Self::default(file_path)),
            Err(e) => Err(e),
        }
    }

    pub fn upsert_session(&mut self, session: Session) -> &Session {
        let name = session.name().to_owned();
        if self.active.is_none() {
            self.active = Some(name.clone());
        }

        if let Some(s) = self.get_mut(&name) {
            *s = session;
        } else {
            self.sessions.insert(name.clone(), session);
        }

        self.sessions.get(&name).unwrap()
    }

    pub async fn persist_creds(&self, session: &Session) -> Result<(), SessionError> {
        self.creds
            .set(&session.name, session.to_credential())
            .await?;
        Ok(())
    }

    pub async fn save(&self) -> Result<(), SessionError> {
        if let Some(parent) = self.file_path.parent() {
            fs::create_dir_all(parent).await?;
        }
        let json = serde_json::to_string_pretty(&self)?;
        let tmp = self.file_path.with_extension("json.tmp");
        fs::write(&tmp, json).await?;
        fs::rename(&tmp, &self.file_path).await?;
        Ok(())
    }

    pub fn from_client(&self, client_name: &str) -> Vec<&Session> {
        let mut vec = vec![];
        for session in self.sessions.values() {
            if session.client_name == client_name {
                vec.push(session);
            }
        }
        vec
    }

    pub fn has_client(&self, client_name: &str) -> bool {
        for session in self.sessions.values() {
            if session.client_name == client_name {
                return true;
            }
        }
        false
    }

    pub fn get(&self, name: &str) -> Option<&Session> {
        self.sessions.get(name)
    }

    pub fn sessions(&self) -> Vec<&Session> {
        let mut sessions: Vec<&Session> = self.sessions.values().collect();
        sessions.sort_by(|a, b| a.name.cmp(&b.name));
        sessions
    }

    pub fn get_mut(&mut self, name: &str) -> Option<&mut Session> {
        self.sessions.get_mut(name)
    }

    pub fn has_active(&self) -> bool {
        self.active.is_some()
    }

    pub fn active(&self) -> Option<&Session> {
        self.active.as_ref().and_then(|a| self.sessions.get(a))
    }

    pub fn active_mut(&mut self) -> Option<&mut Session> {
        self.active.as_ref().and_then(|a| self.sessions.get_mut(a))
    }
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
pub struct Session {
    name: String,
    email: Option<String>,
    client_name: String,
    #[serde(skip)]
    client_id: String,
    #[serde(skip)]
    client_secret: String,
    #[serde(skip)]
    access_token: String,
    #[serde(skip)]
    refresh_token: Option<String>,
    #[serde(skip)]
    expired: bool,
}

impl Session {
    pub fn new(
        client_name: String,
        client_id: String,
        client_secret: String,
        access_token: String,
        refresh_token: Option<String>,
    ) -> Self {
        Self {
            name: Self::find_name(&client_name),
            email: None,
            client_name,
            client_id,
            client_secret,
            access_token,
            refresh_token,
            expired: false,
        }
    }

    pub fn find_name(client_name: &str) -> String {
        // TODO: better name, without rand
        format!("{client_name}-{}", rand::rng().random_range(0..9999))
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn email(&self) -> Option<&str> {
        self.email.as_deref()
    }

    pub fn client_name(&self) -> &str {
        &self.client_name
    }

    pub fn access_token(&self) -> &str {
        &self.access_token
    }

    pub fn expired(&self) -> bool {
        self.expired
    }

    pub fn expire(&mut self) {
        self.refresh_token = None;
        self.expired = true;
    }

    pub(crate) fn set_email(&mut self, email: String) {
        self.email = Some(email);
    }

    pub fn update(
        &mut self,
        client_id: String,
        client_secret: String,
        access_token: String,
        refresh_token: Option<String>,
    ) {
        self.client_id = client_id;
        self.client_secret = client_secret;
        self.access_token = access_token;
        self.refresh_token = refresh_token;
        self.expired = false;
    }

    pub async fn refresh(&mut self, token_url: String) -> Result<(), SessionError> {
        let refresh_token = self
            .refresh_token
            .clone()
            .ok_or(SessionError::ReauthRequired)?;
        let client = BasicClient::new(ClientId::new(self.client_id.clone()))
            .set_client_secret(ClientSecret::new(self.client_secret.clone()))
            .set_token_uri(TokenUrl::new(token_url).expect("url should be valid"));
        let token = client
            .exchange_refresh_token(&RefreshToken::new(refresh_token))
            .request_async(&reqwest::Client::new())
            .await?;

        self.access_token = token.access_token().secret().clone();
        if let Some(new_rt) = token.refresh_token() {
            self.refresh_token = Some(new_rt.secret().clone());
        }

        Ok(())
    }

    pub fn to_credential(&self) -> StoredCredential {
        StoredCredential::OAuth {
            client_name: self.client_name.clone(),
            client_id: self.client_id.clone(),
            client_secret: Some(self.client_secret.clone()),
            access_token: self.access_token.clone(),
            refresh_token: self.refresh_token.clone(),
            expired: self.expired,
        }
    }

    async fn load_credentials(
        &mut self,
        creds: Option<StoredCredential>,
    ) -> Result<(), SessionError> {
        let Some(StoredCredential::OAuth {
            client_name,
            client_id,
            client_secret,
            access_token,
            refresh_token,
            expired,
        }) = creds
        else {
            unimplemented!();
        };
        self.client_name = client_name;
        self.client_id = client_id;
        self.client_secret = client_secret.unwrap_or_default();
        self.access_token = access_token;
        self.refresh_token = refresh_token;
        self.expired = expired;

        Ok(())
    }
}

impl
    From<
        RequestTokenError<
            HttpClientError<oauth2::reqwest::Error>,
            oauth2::basic::BasicErrorResponse,
        >,
    > for SessionError
{
    fn from(
        err: RequestTokenError<
            HttpClientError<oauth2::reqwest::Error>,
            oauth2::basic::BasicErrorResponse,
        >,
    ) -> Self {
        match err {
            RequestTokenError::ServerResponse(server_err)
                if *server_err.error() == BasicErrorResponseType::InvalidGrant =>
            {
                SessionError::ReauthRequired
            }
            RequestTokenError::Request(req_err) => SessionError::TemporaryNetwork(req_err),
            other => SessionError::OAuth(other.to_string()),
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum SessionError {
    #[error("Google session expired or revoked, reconnection required")]
    ReauthRequired,

    #[error("Temporary network error")]
    TemporaryNetwork(#[source] HttpClientError<oauth2::reqwest::Error>),

    #[error(transparent)]
    Credential(#[from] CredentialError),

    #[error(transparent)]
    Url(#[from] oauth2::url::ParseError),

    #[error(transparent)]
    Io(#[from] std::io::Error),

    #[error(transparent)]
    Json(#[from] serde_json::Error),

    #[error("OAuth error: {0}")]
    OAuth(String),
}
