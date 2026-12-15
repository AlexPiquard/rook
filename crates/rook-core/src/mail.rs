use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum EmailProvider {
    Gmail,
    Microsoft,
    Imap,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EmailAddress {
    pub name: Option<String>,
    pub address: String,
}

/// A lightweight reference to a message, shared by every provider.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MessageRef {
    pub id: String,
    pub thread_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AttachmentMeta {
    pub id: String,
    pub filename: String,
    pub mime_type: String,
    pub size_bytes: u64,
    pub is_inline: bool,
    pub content_id: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MessageFlags {
    pub is_read: bool,
    pub is_starred: bool,
    pub is_draft: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Email {
    // identifiers
    pub provider: EmailProvider,
    pub id: String,
    pub thread_id: Option<String>,
    pub internet_message_id: Option<String>,

    // headers
    pub subject: String,
    pub from: Option<EmailAddress>,
    pub to: Vec<EmailAddress>,
    pub cc: Vec<EmailAddress>,
    pub bcc: Vec<EmailAddress>,
    pub reply_to: Vec<EmailAddress>,

    // dates
    pub sent_at: Option<DateTime<Utc>>,
    pub received_at: DateTime<Utc>,

    // content
    pub snippet: String,
    pub body_text: Option<String>,
    pub body_html: Option<String>,

    // metadata
    pub folder_ids: Vec<String>,
    pub flags: MessageFlags,
    pub attachments: Vec<AttachmentMeta>,
}

impl Email {
    pub fn new(provider: EmailProvider, id: impl Into<String>) -> Self {
        Self {
            provider,
            id: id.into(),
            thread_id: None,
            internet_message_id: None,
            subject: String::new(),
            from: None,
            to: Vec::new(),
            cc: Vec::new(),
            bcc: Vec::new(),
            reply_to: Vec::new(),
            sent_at: None,
            received_at: Utc::now(),
            snippet: String::new(),
            body_text: None,
            body_html: None,
            folder_ids: Vec::new(),
            flags: MessageFlags::default(),
            attachments: Vec::new(),
        }
    }
}
