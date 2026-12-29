use std::fmt::Display;

use rook_core::{filter::Filter, mail::Folder};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SidebarFolder {
    Inbox,
    Starred,
    Sent,
    Draft,
    Spam,
    Trash,
    Archive,
}

impl SidebarFolder {
    pub const ALL: [Self; 7] = [
        SidebarFolder::Inbox,
        SidebarFolder::Starred,
        SidebarFolder::Sent,
        SidebarFolder::Draft,
        SidebarFolder::Spam,
        SidebarFolder::Trash,
        SidebarFolder::Archive,
    ];

    pub const DEFAULT: SidebarFolder = SidebarFolder::Inbox;

    pub fn filter(&self) -> Filter {
        match self {
            Self::Inbox => Filter::OneFolder(Folder::Inbox),
            Self::Starred => Filter::Starred,
            Self::Sent => Filter::OneFolder(Folder::Sent),
            Self::Draft => Filter::OneFolder(Folder::Draft),
            Self::Spam => Filter::AllFolders(Folder::Spam),
            Self::Trash => Filter::AllFolders(Folder::Trash),
            Self::Archive => Filter::AllFolders(Folder::Archive),
        }
    }
}

impl Display for SidebarFolder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}
