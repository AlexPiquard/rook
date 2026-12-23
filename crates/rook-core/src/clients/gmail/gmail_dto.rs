use std::collections::HashSet;

use chrono::{DateTime, Utc};
use serde::Deserialize;
use serde_with::{TimestampMilliSeconds, serde_as};

use crate::{
    has_id::HasId,
    mail::{EmailAddress, EmailProvider, Folder, Message},
    thread::Thread,
};

#[derive(Deserialize)]
pub struct MessageListResponse {
    #[serde(default)]
    pub messages: Vec<GmailMessage>,
}

#[derive(Deserialize)]
pub struct ThreadListResponse {
    #[serde(default)]
    pub threads: Vec<GmailThread>,
}

#[serde_as]
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GmailMessage {
    pub id: String,
    #[serde(default)]
    pub label_ids: Vec<String>,
    pub thread_id: Option<String>,
    pub snippet: String,
    #[serde_as(as = "Option<TimestampMilliSeconds<String>>")]
    pub internal_date: Option<DateTime<Utc>>,
    pub payload: GmailMessagePayload,
}

impl Into<Message> for GmailMessage {
    fn into(self) -> Message {
        let folder = self.folder();
        let sent_at =
            DateTime::parse_from_rfc2822(self.payload.header("Date").unwrap_or_default().trim())
                .ok()
                .map(|date| date.with_timezone(&Utc));
        let mut msg = Message::new(EmailProvider::Gmail, self.id);
        msg.subject = self
            .payload
            .header("Subject")
            .unwrap_or_default()
            .to_string();
        msg.from = self.payload.header("From").map(EmailAddress::parse);
        msg.thread_id = self.thread_id;
        msg.snippet = self.snippet;
        msg.sent_at = sent_at;
        msg.received_at = self.internal_date.or(sent_at).unwrap_or_else(Utc::now);
        msg.is_read = !self.label_ids.iter().any(|label| label == "UNREAD");
        msg.is_starred = self.label_ids.iter().any(|label| label == "STARRED");
        msg.folder = folder;
        msg
    }
}

impl GmailMessage {
    fn folder(&self) -> Folder {
        let labels: HashSet<&str> = self.label_ids.iter().map(String::as_str).collect();
        if labels.contains("TRASH") {
            return Folder::Trash;
        }
        if labels.contains("SPAM") {
            return Folder::Spam;
        }
        if labels.contains("DRAFT") {
            return Folder::Draft;
        }
        if labels.contains("INBOX") {
            return Folder::Inbox;
        }
        if labels.contains("SENT") {
            return Folder::Sent;
        }
        // TODO: custom folders
        Folder::Archive
    }
}

impl HasId for GmailMessage {
    fn id(&self) -> &str {
        &self.id
    }
}

#[derive(Deserialize)]
pub struct GmailMessagePayload {
    headers: Vec<GmailMessageHeader>,
}

impl GmailMessagePayload {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|header| header.name.as_str().eq_ignore_ascii_case(name))
            .map(|header| header.value.as_str())
    }
}

#[derive(Deserialize)]
struct GmailMessageHeader {
    pub name: String,
    pub value: String,
}

#[derive(Deserialize)]
pub struct GmailThread {
    pub id: String,
    #[serde(default)]
    pub messages: Vec<GmailMessage>,
}

impl Into<Thread> for GmailThread {
    fn into(self) -> Thread {
        Thread {
            id: self.id,
            messages: self.messages.into_iter().map(GmailMessage::into).collect(),
        }
    }
}

impl HasId for GmailThread {
    fn id(&self) -> &str {
        &self.id
    }
}
