use std::sync::LazyLock;

use gettextrs::gettext;
use relm4::adw;
use relm4::adw::prelude::{ExpanderRowExt, PreferencesRowExt};
use relm4::factory::FactoryVecDeque;
use relm4::gtk;
use relm4::gtk::prelude::{ListBoxRowExt, OrientableExt, WidgetExt};
use relm4::{ComponentParts, ComponentSender, SimpleComponent};
use rook_core::filter::Filter;
use rook_core::session::Session;

use crate::sidebar::account_row::{AccountItem, AccountRow};
use crate::sidebar::folder_row::FolderRow;
use crate::sidebar::sidebar_folder::SidebarFolder;

mod account_row;
mod folder_row;
mod sidebar_folder;

pub static DEFAULT_FILTER: LazyLock<Filter> =
    LazyLock::new(|| sidebar_folder::SidebarFolder::DEFAULT.filter());

#[derive(Debug)]
pub(super) struct Sidebar {
    folders: FactoryVecDeque<FolderRow>,
    accounts: FactoryVecDeque<AccountRow>,
    // TODO: useless things here?
    active_label: String,
    active_initial: String,
    active_folder: SidebarFolder,
}

#[derive(Debug)]
pub(super) enum SidebarOutput {
    Filter(Filter),
}

#[relm4::component(pub(super))]
impl SimpleComponent for Sidebar {
    type Init = (Vec<Session>, Option<String>);
    type Input = (Vec<Session>, Option<String>);
    type Output = SidebarOutput;

    view! {
        gtk::Box {
            set_orientation: gtk::Orientation::Vertical,

            #[name = "account_list"]
            gtk::ListBox {
                add_css_class: "boxed-list",
                set_selection_mode: gtk::SelectionMode::Single,
                set_margin_top: 12,
                set_margin_bottom: 12,
                set_margin_start: 12,
                set_margin_end: 12,

                #[local_ref]
                active_account_row -> adw::ExpanderRow {
                    #[watch]
                    set_title: model.active_label.as_str(),
                    set_title_lines: 1,

                    add_prefix = &adw::Avatar {
                        set_size: 32,
                        add_css_class: "accent",
                        #[watch]
                        set_text: if model.active_initial.is_empty() {
                            None
                        } else {
                            Some(model.active_initial.as_str())
                        },
                    },
                },
            },

            #[local_ref]
            folders_box -> gtk::ListBox {
                add_css_class: "navigation-sidebar",
                set_selection_mode: gtk::SelectionMode::Single,

                set_margin_bottom: 6,
                set_margin_start: 6,
                set_margin_end: 6,

                connect_row_activated[sender] => move |_, row| {
                    let folder = SidebarFolder::ALL[row.index() as usize].clone();
                    let _ = sender.output(SidebarOutput::Filter(folder.filter()));
                }
            }
        },
    }

    fn init(
        (sessions, active_name): Self::Init,
        root: Self::Root,
        sender: ComponentSender<Self>,
    ) -> ComponentParts<Self> {
        let mut folders: FactoryVecDeque<FolderRow> = FactoryVecDeque::builder()
            .launch(gtk::ListBox::default())
            .detach();

        {
            let mut guard = folders.guard();
            for folder in SidebarFolder::ALL {
                guard.push_back(folder);
            }
        }

        let accounts: FactoryVecDeque<AccountRow> = FactoryVecDeque::builder()
            .launch(adw::ExpanderRow::default())
            .detach();

        let mut model = Self {
            folders,
            accounts,
            active_label: String::new(),
            active_initial: String::new(),
            active_folder: SidebarFolder::DEFAULT,
        };
        model.set_accounts(sessions, active_name);

        let active_account_row = model.accounts.widget().clone();
        let folders_box = model.folders.widget();
        model.select_folder(model.active_folder.clone());
        let widgets = view_output!();

        ComponentParts { model, widgets }
    }

    fn update(&mut self, (sessions, active_name): Self::Input, _sender: ComponentSender<Self>) {
        self.set_accounts(sessions, active_name);
    }
}

impl Sidebar {
    fn set_accounts(&mut self, sessions: Vec<Session>, active_name: Option<String>) {
        let active_id = active_name.or_else(|| sessions.first().map(|s| s.name().to_owned()));

        self.active_label = active_id
            .as_deref()
            .and_then(|id| sessions.iter().find(|s| s.name() == id))
            .map(|s| s.email().unwrap_or_else(|| s.name()).to_owned())
            .unwrap_or_else(|| gettext("No account"));
        self.active_initial = self
            .active_label
            .chars()
            .next()
            .map(|c| c.to_uppercase().collect())
            .unwrap_or_default();

        let mut guard = self.accounts.guard();
        guard.clear();
        for session in sessions {
            if Some(session.name()) != active_id.as_deref() {
                guard.push_back(AccountItem::Session(session));
            }
        }
        guard.push_back(AccountItem::AddAccount);
    }

    fn select_folder(&self, target: SidebarFolder) {
        if let Some(index) = self.folders.iter().position(|row| row.folder == target) {
            let list_box = self.folders.widget();
            if let Some(row) = list_box.row_at_index(index as i32) {
                list_box.select_row(Some(&row));
            }
        }
    }
}
