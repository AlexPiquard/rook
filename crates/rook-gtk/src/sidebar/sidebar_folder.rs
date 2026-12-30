use std::fmt::Display;

use rook_core::{filter::Filter, mail::Label};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SidebarFolder {
    Primary,
    Starred,
    Sent,
    Draft,
    All,
    Spam,
    Trash,
    Archive,
}

impl SidebarFolder {
    pub const ALL: [Self; 8] = [
        SidebarFolder::Primary,
        SidebarFolder::Starred,
        SidebarFolder::Sent,
        SidebarFolder::Draft,
        SidebarFolder::All,
        SidebarFolder::Spam,
        SidebarFolder::Trash,
        SidebarFolder::Archive,
    ];

    pub const DEFAULT: SidebarFolder = SidebarFolder::Primary;

    pub fn filter(&self) -> Filter {
        match self {
            Self::Primary => Filter::Primary,
            Self::Starred => Filter::Starred,
            Self::Sent => Filter::OneLabel(Label::Sent),
            Self::Draft => Filter::OneLabel(Label::Draft),
            Self::All => Filter::All,
            Self::Spam => Filter::AllLabels(Label::Spam),
            Self::Trash => Filter::AllLabels(Label::Trash),
            Self::Archive => Filter::Archive,
        }
    }
}

impl Display for SidebarFolder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}
