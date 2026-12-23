use relm4::adw;
use relm4::factory::FactoryVecDeque;
use relm4::gtk;
use relm4::gtk::prelude::{BoxExt, ListBoxRowExt, OrientableExt, WidgetExt};
use relm4::{ComponentParts, ComponentSender, SimpleComponent};

use crate::sidebar::filter::Filter;
use crate::sidebar::filter_row::FilterRow;

pub mod filter;
mod filter_row;

#[derive(Debug)]
pub(super) struct Sidebar {
    filters: FactoryVecDeque<FilterRow>,
    active_filter: Filter,
}

#[derive(Debug)]
pub(super) enum SidebarOutput {
    Filter(Filter),
}

#[relm4::component(pub(super))]
impl SimpleComponent for Sidebar {
    type Init = ();
    type Input = ();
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

                #[name = "active_account_row"]
                gtk::ListBoxRow {
                    set_selectable: true,
                    gtk::Box {
                        set_orientation: gtk::Orientation::Horizontal,
                        set_spacing: 10,
                        set_margin_top: 8,
                        set_margin_bottom: 8,
                        set_margin_start: 8,
                        set_margin_end: 8,

                        adw::Avatar {
                            set_size: 32,
                            set_text: Some("P"),
                            add_css_class: "accent",
                        },
                        gtk::Label {
                            set_label: "personal@gmail.com",
                            set_halign: gtk::Align::Start,
                            set_hexpand: true,
                            set_ellipsize: gtk::pango::EllipsizeMode::End,
                        }
                    }
                },
                gtk::ListBoxRow {
                    set_selectable: false,
                    gtk::Box {
                        set_orientation: gtk::Orientation::Horizontal,
                        set_spacing: 10,
                        set_margin_top: 8,
                        set_margin_bottom: 8,
                        set_margin_start: 8,
                        set_margin_end: 8,

                        adw::Avatar {
                            set_size: 32,
                            set_text: Some("W"),
                        },
                        gtk::Label {
                            set_label: "work@example.com",
                            set_halign: gtk::Align::Start,
                            set_hexpand: true,
                            set_ellipsize: gtk::pango::EllipsizeMode::End,
                        }
                    }
                },
            },

            #[local_ref]
            filters_box -> gtk::ListBox {
                add_css_class: "navigation-sidebar",
                set_selection_mode: gtk::SelectionMode::Single,

                set_margin_bottom: 6,
                set_margin_start: 6,
                set_margin_end: 6,

                connect_row_activated[sender] => move |_, row| {
                    let filter = Filter::ALL[row.index() as usize].clone();
                    let _ = sender.output(SidebarOutput::Filter(filter));
                }
            }
        },
    }

    fn init(
        _params: Self::Init,
        root: Self::Root,
        sender: ComponentSender<Self>,
    ) -> ComponentParts<Self> {
        let mut filters: FactoryVecDeque<FilterRow> = FactoryVecDeque::builder()
            .launch(gtk::ListBox::default())
            .detach();

        {
            let mut guard = filters.guard();
            for filter in Filter::ALL {
                guard.push_back(filter);
            }
        }

        let model = Self {
            filters,
            active_filter: Filter::DEFAULT,
        };

        let filters_box = model.filters.widget();
        model.select_filter(model.active_filter.clone());
        let widgets = view_output!();

        widgets
            .account_list
            .select_row(Some(&widgets.active_account_row));

        ComponentParts { model, widgets }
    }
}

impl Sidebar {
    fn select_filter(&self, target: Filter) {
        if let Some(index) = self.filters.iter().position(|row| row.filter == target) {
            let list_box = self.filters.widget();
            if let Some(row) = list_box.row_at_index(index as i32) {
                list_box.select_row(Some(&row));
            }
        }
    }
}
