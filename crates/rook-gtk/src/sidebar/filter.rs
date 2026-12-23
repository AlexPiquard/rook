use core::fmt;

use rook_core::{mail::Folder, thread::Thread};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Filter {
    Inbox,
    Starred,
    Sent,
    Draft,
    Spam,
    Trash,
    Archive,
}

impl Filter {
    pub fn filter_thread(&self, thread: &Thread) -> bool {
        match self {
            Filter::Inbox => thread.has_folder(Folder::Inbox),
            Filter::Sent => thread.has_folder(Folder::Sent),
            Filter::Starred => thread.messages.iter().any(|m| m.is_starred),
            Filter::Draft => thread.has_folder(Folder::Draft),
            Filter::Spam => thread.all_folders(Folder::Spam),
            Filter::Trash => thread.all_folders(Folder::Trash),
            Filter::Archive => thread.all_folders(Folder::Archive),
        }
    }

    pub const ALL: [Self; 7] = [
        Filter::Inbox,
        Filter::Starred,
        Filter::Sent,
        Filter::Draft,
        Filter::Spam,
        Filter::Trash,
        Filter::Archive,
    ];

    pub const DEFAULT: Filter = Filter::Inbox;
}

impl fmt::Display for Filter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}", self)
    }
}
