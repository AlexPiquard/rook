use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result};
use oauth2::{ClientId, ClientSecret, RefreshToken, TokenResponse, TokenUrl, basic::BasicClient};
use rand::RngExt;
use tokio::fs;

use crate::secrets::{self, StoredCredential};

#[derive(serde::Serialize, serde::Deserialize)]
pub struct SessionStore {
    #[serde(skip)]
    file_path: PathBuf,
    active: Option<String>,
    sessions: HashMap<String, Session>,
}

impl SessionStore {
    async fn save_to_disk(&self) -> Result<()> {
        if let Some(parent) = self.file_path.parent() {
            fs::create_dir_all(parent).await?;
        }
        let json = serde_json::to_string_pretty(&self)?;
        let tmp = self.file_path.with_extension("json.tmp");
        fs::write(&tmp, json).await?;
        fs::rename(&tmp, &self.file_path).await?;
        Ok(())
    }

    pub fn default(file_path: PathBuf) -> SessionStore {
        SessionStore {
            file_path,
            active: None,
            sessions: HashMap::new(),
        }
    }

    async fn load_from_disk(path: &Path) -> Result<Option<SessionStore>> {
        if !path.exists() {
            return Ok(None);
        }
        let content = fs::read_to_string(path).await?;
        let mut store: SessionStore = serde_json::from_str(&content)?;
        for session in store.sessions.values_mut() {
            session.load_credentials().await?;
        }

        Ok(Some(store))
    }

    pub async fn load(data_dir: PathBuf) -> Result<SessionStore> {
        let file_path = data_dir.join("rook/sessions.json");
        match Self::load_from_disk(&file_path).await {
            Ok(Some(s)) => Ok(s),
            Ok(None) => Ok(Self::default(file_path)),
            Err(e) => Err(e),
        }
    }

    pub async fn add_session(&mut self, session: Session) -> Result<&Session> {
        secrets::store_credentials(&session.name, session.to_credential()).await?;
        let name = session.name.clone();
        self.sessions.insert(name.clone(), session);
        if self.active.is_none() {
            self.active = Some(name.clone());
        }
        self.save_to_disk().await?;
        Ok(self.sessions.get(&name).unwrap())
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
    client_name: String,
    #[serde(skip)]
    client_id: String,
    #[serde(skip)]
    client_secret: String,
    #[serde(skip)]
    access_token: String,
    #[serde(skip)]
    refresh_token: Option<String>,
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
            client_name,
            client_id,
            client_secret,
            access_token,
            refresh_token,
        }
    }

    pub fn find_name(client_name: &str) -> String {
        // TODO: better name, without rand
        format!("{client_name}-{}", rand::rng().random_range(0..9999))
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn client_name(&self) -> &str {
        &self.client_name
    }

    pub fn access_token(&self) -> &str {
        &self.access_token
    }

    pub async fn refresh(&mut self, token_url: String) -> Result<()> {
        let refresh_token = self
            .refresh_token
            .clone()
            .context("no refresh token: authenticate again")?;
        let client = BasicClient::new(ClientId::new(self.client_id.clone()))
            .set_client_secret(ClientSecret::new(self.client_secret.clone()))
            .set_token_uri(TokenUrl::new(token_url)?);
        let token = client
            .exchange_refresh_token(&RefreshToken::new(refresh_token))
            .request_async(&reqwest::Client::new())
            .await?;
        self.access_token = token.access_token().secret().clone();
        secrets::store_credentials(&self.name, self.to_credential()).await
    }

    /// Converts the session into a storage credential (see `crate::secrets`).
    pub fn to_credential(&self) -> StoredCredential {
        StoredCredential::OAuth {
            client_name: self.client_name.clone(),
            client_id: self.client_id.clone(),
            client_secret: Some(self.client_secret.clone()),
            access_token: self.access_token.clone(),
            refresh_token: self.refresh_token.clone(),
        }
    }

    async fn load_credentials(&mut self) -> Result<()> {
        let Some(StoredCredential::OAuth {
            client_name,
            client_id,
            client_secret,
            access_token,
            refresh_token,
        }) = secrets::get_credentials(&self.name).await?
        else {
            anyhow::bail!("unimplemented password session load");
        };
        self.client_name = client_name;
        self.client_id = client_id;
        self.client_secret = client_secret.unwrap_or_default();
        self.access_token = access_token;
        self.refresh_token = refresh_token;

        Ok(())
    }
}
