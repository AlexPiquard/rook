use gettextrs::gettext;
use relm4::factory::FactoryComponent;
use relm4::gtk;
use relm4::gtk::prelude::{BoxExt, ButtonExt, CheckButtonExt, OrientableExt, WidgetExt};
use rook_core::mail::Email;

#[derive(Debug)]
pub struct ThreadRow {
    id: String,
    selected: bool,
    unread: bool,

    sender_display: String,
    subject_display: String,
    date_display: String,
}

#[derive(Debug)]
pub enum ThreadRowMsg {}

#[derive(Debug)]
pub enum ThreadRowOutput {
    SelectionChanged { id: String, selected: bool },
    MarkRead(String),
    Archive(String),
    Delete(String),
}

#[relm4::factory(pub)]
impl FactoryComponent for ThreadRow {
    type Init = ThreadRow;
    type Input = ThreadRowMsg;
    type Output = ThreadRowOutput;
    type CommandOutput = ();
    type ParentWidget = gtk::ListBox;

    view! {
        gtk::Box {
            set_orientation: gtk::Orientation::Horizontal,
            set_spacing: 12,
            set_margin_top: 6,
            set_margin_bottom: 6,
            set_margin_start: 12,
            set_margin_end: 12,

            gtk::CheckButton {
                #[watch]
                set_active: self.selected,
                connect_toggled[sender, id = self.id.clone()] => move |btn| {
                    let _ = sender.output(ThreadRowOutput::SelectionChanged {
                        id: id.clone(),
                        selected: btn.is_active(),
                    });
                },
            },

            gtk::Label {
                set_width_request: 150,
                set_halign: gtk::Align::Start,
                set_ellipsize: gtk::pango::EllipsizeMode::End,
                #[watch]
                set_label: &self.sender_display,
            },

            gtk::Label {
                set_halign: gtk::Align::Start,
                set_hexpand: true,
                set_ellipsize: gtk::pango::EllipsizeMode::End,
                add_css_class: "heading",
                #[watch]
                set_label: &self.subject_display,
            },

            gtk::Label {
                set_width_request: 100,
                set_halign: gtk::Align::End,
                add_css_class: "dimmed",
                #[watch]
                set_label: &self.date_display,
            },

            gtk::MenuButton {
                set_icon_name: "view-more-symbolic",
                add_css_class: "flat",
                set_tooltip_text: Some(&gettext("Actions")),

                #[wrap(Some)]
                set_popover = &gtk::Popover {
                    set_width_request: 180,

                    gtk::Box {
                        set_orientation: gtk::Orientation::Vertical,
                        set_spacing: 2,

                        gtk::Button {
                            set_icon_name: "mail-mark-read-symbolic",
                            set_label: &gettext("Mark as read"),
                            set_halign: gtk::Align::Start,
                            add_css_class: "flat",
                            connect_clicked[sender, id = self.id.clone()] => move |_| {
                                let _ = sender.output(ThreadRowOutput::MarkRead(id.clone()));
                            },
                        },

                        gtk::Button {
                            set_icon_name: "folder-symbolic",
                            set_label: &gettext("Archive"),
                            set_halign: gtk::Align::Start,
                            add_css_class: "flat",
                            connect_clicked[sender, id = self.id.clone()] => move |_| {
                                let _ = sender.output(ThreadRowOutput::Archive(id.clone()));
                            },
                        },

                        gtk::Button {
                            set_icon_name: "user-trash-symbolic",
                            set_label: &gettext("Delete"),
                            set_halign: gtk::Align::Start,
                            add_css_class: "flat",
                            connect_clicked[sender, id = self.id.clone()] => move |_| {
                                let _ = sender.output(ThreadRowOutput::Delete(id.clone()));
                            },
                        },
                    },
                },
            },
        }
    }

    fn init_model(
        init: Self::Init,
        _index: &Self::Index,
        _sender: relm4::prelude::FactorySender<Self>,
    ) -> Self {
        init
    }
}

impl ThreadRow {
    pub fn from_email(email: &Email, selected: bool) -> Self {
        let sender_display = email
            .from
            .as_ref()
            .map(|address| {
                address
                    .name
                    .clone()
                    .unwrap_or_else(|| address.address.clone())
            })
            .unwrap_or_else(|| gettext("Unknown sender"));

        let subject_display = if email.subject.is_empty() {
            gettext("(no subject)")
        } else {
            email.subject.clone()
        };

        Self {
            id: email.thread_id.clone().unwrap_or(email.id.clone()),
            selected,
            unread: false, // TODO
            sender_display,
            subject_display,
            date_display: email.received_at_fmt(),
        }
    }
}
