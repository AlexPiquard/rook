use chrono::{DateTime, Utc};
use serde::Deserialize;
use serde_with::{TimestampMilliSeconds, serde_as};

use crate::{
    has_id::HasId,
    mail::{EmailAddress, EmailProvider, Label, Message},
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
pub struct LabelListResponse {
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
    fn labels(&self, labels: &[Label]) -> Vec<Label> {
        let mut ids: Vec<Label> = self.label_ids
            .iter()
            .filter_map(|label| {
                if let Some(label) = labels
                    .iter()
                    .find(|f| matches!(f, Label::ClientCustom { id, .. } | Label::UserCustom { id, .. } if id == label))
                {
                    Some(label.clone())
                } else {
                    label_from_str(label)
                }
            })
            .collect();
        if ids.contains(&Label::Inbox) && !ids.iter().any(|label| matches!(label, Label::ClientCustom { id, .. } | Label::UserCustom { id, .. } if id.starts_with("CATEGORY_") && id != "CATEGORY_PERSONAL" && id != "CATEGORY_UPDATES")) {
            ids.push(Label::Primary);
        }
        ids
    }

    pub(crate) fn to_message(&self, labels: &[Label]) -> Message {
        let labels = self.labels(labels);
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
        msg.labels = labels;
        msg
    }
}

fn label_from_str(label: &str) -> Option<Label> {
    match label {
        "TRASH" => Some(Label::Trash),
        "SPAM" => Some(Label::Spam),
        "DRAFT" => Some(Label::Draft),
        "INBOX" => Some(Label::Inbox),
        "SENT" => Some(Label::Sent),
        "CATEGORY_PERSONAL" => Some(Label::Primary),
        _ => None,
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

impl From<&GmailLabel> for Label {
    fn from(value: &GmailLabel) -> Self {
        if value.r#type == LabelType::User {
            return Label::UserCustom {
                id: value.id.clone(),
                name: value.name.clone(),
            };
        }
        label_from_str(&value.name).unwrap_or_else(|| Label::ClientCustom {
            id: value.id.clone(),
            name: value.name.clone(),
        })
    }
}

#[derive(Deserialize)]
pub struct GmailThread {
    pub id: String,
    #[serde(default)]
    pub messages: Vec<GmailMessage>,
}

impl GmailThread {
    pub(crate) fn to_thread(&self, labels: &[Label]) -> Thread {
        Thread {
            id: self.id.clone(),
            messages: self.messages.iter().map(|m| m.to_message(labels)).collect(),
        }
    }
}

impl HasId for GmailThread {
    fn id(&self) -> &str {
        &self.id
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GmailProfile {
    pub email_address: String,
    pub messages_total: i64,
    pub threads_total: i64,
}
