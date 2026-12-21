use serde::{Deserialize, Serialize};

use crate::{has_id::HasId, mail::Message};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Thread {
    pub id: String,
    pub messages: Vec<Message>,
}

impl Thread {
    pub fn first_message(&self) -> &Message {
        self.messages.first().expect("should not be empty")
    }

    pub fn last_message(&self) -> &Message {
        self.messages.last().expect("should not be empty")
    }
}

impl HasId for Thread {
    fn id(&self) -> &str {
        &self.id
    }
}
