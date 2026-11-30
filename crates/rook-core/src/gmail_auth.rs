use std::error::Error;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};

use oauth2::{
    AuthUrl, AuthorizationCode, ClientId, ClientSecret, CsrfToken, PkceCodeChallenge, RedirectUrl,
    RefreshToken, Scope, TokenResponse, TokenUrl, basic::BasicClient,
};
use serde::Deserialize;

const GMAIL_SCOPE: &str = "https://www.googleapis.com/auth/gmail.readonly";
const AUTH_URL: &str = "https://accounts.google.com/o/oauth2/v2/auth";
const TOKEN_URL: &str = "https://oauth2.googleapis.com/token";

/// Gmail OAuth2 tokens, kept in memory (no storage)
#[derive(Debug, Clone)]
pub struct GmailSession {
    client_id: String,
    client_secret: String,
    pub access_token: String,
    refresh_token: Option<String>,
}

/// A mail as returned by `messages.list`: id + thread
#[derive(Debug, Clone)]
pub struct GmailMessage {
    pub id: String,
    pub thread_id: Option<String>,
}

/// Full OAuth2 flow: requires a Google OAuth client of type "Desktop" (id + secret from the
/// JSON downloaded in the console)
pub async fn gmail_oauth(
    client_id: &str,
    client_secret: &str,
) -> Result<GmailSession, Box<dyn Error>> {
    // Ephemeral port: Google accepts any port on 127.0.0.1 for "Desktop" clients
    let listener = TcpListener::bind(("127.0.0.1", 0))?;
    let port = listener.local_addr()?.port();

    let client = BasicClient::new(ClientId::new(client_id.to_string()))
        .set_client_secret(ClientSecret::new(client_secret.to_string()))
        .set_auth_uri(AuthUrl::new(AUTH_URL.to_string())?)
        .set_token_uri(TokenUrl::new(TOKEN_URL.to_string())?)
        .set_redirect_uri(RedirectUrl::new(format!("http://127.0.0.1:{port}"))?);

    let (pkce_challenge, pkce_verifier) = PkceCodeChallenge::new_random_sha256();

    let (auth_url, _csrf) = client
        .authorize_url(CsrfToken::new_random)
        .add_scope(Scope::new(GMAIL_SCOPE.to_string()))
        // access_type=offline + prompt=consent -> Google returns a refresh token
        .add_extra_param("access_type", "offline")
        .add_extra_param("prompt", "consent")
        .set_pkce_challenge(pkce_challenge)
        .url();

    eprintln!("Open this URL in your browser and sign in:\n{auth_url}\n");

    let code = wait_for_code(listener)?;

    let http_client = reqwest::Client::new();
    let token = client
        .exchange_code(AuthorizationCode::new(code))
        .set_pkce_verifier(pkce_verifier)
        .request_async(&http_client)
        .await?;

    Ok(GmailSession {
        client_id: client_id.to_string(),
        client_secret: client_secret.to_string(),
        access_token: token.access_token().secret().clone(),
        refresh_token: token.refresh_token().map(|t| t.secret().clone()),
    })
}

impl GmailSession {
    pub async fn list_mails(&self, max_results: u32) -> Result<Vec<GmailMessage>, Box<dyn Error>> {
        let url = format!(
            "https://gmail.googleapis.com/gmail/v1/users/me/messages?maxResults={max_results}"
        );
        let response = reqwest::Client::new()
            .get(url)
            .bearer_auth(&self.access_token)
            .send()
            .await?;
        let status = response.status();
        let body = response.text().await?;
        if !status.is_success() {
            return Err(format!("Gmail API {status}: {body}").into());
        }
        let parsed: ListResponse = serde_json::from_str(&body)?;
        Ok(parsed
            .messages
            .into_iter()
            .map(|m| GmailMessage {
                id: m.id,
                thread_id: m.thread_id,
            })
            .collect())
    }

    /// Refreshes the access token (expires after ~1h) and updates `access_token`.
    pub async fn refresh_access_token(&mut self) -> Result<(), Box<dyn Error>> {
        let Some(refresh_token) = self.refresh_token.clone() else {
            return Err("no refresh token: run gmail_oauth() again".into());
        };
        let client = BasicClient::new(ClientId::new(self.client_id.clone()))
            .set_client_secret(ClientSecret::new(self.client_secret.clone()))
            .set_auth_uri(AuthUrl::new(AUTH_URL.to_string())?)
            .set_token_uri(TokenUrl::new(TOKEN_URL.to_string())?);
        let http_client = reqwest::Client::new();
        let token = client
            .exchange_refresh_token(&RefreshToken::new(refresh_token))
            .request_async(&http_client)
            .await?;
        self.access_token = token.access_token().secret().clone();
        Ok(())
    }
}

#[derive(Deserialize)]
struct ListResponse {
    #[serde(default)]
    messages: Vec<MessageSummary>,
}

#[derive(Deserialize)]
struct MessageSummary {
    id: String,
    thread_id: Option<String>,
}

/// Waits on the localhost listener for the browser to come back with the
/// authorization code in the URL (`?code=...`)
fn wait_for_code(listener: TcpListener) -> Result<String, Box<dyn Error>> {
    for stream in listener.incoming() {
        let mut stream = stream?;
        let mut buf = [0u8; 1024];
        let n = stream.read(&mut buf)?;
        // Request without a code (favicon, etc.): wait for the next one
        if let Some(code) = parse_code(&String::from_utf8_lossy(&buf[..n])) {
            respond(&mut stream, "OK, you can close this tab");
            return Ok(code);
        }
    }
    unreachable!("listener closed")
}

fn parse_code(request: &str) -> Option<String> {
    let target = request.split(' ').nth(1)?;
    if target.contains("error=") {
        eprintln!("Access denied by the user");
        return None;
    }
    let query = target.split('?').nth(1)?;
    query
        .split('&')
        .find_map(|p| p.strip_prefix("code=").map(|c| c.to_string()))
}

fn respond(stream: &mut TcpStream, body: &str) {
    let _ = write!(
        stream,
        "HTTP/1.1 200 OK\r\ncontent-type: text/html; charset=utf-8\r\nconnection: close\r\n\r\n<html><body>{body}</body></html>"
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    #[ignore = "interactive: requires GMAIL_CLIENT_ID and GMAIL_CLIENT_SECRET"]
    async fn gmail_oauth_and_list() {
        let client_id = std::env::var("GMAIL_CLIENT_ID")
            .expect("GMAIL_CLIENT_ID required (Google OAuth client)");
        let client_secret = std::env::var("GMAIL_CLIENT_SECRET")
            .expect("GMAIL_CLIENT_SECRET required (Google OAuth client)");
        let session = gmail_oauth(&client_id, &client_secret).await.unwrap();
        eprintln!("access_token: {}", session.access_token);
        let mails = session.list_mails(10).await.unwrap();
        println!("{} mails:", mails.len());
        for mail in mails {
            println!("- id={} thread={:?}", mail.id, mail.thread_id);
        }
    }
}
