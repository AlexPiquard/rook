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

#[derive(Deserialize)]
pub struct FolderListResponse {
    #[serde(default)]
    pub labels: Vec<GmailLabel>,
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

impl GmailMessage {
    fn folders(&self, folders: &[Folder]) -> Vec<Folder> {
        self.label_ids
            .iter()
            .map(|label| {
                if let Some(folder) = folders
                    .iter()
                    .find(|f| matches!(f, Folder::Custom { name, .. } if name == label))
                {
                    folder.clone()
                } else {
                    folder_from_label(label.to_string())
                }
            })
            .collect()
    }

    pub(crate) fn to_message(&self, folders: &[Folder]) -> Message {
        let folders = self.folders(folders);
        let sent_at =
            DateTime::parse_from_rfc2822(self.payload.header("Date").unwrap_or_default().trim())
                .ok()
                .map(|date| date.with_timezone(&Utc));
        let mut msg = Message::new(EmailProvider::Gmail, self.id.clone());
        msg.subject = self
            .payload
            .header("Subject")
            .unwrap_or_default()
            .to_string();
        msg.from = self.payload.header("From").map(EmailAddress::parse);
        msg.thread_id = self.thread_id.clone();
        msg.snippet = self.snippet.clone();
        msg.sent_at = sent_at;
        msg.received_at = self.internal_date.or(sent_at).unwrap_or_else(Utc::now);
        msg.is_read = !self.label_ids.iter().any(|label| label == "UNREAD");
        msg.is_starred = self.label_ids.iter().any(|label| label == "STARRED");
        msg.folders = folders;
        msg
    }
}

fn folder_from_label(label: String) -> Folder {
    if label == "TRASH" {
        return Folder::Trash;
    }
    if label == "SPAM" {
        return Folder::Spam;
    }
    if label == "DRAFT" {
        return Folder::Draft;
    }
    if label == "INBOX" {
        return Folder::Inbox;
    }
    if label == "SENT" {
        return Folder::Sent;
    }
    Folder::Archive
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

#[derive(Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum LabelType {
    System,
    User,
}

#[derive(Deserialize)]
pub(crate) struct GmailLabel {
    id: String,
    name: String,
    #[serde(rename = "type")]
    r#type: LabelType,
}

impl From<&GmailLabel> for Folder {
    fn from(value: &GmailLabel) -> Self {
        if value.r#type == LabelType::User {
            return Folder::Custom {
                id: value.id.clone(),
                name: value.name.clone(),
            };
        }
        folder_from_label(value.name.clone())
    }
}

#[derive(Deserialize)]
pub struct GmailThread {
    pub id: String,
    #[serde(default)]
    pub messages: Vec<GmailMessage>,
}

impl GmailThread {
    pub(crate) fn to_thread(&self, folders: &[Folder]) -> Thread {
        Thread {
            id: self.id.clone(),
            messages: self
                .messages
                .iter()
                .map(|m| m.to_message(folders))
                .collect(),
        }
    }
}

impl HasId for GmailThread {
    fn id(&self) -> &str {
        &self.id
    }
}
