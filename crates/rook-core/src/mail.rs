use std::fmt::Display;

use crate::has_id::HasId;
use chrono::{DateTime, Local, Utc};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EmailProvider {
    Gmail,
    Microsoft,
    Imap,
}

#[derive(Debug, Clone)]
pub struct EmailAddress {
    pub name: Option<String>,
    pub address: String,
}

impl EmailAddress {
    pub fn parse(value: &str) -> EmailAddress {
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
}

#[derive(Debug, Clone)]
pub struct AttachmentMeta {
    pub id: String,
    pub filename: String,
    pub mime_type: String,
    pub size_bytes: u64,
    pub is_inline: bool,
    pub content_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Label {
    // Inbox messages without eventual categories like "promotion"
    Primary,
    Inbox,
    Sent,
    Draft,
    Spam,
    Trash,
    ClientCustom { id: String, name: String },
    UserCustom { id: String, name: String },
}

impl Label {
    pub const DEFAULT: Label = Label::Primary;
}

impl Display for Label {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Label::ClientCustom { id, .. } => write!(f, "{id:?}"),
            Label::UserCustom { id, .. } => write!(f, "{id:?}"),
            label => write!(f, "{label:?}"),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Message {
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
    pub is_read: bool,
    pub is_starred: bool,
    pub attachments: Vec<AttachmentMeta>,
    pub labels: Vec<Label>,
}

impl Message {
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
            is_read: false,
            is_starred: false,
            attachments: Vec::new(),
            labels: Vec::new(),
        }
    }

    pub fn received_at_fmt(&self) -> String {
        let dt_local = self.received_at.with_timezone(&Local);
        let now = Local::now();

        let fmt = if dt_local.date_naive() == now.date_naive() {
            "%H:%M"
        } else {
            "%d/%m"
        };

        dt_local.format(fmt).to_string()
    }

    pub fn clean_snippet(&self) -> String {
        let cleaned: String = self
            .snippet
            .chars()
            .filter(|&c| !matches!(c, '\u{200b}' | '\u{200c}' | '\u{200d}' | '\u{feff}'))
            .collect();

        cleaned.split_whitespace().collect::<Vec<_>>().join(" ")
    }
}

impl HasId for Message {
    fn id(&self) -> &str {
        &self.id
    }
}
