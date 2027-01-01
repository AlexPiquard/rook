use relm4::adw;
use relm4::adw::prelude::{ActionRowExt, PreferencesRowExt};
use relm4::factory::{DynamicIndex, FactoryComponent, FactorySender};
use relm4::gtk;
use relm4::gtk::glib::prelude::Cast;
use relm4::gtk::prelude::ListBoxRowExt;
use rook_core::session::Session;

#[derive(Debug)]
pub(super) enum AccountItem {
    Session(Session),
    AddAccount,
}

#[derive(Debug)]
pub(super) struct AccountRow {
    item: AccountItem,
}

impl FactoryComponent for AccountRow {
    type Init = AccountItem;
    type Input = ();
    type Output = ();
    type CommandOutput = ();
    type ParentWidget = adw::ExpanderRow;
    type Root = gtk::Widget;
    type Widgets = ();
    type Index = DynamicIndex;

    fn init_model(init: Self::Init, _index: &Self::Index, _sender: FactorySender<Self>) -> Self {
        Self { item: init }
    }

    fn init_root(&self) -> Self::Root {
        match &self.item {
            AccountItem::Session(session) => {
                let title = session.email().unwrap_or_else(|| session.name());
                let initial: String = title.chars().next().unwrap_or('?').to_uppercase().collect();

                let row = adw::ActionRow::new();
                row.set_title(title);
                row.set_title_lines(1);
                row.set_activatable(true);
                row.set_selectable(false);

                let avatar = adw::Avatar::new(32, Some(initial.as_str()), true);
                row.add_prefix(&avatar);

                row.upcast::<gtk::Widget>()
            }
            AccountItem::AddAccount => {
                let row = adw::ButtonRow::new();
                row.set_title("Add account");
                row.set_start_icon_name(Some("list-add-symbolic"));
                row.set_activatable(true);

                row.upcast::<gtk::Widget>()
            }
        }
    }

    fn init_widgets(
        &mut self,
        _index: &Self::Index,
        _root: Self::Root,
        _returned_widget: &<Self::ParentWidget as relm4::factory::FactoryView>::ReturnedWidget,
        _sender: FactorySender<Self>,
    ) -> Self::Widgets {
        ()
    }
}
