use crate::{
    has_id::HasId,
    mail::{Label, Message},
};

#[derive(Debug, Clone)]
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

    pub fn has_label(&self, label: &Label) -> bool {
        self.messages.iter().any(|m| m.labels.contains(label))
    }

    pub fn all_labels(&self, label: &Label) -> bool {
        self.messages.iter().all(|m| m.labels.contains(label))
    }

    pub fn none_of_labels(&self, labels: &[Label]) -> bool {
        !self
            .messages
            .iter()
            .all(|m| m.labels.iter().any(|f| labels.contains(f)))
    }
}

impl HasId for Thread {
    fn id(&self) -> &str {
        &self.id
    }
}
