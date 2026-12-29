use crate::{mail::Folder, thread::Thread};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Filter {
    OneFolder(Folder),
    AllFolders(Folder),
    Starred,
}

impl Filter {
    pub fn filter_thread(&self, thread: &Thread) -> bool {
        match self {
            Filter::OneFolder(folder) => thread.has_folder(folder),
            Filter::AllFolders(folder) => thread.all_folders(folder),
            Filter::Starred => thread.messages.iter().any(|m| m.is_starred),
        }
    }

    pub const ALL: [(&str, Self); 7] = [
        ("Inbox", Filter::OneFolder(Folder::Inbox)),
        ("Starred", Filter::Starred),
        ("Sent", Filter::OneFolder(Folder::Sent)),
        ("Draft", Filter::OneFolder(Folder::Draft)),
        ("Spam", Filter::AllFolders(Folder::Spam)),
        ("Trash", Filter::AllFolders(Folder::Trash)),
        ("Archive", Filter::AllFolders(Folder::Archive)),
    ];
}
