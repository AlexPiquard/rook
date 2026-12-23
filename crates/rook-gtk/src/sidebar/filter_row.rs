use gettextrs::gettext;
use relm4::factory::FactoryComponent;
use relm4::gtk::prelude::WidgetExt;
use relm4::gtk::{self};

use crate::sidebar::filter::Filter;

#[derive(Debug)]
pub(super) struct FilterRow {
    pub(super) filter: Filter,
}

#[relm4::factory(pub(super))]
impl FactoryComponent for FilterRow {
    type Init = Filter;
    type Input = ();
    type Output = ();
    type CommandOutput = ();
    type ParentWidget = gtk::ListBox;

    view! {
        gtk::ListBoxRow {
            gtk::Label {
                set_label: &gettext(self.filter.to_string()),
                set_halign: gtk::Align::Start,
                set_margin_top: 10,
                set_margin_bottom: 10,
                set_margin_start: 10,
                set_margin_end: 10,
            }
        },
    }

    fn init_model(
        init: Self::Init,
        _index: &Self::Index,
        _sender: relm4::prelude::FactorySender<Self>,
    ) -> Self {
        Self { filter: init }
    }
}
