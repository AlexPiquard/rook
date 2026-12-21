use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};

use crate::clients::{MailClient, get_client};
use crate::has_id::HasId;
use crate::mail::{
    EmailAddress, EmailProvider, Identifiable, Message, parse_rfc2822_date, parse_unix_millis,
};
use crate::session::Session;
use crate::thread::Thread;

use anyhow::{Context, Result};
use async_trait::async_trait;
use oauth2::{
    AuthUrl, AuthorizationCode, ClientId, ClientSecret, CsrfToken, PkceCodeChallenge, RedirectUrl,
    Scope, TokenResponse, TokenUrl, basic::BasicClient,
};
use serde::Deserialize;

const GMAIL_SCOPE: &str = "https://www.googleapis.com/auth/gmail.readonly";
const AUTH_URL: &str = "https://accounts.google.com/o/oauth2/v2/auth";
const TOKEN_URL: &str = "https://oauth2.googleapis.com/token";
const GMAIL_BATCH_URL: &str = "https://gmail.googleapis.com/batch/gmail/v1";
const BATCH_BOUNDARY: &str = "rook_batch_boundary";
const BATCH_SIZE: usize = 50;

#[derive(Deserialize)]
struct MessageListResponse {
    #[serde(default)]
    messages: Vec<Identifiable>,
}

#[derive(Deserialize)]
struct ThreadListResponse {
    #[serde(default)]
    threads: Vec<Identifiable>,
}

/// Waits on the localhost listener for the browser to come back with the
/// authorization code in the URL (`?code=...`)
fn wait_for_code(listener: TcpListener) -> Result<String> {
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
        tracing::error!("Access denied by the user");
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

pub struct GmailClient;

fn header<'a>(headers: &'a [serde_json::Value], name: &str) -> Option<&'a str> {
    headers
        .iter()
        .find(|header| {
            header["name"]
                .as_str()
                .is_some_and(|value| value.eq_ignore_ascii_case(name))
        })
        .and_then(|header| header["value"].as_str())
}

fn parse_address(value: &str) -> EmailAddress {
    let value = value.trim();
    if let Some((name, address)) = value
        .split_once('<')
        .and_then(|(name, rest)| rest.strip_suffix('>').map(|address| (name, address)))
    {
        let name = name.trim().trim_matches('"');
        return EmailAddress {
            name: (!name.is_empty()).then(|| name.to_string()),
            address: address.trim().to_string(),
        };
    }
    EmailAddress {
        name: None,
        address: value.to_string(),
    }
}

fn into_message(value: &serde_json::Value) -> Message {
    let headers = value["payload"]["headers"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();

    // TODO: fill body_text/body_html (payload.parts recursively + base64url),
    // labelIds/flags and attachments.
    let sent_at = header(headers, "Date").and_then(parse_rfc2822_date);
    let received_at = value["internalDate"]
        .as_str()
        .and_then(parse_unix_millis)
        .or(sent_at);

    Message {
        id: value["id"]
            .as_str()
            .map(str::to_string)
            .expect("id should be defined"),
        subject: header(headers, "Subject").unwrap_or_default().to_string(),
        from: header(headers, "From").map(parse_address),
        thread_id: value["threadId"].as_str().map(str::to_string),
        snippet: value["snippet"]
            .as_str()
            .map(str::to_string)
            .unwrap_or_default(),
        ..Message::with_dates(
            EmailProvider::Gmail,
            value["id"].as_str().unwrap_or_default(),
            received_at,
            sent_at,
        )
    }
}

fn into_thread(value: &serde_json::Value) -> Thread {
    let messages: Vec<Message> = value["messages"]
        .as_array()
        .map(|messages| messages.iter().map(into_message).collect())
        .unwrap_or_default();
    Thread {
        id: value["id"]
            .as_str()
            .map(str::to_string)
            .expect("id should be defined"),
        messages,
    }
}

fn boundary_from_content_type(content_type: &str) -> Option<&str> {
    content_type
        .split(';')
        .find_map(|part| part.trim().strip_prefix("boundary="))
        .map(|boundary| boundary.trim_matches('"'))
}

fn parse_batch_response<T: HasId>(
    content_type: &str,
    response_body: &str,
    into: impl Fn(&serde_json::Value) -> T,
    ids: &[Identifiable],
) -> Result<Vec<T>> {
    let boundary = boundary_from_content_type(content_type)
        .context("Gmail batch response: missing multipart boundary")?;
    let delimiter = format!("--{boundary}");

    let mut map = HashMap::new();
    for (index, part) in response_body.split(&delimiter).enumerate() {
        let part = part.trim_start_matches(['\r', '\n']);
        if part.is_empty() || part.starts_with("--") {
            continue;
        }

        let mut sections = part.splitn(3, "\r\n\r\n");
        let _part_headers = sections.next().unwrap_or_default();
        let http_headers = sections.next().unwrap_or_default();
        let json = sections.next().unwrap_or_default();

        let part_status: u16 = http_headers
            .lines()
            .next()
            .and_then(|line| line.split_whitespace().nth(1))
            .and_then(|code| code.parse().ok())
            .unwrap_or(0);

        if !(200..300).contains(&part_status) {
            anyhow::bail!("Gmail API {part_status} (batch part {index}): {json}");
        }

        let value: serde_json::Value = serde_json::from_str(json)?;
        let item = into(&value);
        map.insert(item.id().to_owned(), item);
    }

    ids.iter()
        .map(|identifiable| {
            map.remove(&identifiable.id)
                .with_context(|| format!("Gmail batch response: missing item {}", identifiable.id))
        })
        .collect()
}

impl GmailClient {
    async fn fetch_batch<T: HasId>(
        &self,
        access_token: &str,
        ids: &[Identifiable],
        get_url: impl Fn(&String) -> String,
        into: impl Fn(&serde_json::Value) -> T,
    ) -> Result<Vec<T>> {
        let mut body = String::new();
        for (index, Identifiable { id }) in ids.iter().enumerate() {
            body.push_str(&format!(
                "--{BATCH_BOUNDARY}\r\n\
             Content-Type: application/http\r\n\
             Content-ID: <item-{index}>\r\n\
             \r\n\
             GET {} HTTP/1.1\r\n\
             \r\n",
                get_url(id)
            ));
        }
        body.push_str(&format!("--{BATCH_BOUNDARY}--\r\n"));

        let response = self
            .handle_response(
                get_client()?
                    .post(GMAIL_BATCH_URL)
                    .bearer_auth(access_token)
                    .header(
                        reqwest::header::CONTENT_TYPE,
                        format!("multipart/mixed; boundary={BATCH_BOUNDARY}"),
                    )
                    .body(body)
                    .send()
                    .await?,
            )
            .await?;

        let content_type = response
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .unwrap_or_default()
            .to_string();
        let response_body = response.text().await?;

        parse_batch_response(&content_type, &response_body, into, ids)
    }
}

#[async_trait]
impl MailClient for GmailClient {
    fn client_name(&self) -> &'static str {
        "gmail"
    }
    fn auth_url(&self) -> &'static str {
        AUTH_URL
    }
    fn token_url(&self) -> &'static str {
        TOKEN_URL
    }
    fn client_id_env(&self) -> &'static str {
        "GMAIL_CLIENT_ID"
    }
    fn client_secret_env(&self) -> &'static str {
        "GMAIL_CLIENT_SECRET"
    }

    async fn list_messages(&self, session: &Session, limit: usize) -> Result<Vec<Message>> {
        let url =
            format!("https://gmail.googleapis.com/gmail/v1/users/me/messages?maxResults={limit}");
        let body = self.get(session, url).await?;

        let parsed: MessageListResponse = serde_json::from_str(&body)?;
        let mut messages = Vec::with_capacity(parsed.messages.len());
        for chunk in parsed.messages.chunks(BATCH_SIZE) {
            messages.extend(
                self.fetch_batch(
                    session.access_token(),
                    chunk,
                    |id| format!("/gmail/v1/users/me/messages/{id}?format=full"),
                    into_message,
                )
                .await?,
            );
        }
        Ok(messages)
    }

    async fn list_threads(&self, session: &Session, limit: usize) -> Result<Vec<Thread>> {
        let url =
            format!("https://gmail.googleapis.com/gmail/v1/users/me/threads?maxResults={limit}");
        let body = self.get(session, url).await?;

        let parsed: ThreadListResponse = serde_json::from_str(&body)?;
        let mut threads = Vec::with_capacity(parsed.threads.len());
        for chunk in parsed.threads.chunks(BATCH_SIZE) {
            threads.extend(
                self.fetch_batch(
                    session.access_token(),
                    chunk,
                    |id| format!("/gmail/v1/users/me/threads/{id}?format=full"),
                    into_thread,
                )
                .await?,
            );
        }
        Ok(threads)
    }

    /// Full OAuth2 flow: requires a Google OAuth client of type "Desktop" (id + secret from the
    /// JSON downloaded in the console). If `open_browser` is true, the authorization URL is
    /// opened in the default browser via `xdg-open`.
    async fn auth(&self, client_id: &str, client_secret: &str) -> Result<Session> {
        // Ephemeral port: Google accepts any port on 127.0.0.1 for "Desktop" clients
        let listener = TcpListener::bind(("127.0.0.1", 0))?;
        let port = listener.local_addr()?.port();

        let client = BasicClient::new(ClientId::new(client_id.to_string()))
            .set_client_secret(ClientSecret::new(client_secret.to_string()))
            .set_auth_uri(AuthUrl::new(self.auth_url().to_string())?)
            .set_token_uri(TokenUrl::new(self.token_url().to_string())?)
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

        tracing::info!("Open this URL in your browser and sign in:\n{auth_url}\n");
        let _ = std::process::Command::new("xdg-open")
            .arg(auth_url.as_str())
            .spawn();

        let code = wait_for_code(listener)?;

        let token = client
            .exchange_code(AuthorizationCode::new(code))
            .set_pkce_verifier(pkce_verifier)
            .request_async(get_client()?)
            .await?;

        Ok(Session::new(
            self.client_name().to_string(),
            client_id.to_string(),
            client_secret.to_string(),
            token.access_token().secret().clone(),
            token.refresh_token().map(|t| t.secret().clone()),
        ))
    }
}

// #[cfg(test)]
// mod tests {
//     use super::*;
//
//     #[tokio::test]
//     #[ignore = "interactive: requires GMAIL_CLIENT_ID and GMAIL_CLIENT_SECRET"]
//     async fn gmail_auth_and_list() {
//         let client_id = std::env::var("GMAIL_CLIENT_ID")
//             .expect("GMAIL_CLIENT_ID required (Google OAuth client)");
//         let client_secret = std::env::var("GMAIL_CLIENT_SECRET")
//             .expect("GMAIL_CLIENT_SECRET required (Google OAuth client)");
//         let session = crate::clients::GMAIL
//             .auth(&client_id, &client_secret)
//             .await
//             .unwrap();
//         tracing::info!("access_token: {}", session.access_token);
//
//         // Roundtrip through the generic storage (mock keyring) to make sure
//         // sessions survive a reload (tokens, client id/secret).
//         let account = "gmail:test";
//         crate::test_keyring::use_mock();
//         let store = crate::secrets::CredentialStore::new();
//         store.set(account, session.to_credential()).await.unwrap();
//         let stored = store.get(account).await.unwrap().unwrap();
//         let recreated = Session::from_credential(&stored).unwrap();
//         store.remove(account).await.unwrap();
//         assert_eq!(recreated.access_token, session.access_token);
//         assert_eq!(recreated.client_name, session.client_name);
//
//         let mails = crate::clients::GMAIL
//             .list_messages(&session, 10)
//             .await
//             .unwrap();
//         println!("{} mails:", mails.len());
//         for mail in mails {
//             println!("- id={} thread={:?}", mail.id, mail.thread_id);
//         }
//     }
//
//     #[test]
//     fn parses_addresses() {
//         let address = parse_address("Alice <alice@example.com>");
//         assert_eq!(address.name.as_deref(), Some("Alice"));
//         assert_eq!(address.address, "alice@example.com");
//
//         let address = parse_address("bob@example.com");
//         assert_eq!(address.name, None);
//         assert_eq!(address.address, "bob@example.com");
//     }
//
//     #[test]
//     fn parses_batch_response_and_keeps_requested_order() {
//         let body = "--rook\r\n\
//              Content-Type: application/http\r\n\
//              Content-ID: <item-0>\r\n\
//              \r\n\
//              HTTP/1.1 200 OK\r\n\
//              Content-Type: application/json; charset=UTF-8\r\n\
//              \r\n\
//              {\"id\":\"b\",\"threadId\":\"tb\",\"payload\":{\"headers\":[{\"name\":\"Subject\",\"value\":\"Second\"},{\"name\":\"From\",\"value\":\"Bob <bob@example.com>\"}]}}\r\n\
//              --rook\r\n\
//              Content-Type: application/http\r\n\
//              Content-ID: <item-1>\r\n\
//              \r\n\
//              HTTP/1.1 200 OK\r\n\
//              Content-Type: application/json; charset=UTF-8\r\n\
//              \r\n\
//              {\"id\":\"a\",\"threadId\":\"ta\",\"payload\":{\"headers\":[{\"name\":\"Subject\",\"value\":\"First\"},{\"name\":\"From\",\"value\":\"Alice <alice@example.com>\"}]}}\r\n\
//              --rook--\r\n";
//         let messages = vec![
//             MessageRef {
//                 id: "a".to_string(),
//                 thread_id: Some("ta".to_string()),
//             },
//             MessageRef {
//                 id: "b".to_string(),
//                 thread_id: Some("tb".to_string()),
//             },
//         ];
//
//         let emails =
//             parse_batch_response("multipart/mixed; boundary=rook", body, &messages).unwrap();
//
//         assert_eq!(emails.len(), 2);
//         assert_eq!(emails[0].id, "a");
//         assert_eq!(emails[0].subject, "First");
//         assert_eq!(emails[1].id, "b");
//         assert_eq!(emails[1].subject, "Second");
//     }
//
//     #[test]
//     fn batch_response_fails_on_error_part() {
//         let body = "--rook\r\n\
//              Content-Type: application/http\r\n\
//              Content-ID: <item-0>\r\n\
//              \r\n\
//              HTTP/1.1 404 Not Found\r\n\
//              Content-Type: application/json; charset=UTF-8\r\n\
//              \r\n\
//              {\"error\":{\"message\":\"not found\"}}\r\n\
//              --rook--\r\n";
//         let messages = vec![MessageRef {
//             id: "a".to_string(),
//             thread_id: None,
//         }];
//
//         let result = parse_batch_response("multipart/mixed; boundary=rook", body, &messages);
//         assert!(result.is_err());
//     }
// }
