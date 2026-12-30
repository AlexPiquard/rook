use chrono::{DateTime, Utc};
use gettextrs::gettext;
use relm4::factory::FactoryComponent;
use relm4::gtk::prelude::{BoxExt, ButtonExt, CheckButtonExt, OrientableExt, WidgetExt};
use relm4::gtk::{self, glib};
use rook_core::thread::Thread;

#[derive(Debug)]
pub struct ThreadRow {
    id: String,
    selected: bool,
    unread: bool,
    pub date: DateTime<Utc>,

    sender_display: String,
    subject_display: String,
    snippet: String,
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
                #[watch]
                set_css_classes: if self.unread { &["heading"] } else { &[] },
            },

            gtk::Label {
                set_halign: gtk::Align::Start,
                set_hexpand: true,
                set_ellipsize: gtk::pango::EllipsizeMode::End,
                set_use_markup: true,
                #[watch]
                set_markup: &Self::format_subject_markup(self),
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
    pub fn from_thread(thread: &Thread, selected: bool) -> Self {
        let msg = thread.first_message();
        let last_msg = thread.last_message();
        let sender_display = msg
            .from
            .as_ref()
            .map(|address| {
                address
                    .name
                    .clone()
                    .unwrap_or_else(|| address.address.clone())
            })
            .unwrap_or_else(|| gettext("Unknown sender"));

        let subject_display = if msg.subject.is_empty() {
            gettext("(no subject)")
        } else {
            msg.subject.clone()
        };

        Self {
            id: thread.id.to_owned(),
            selected,
            unread: !thread.messages.iter().all(|msg| msg.is_read),
            date: last_msg.received_at,
            sender_display,
            subject_display,
            snippet: last_msg.clean_snippet(),
            date_display: last_msg.received_at_fmt(),
        }
    }

    fn format_subject_markup(&self) -> String {
        let subj = glib::markup_escape_text(&self.subject_display);
        let snip = glib::markup_escape_text(self.snippet.trim());

        let args = if self.unread { " weight=\"bold\"" } else { "" };

        if snip.is_empty() {
            format!("<span {args}>{subj}</span>")
        } else {
            format!("<span {args}>{subj}</span> <span alpha=\"65%\">— {snip}</span>")
        }
    }
}
