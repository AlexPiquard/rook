use crate::{mail::Label, thread::Thread};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Filter {
    OneLabel(Label),
    AllLabels(Label),
    Primary,
    Starred,
    All,
    Archive,
}

impl Filter {
    pub fn filter_thread(&self, thread: &Thread) -> bool {
        match self {
            Filter::OneLabel(label) => thread.has_label(label),
            Filter::AllLabels(label) => thread.all_labels(label),
            Filter::Primary => thread.has_label(&Label::Primary),
            Filter::Starred => thread.messages.iter().any(|m| m.is_starred),
            Filter::All => thread.none_of_labels(&[Label::Spam, Label::Trash, Label::Draft]),
            Filter::Archive => thread.none_of_labels(&[
                Label::Inbox,
                Label::Sent,
                Label::Draft,
                Label::Spam,
                Label::Trash,
            ]),
        }
    }
}
