//! Generic credential storage backed by the OS keyring.
//!
//! Each account maps to one keyring entry (`service = "rook"`, `user = account`),
//! so account names like `"gmail:me@gmail.com"`, `"outlook:me@outlook.com"`
//! or `"imap:me@gmail.com"` all work. `OAuth` fits any OAuth2 provider,
//! `Password` covers plain logins (IMAP/SMTP...).
//!
//! On Linux the backend is keyutils + Secret Service (gnome-keyring/KWallet).
//! Tests use the keyring mock backend so they never touch real secrets; the
//! store keeps one `Entry` per account, which the mock needs to hold state.

use std::sync::LazyLock;

use anyhow::Result;
use serde::{Deserialize, Serialize};

/// A saved credential for one account.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum StoredCredential {
    OAuth {
        client_name: String,
        client_id: String,
        client_secret: Option<String>,
        access_token: String,
        refresh_token: Option<String>,
    },
    Password(String),
}

pub(crate) static CREDENTIAL_STORE: LazyLock<CredentialStore> = LazyLock::new(CredentialStore::new);

pub(crate) async fn get_credentials(account: &str) -> Result<Option<StoredCredential>> {
    CREDENTIAL_STORE.get(account).await
}

pub(crate) async fn store_credentials(account: &str, cred: StoredCredential) -> Result<()> {
    CREDENTIAL_STORE.set(account, cred).await
}

pub(crate) async fn remove_credentials(account: &str) -> Result<()> {
    CREDENTIAL_STORE.remove(account).await
}

/// Key-value store over keyring entries; one `Entry` per account is cached so
/// the value survives reloads within the store's lifetime.
pub struct CredentialStore {
    keyring: tokio::sync::OnceCell<oo7::Keyring>,
}

impl Default for CredentialStore {
    fn default() -> Self {
        Self::new()
    }
}

impl CredentialStore {
    pub fn new() -> Self {
        Self {
            keyring: tokio::sync::OnceCell::new(),
        }
    }

    pub async fn get(&self, account: &str) -> Result<Option<StoredCredential>> {
        self.with_entry(account, async |keyring, attributes| {
            keyring.unlock().await?;
            let items = keyring.search_items(attributes).await?;
            let pass = if let Some(item) = items.into_iter().next() {
                let secret = item.secret().await?;
                let password = String::from_utf8(secret.to_vec())?;
                Some(serde_json::from_str(&password)?)
            } else {
                None
            };
            keyring.lock().await?;
            Ok(pass)
        })
        .await
    }

    pub async fn set(&self, account: &str, cred: StoredCredential) -> Result<()> {
        let password = serde_json::to_string(&cred)?;
        self.with_entry(account, async |keyring, attributes| {
            match keyring
                .create_item(
                    &format!("Rook - {account}"),
                    attributes,
                    password.as_bytes(),
                    true,
                )
                .await
            {
                Ok(()) => Ok(()),
                // TODO: simplify this ? just change the error without the match?
                Err(e) => Err(e.into()),
            }
        })
        .await
    }

    /// Removing a missing entry is a no-op, not an error.
    pub async fn remove(&self, account: &str) -> Result<()> {
        self.with_entry(account, async |keyring, attributes| {
            match keyring.delete(attributes).await {
                Ok(()) => Ok(()),
                Err(e) => Err(e.into()),
            }
        })
        .await
    }

    /// Borrows the cached keyring, creating it on first use.
    async fn with_entry<T>(
        &self,
        account: &str,
        f: impl AsyncFnOnce(&oo7::Keyring, &[(&str, &str); 1]) -> Result<T>,
    ) -> Result<T> {
        let attributes = &[("account", account)];
        if let Some(keyring) = self.keyring.get() {
            f(keyring, attributes).await
        } else {
            let keyring = oo7::Keyring::new().await?;
            self.keyring.set(keyring)?;
            f(self.keyring.get().expect("just defined"), attributes).await
        }
    }
}

// #[cfg(test)]
// mod tests {
//     use super::*;
//
//     #[tokio::test]
//     async fn missing_entry_is_none() {
//         crate::test_keyring::use_mock();
//         let store = CredentialStore::new();
//         assert!(store.get("nope:does-not-exist").await.unwrap().is_none());
//         store.remove("nope:does-not-exist").await.unwrap();
//     }
//
//     #[tokio::test]
//     async fn roundtrip() {
//         crate::test_keyring::use_mock();
//         let store = CredentialStore::new();
//         let account = "gmail:me@gmail.com";
//
//         store
//             .set(
//                 account,
//                 StoredCredential::OAuth {
//                     client_name: "cname".into(),
//                     client_id: "cid".into(),
//                     client_secret: Some("csecret".into()),
//                     access_token: "atoken".into(),
//                     refresh_token: Some("rtoken".into()),
//                 },
//             )
//             .await
//             .unwrap();
//         let StoredCredential::OAuth {
//             client_name,
//             client_id,
//             client_secret,
//             access_token,
//             refresh_token,
//         } = store.get(account).await.unwrap().unwrap()
//         else {
//             panic!("expected OAuth credential");
//         };
//         assert_eq!(client_name, "cname");
//         assert_eq!(client_id, "cid");
//         assert_eq!(client_secret.as_deref(), Some("csecret"));
//         assert_eq!(access_token, "atoken");
//         assert_eq!(refresh_token.as_deref(), Some("rtoken"));
//
//         // Overwrite with another credential type.
//         store
//             .set(account, StoredCredential::Password("hunter2".into()))
//             .await
//             .unwrap();
//         assert_eq!(
//             store.get(account).await.unwrap(),
//             Some(StoredCredential::Password("hunter2".into()))
//         );
//
//         store.remove(account).await.unwrap();
//         assert!(store.get(account).await.unwrap().is_none());
//     }
// }
