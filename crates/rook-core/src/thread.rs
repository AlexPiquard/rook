use crate::{
    has_id::HasId,
    mail::{Folder, Message},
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

    pub fn has_folder(&self, folder: &Folder) -> bool {
        self.messages.iter().any(|f| f.folders.contains(folder))
    }

    pub fn all_folders(&self, folder: &Folder) -> bool {
        self.messages.iter().all(|f| f.folders.contains(folder))
    }
}

impl HasId for Thread {
    fn id(&self) -> &str {
        &self.id
    }
}
