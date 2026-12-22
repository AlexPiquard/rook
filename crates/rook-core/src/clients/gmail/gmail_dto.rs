use chrono::{DateTime, Utc};
use serde::Deserialize;
use serde_with::{TimestampMilliSeconds, serde_as};

use crate::{
    has_id::HasId,
    mail::{EmailAddress, EmailProvider, Message, MessageFlags},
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
        msg.flags = MessageFlags {
            is_read: !self.label_ids.iter().any(|label| label == "UNREAD"),
            is_starred: false,
            is_draft: false,
        };

        msg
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
