use anyhow::Result;
use gettextrs::gettext;
use relm4::{
    AsyncComponentSender, Component, ComponentController, Controller,
    actions::{AccelsPlus, RelmAction, RelmActionGroup},
    adw,
    component::{AsyncComponent, AsyncComponentParts},
    gtk::{self, glib::object::Cast},
    main_application,
};

use gtk::prelude::{
    ApplicationExt, BoxExt, ButtonExt, CheckButtonExt, GtkWindowExt, ListBoxRowExt, OrientableExt,
    PopoverExt, SettingsExt, ToggleButtonExt, WidgetExt,
};
use gtk::{gio, glib};
use rook_core::{
    mail::Email,
    session::{Session, SessionStore},
};

use crate::modals::{about::AboutDialog, connect::DialogOutput, shortcuts::ShortcutsDialog};
use crate::{client, modals::connect::ConnectDialog};
use crate::{
    config::{APP_ID, PROFILE},
    modals::connect::DialogMsg,
};

pub(super) struct App {
    status: String,
    loading: bool,
    emails: Vec<Email>,
    connect_dialog: Controller<ConnectDialog>,
    session_store: SessionStore,
}

#[derive(Debug)]
pub(super) enum AppMsg {
    Quit,
    AskConnect,
    ConnectClient(String),
    FetchSession(String),
}

#[derive(Debug)]
pub(super) enum AppCmd {
    MailsLoaded(Vec<Email>),
    ConnectionFailed(String),
    RefreshedSession(Session),
    ClientConnected(Session),
}

relm4::new_action_group!(pub(super) WindowActionGroup, "win");
relm4::new_stateless_action!(PreferencesAction, WindowActionGroup, "preferences");
relm4::new_stateless_action!(pub(super) ShortcutsAction, WindowActionGroup, "show-help-overlay");
relm4::new_stateless_action!(AboutAction, WindowActionGroup, "about");
relm4::new_stateless_action!(QuitAction, WindowActionGroup, "quit");

#[relm4::component(pub async)]
impl AsyncComponent for App {
    type Init = ();
    type Input = AppMsg;
    type Output = ();
    type Widgets = AppWidgets;
    type CommandOutput = AppCmd;

    menu! {
        primary_menu: {
            section! {
                &gettext("_Preferences") => PreferencesAction,
                &gettext("_Keyboard") => ShortcutsAction,
                &gettext("_About Rook") => AboutAction,
            }
        }
    }

    view! {
        main_window = adw::ApplicationWindow::new(&main_application()) {
            set_visible: true,

            connect_close_request[sender] => move |_| {
                sender.input(AppMsg::Quit);
                glib::Propagation::Stop
            },

            add_css_class?: if *PROFILE == "Devel" {
                    Some("devel")
                } else {
                    None
                },

            gtk::Box {
                set_orientation: gtk::Orientation::Vertical,

                #[name = "split_view"]
                adw::OverlaySplitView {
                    set_vexpand: true,
                    set_show_sidebar: true,
                    set_min_sidebar_width: 180.0,
                    set_max_sidebar_width: 280.0,
                    set_sidebar_width_fraction: 0.22,

                    #[wrap(Some)]
                    set_sidebar = &gtk::Box {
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

                        gtk::ListBox {
                            add_css_class: "navigation-sidebar",
                            set_selection_mode: gtk::SelectionMode::Single,
                            set_margin_bottom: 6,
                            set_margin_start: 6,
                            set_margin_end: 6,

                            gtk::ListBoxRow {
                                gtk::Label {
                                    set_label: &gettext("Inbox"),
                                    set_halign: gtk::Align::Start,
                                    set_margin_top: 10,
                                    set_margin_bottom: 10,
                                    set_margin_start: 10,
                                    set_margin_end: 10,
                                }
                            },
                            gtk::ListBoxRow {
                                gtk::Label {
                                    set_label: &gettext("Starred"),
                                    set_halign: gtk::Align::Start,
                                    set_margin_top: 10,
                                    set_margin_bottom: 10,
                                    set_margin_start: 10,
                                    set_margin_end: 10,
                                }
                            },
                            gtk::ListBoxRow {
                                gtk::Label {
                                    set_label: &gettext("Sent"),
                                    set_halign: gtk::Align::Start,
                                    set_margin_top: 10,
                                    set_margin_bottom: 10,
                                    set_margin_start: 10,
                                    set_margin_end: 10,
                                }
                            },
                            gtk::ListBoxRow {
                                gtk::Label {
                                    set_label: &gettext("Archive"),
                                    set_halign: gtk::Align::Start,
                                    set_margin_top: 10,
                                    set_margin_bottom: 10,
                                    set_margin_start: 10,
                                    set_margin_end: 10,
                                }
                            },
                        }
                    },

                    #[wrap(Some)]
                    set_content = &adw::ToolbarView {
                        set_top_bar_style: adw::ToolbarStyle::Flat,

                        add_top_bar = &adw::HeaderBar {
                            set_show_title: false,
                            set_show_end_title_buttons: true,

                            pack_start = &gtk::ToggleButton {
                                set_icon_name: "sidebar-show-symbolic",
                                set_tooltip_text: Some(&gettext("Toggle sidebar")),
                                set_active: true,
                                #[watch]
                                #[block_signal(toggle_sidebar_handler)]
                                set_active: split_view.shows_sidebar(),
                                connect_toggled[split_view] => move |btn| {
                                    split_view.set_show_sidebar(btn.is_active());
                                } @toggle_sidebar_handler,
                            },

                            pack_end = &gtk::MenuButton {
                                set_icon_name: "open-menu-symbolic",
                                set_menu_model: Some(&primary_menu),
                            }
                        },

                        #[wrap(Some)]
                        set_content = &gtk::Box {
                            add_css_class: "background",
                            set_orientation: gtk::Orientation::Vertical,
                            set_vexpand: true,

                            #[name = "loading_spinner"]
                            gtk::Spinner {
                                #[watch]
                                set_visible: model.loading,
                                #[watch]
                                set_spinning: model.loading,
                                set_halign: gtk::Align::Center,
                                set_valign: gtk::Align::Center,
                                set_vexpand: true,
                                set_size_request: (48, 48),
                            },

                            gtk::ScrolledWindow {
                                #[watch]
                                set_visible: !model.loading,
                                set_vexpand: true,
                                set_hexpand: true,

                                #[name = "mail_list"]
                                gtk::ListBox {
                                    set_selection_mode: gtk::SelectionMode::None,
                                },
                            },
                        },
                    },
                }
            }

        }
    }

    async fn init(
        _init: Self::Init,
        root: Self::Root,
        sender: AsyncComponentSender<Self>,
    ) -> AsyncComponentParts<Self> {
        let connect_dialog = ConnectDialog::builder().launch(()).forward(
            sender.input_sender(),
            |output| match output {
                DialogOutput::Connect(client_name) => AppMsg::ConnectClient(client_name),
            },
        );

        let session_store = match SessionStore::load(glib::user_data_dir()).await {
            Ok(s) => s,
            Err(e) => {
                tracing::error!("failed to load sessions: {e:#}");
                SessionStore::default(glib::user_data_dir())
            }
        };

        let model = Self {
            status: "Connect to see your emails".into(),
            loading: false,
            emails: Vec::new(),
            connect_dialog,
            session_store,
        };

        let widgets = view_output!();

        widgets
            .account_list
            .select_row(Some(&widgets.active_account_row));

        let app = root.application().unwrap();
        let mut actions = RelmActionGroup::<WindowActionGroup>::new();

        let shortcuts_action = RelmAction::<ShortcutsAction>::new_stateless(move |_| {
            ShortcutsDialog::builder().launch(()).detach();
        });

        let about_action = RelmAction::<AboutAction>::new_stateless(move |_| {
            AboutDialog::builder().launch(()).detach();
        });

        let quit_sender = sender.clone();
        let quit_action = RelmAction::<QuitAction>::new_stateless(move |_| {
            quit_sender.input(AppMsg::Quit);
        });

        // Connect action with hotkeys
        app.set_accelerators_for_action::<QuitAction>(&["<Control>q"]);

        actions.add_action(shortcuts_action);
        actions.add_action(about_action);
        actions.add_action(quit_action);
        actions.register_for_widget(&widgets.main_window);

        widgets.load_window_size();

        let tx = sender.input_sender().clone();
        if let Some(active_session) = model.session_store.active() {
            let _ = tx.send(AppMsg::FetchSession(active_session.name().to_string()));
        } else {
            let _ = tx.send(AppMsg::AskConnect);
        }

        AsyncComponentParts { model, widgets }
    }

    async fn update(
        &mut self,
        message: Self::Input,
        sender: AsyncComponentSender<Self>,
        root: &Self::Root,
    ) {
        match message {
            AppMsg::Quit => main_application().quit(),
            AppMsg::AskConnect => self
                .connect_dialog
                .emit(DialogMsg::Open(root.clone().upcast())),
            AppMsg::ConnectClient(client_name) => {
                self.status = format!("Connecting to {client_name}...");
                self.loading = true;
                client::connect_and_fetch_email_list(sender, client_name);
            }
            AppMsg::FetchSession(session_name) => {
                self.status = format!("Fetching emails for {session_name} session...");
                self.loading = true;

                let Some(session) = self.session_store.get(&session_name) else {
                    tracing::error!(
                        "failed to fetch session {session_name}: no session with that name"
                    );
                    return;
                };
                client::fetch_email_list(sender, session.clone());
            }
        }
    }

    async fn update_cmd(
        &mut self,
        message: Self::CommandOutput,
        _: AsyncComponentSender<Self>,
        _: &Self::Root,
    ) {
        match message {
            AppCmd::MailsLoaded(emails) => {
                self.emails = emails;
                self.status = format!("{} emails", self.emails.len());
                self.loading = false;
            }
            AppCmd::ConnectionFailed(error) => {
                tracing::error!("Connection failed: {error}");
                self.status = format!("Connection failed: {error}");
                self.loading = false;
            }
            AppCmd::RefreshedSession(session) => {
                self.save_session(session, false);
            }
            AppCmd::ClientConnected(session) => {
                self.save_session(session, true);
            }
        }
    }

    fn post_view() {
        widgets.mail_list.remove_all();
        for email in &model.emails {
            widgets.mail_list.append(&mail_row(email));
        }
    }

    fn shutdown(&mut self, widgets: &mut Self::Widgets, _output: relm4::Sender<Self::Output>) {
        widgets.save_window_size().unwrap();
    }
}

fn mail_row(email: &Email) -> gtk::ListBoxRow {
    let row = gtk::ListBoxRow::new();

    let content = gtk::Box::builder()
        .orientation(gtk::Orientation::Horizontal)
        .spacing(12)
        .margin_top(6)
        .margin_bottom(6)
        .margin_start(12)
        .margin_end(12)
        .build();

    let check = gtk::CheckButton::new();
    check.set_active(false);

    let sender = email
        .from
        .as_ref()
        .map(|address| {
            address
                .name
                .clone()
                .unwrap_or_else(|| address.address.clone())
        })
        .unwrap_or_else(|| gettext("Unknown sender"));

    let sender_label = gtk::Label::builder()
        .label(sender)
        .width_request(150)
        .halign(gtk::Align::Start)
        .ellipsize(gtk::pango::EllipsizeMode::End)
        .build();

    let subject = if email.subject.is_empty() {
        gettext("(no subject)")
    } else {
        email.subject.clone()
    };

    let subject_label = gtk::Label::builder()
        .label(subject)
        .halign(gtk::Align::Start)
        .hexpand(true)
        .ellipsize(gtk::pango::EllipsizeMode::End)
        .build();
    subject_label.add_css_class("heading");

    let date = email.received_at_fmt();

    let date_label = gtk::Label::builder()
        .label(date)
        .width_request(100)
        .halign(gtk::Align::End)
        .build();
    date_label.add_css_class("dimmed");

    let menu_button = gtk::MenuButton::new();
    menu_button.set_icon_name("view-more-symbolic");
    menu_button.add_css_class("flat");
    menu_button.set_tooltip_text(Some(&gettext("Actions")));

    let popover = gtk::Popover::new();
    popover.set_width_request(180);

    let actions = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(2)
        .build();

    for (icon, label) in [
        ("mail-mark-read-symbolic", gettext("Mark as read")),
        ("folder-symbolic", gettext("Archive")),
        ("user-trash-symbolic", gettext("Delete")),
    ] {
        let action = gtk::Button::builder().icon_name(icon).label(label).build();
        action.set_halign(gtk::Align::Start);
        action.add_css_class("flat");
        actions.append(&action);
    }

    popover.set_child(Some(&actions));
    menu_button.set_popover(Some(&popover));

    content.append(&check);
    content.append(&sender_label);
    content.append(&subject_label);
    content.append(&date_label);
    content.append(&menu_button);

    row.set_child(Some(&content));
    row
}

impl App {
    fn save_session(&mut self, session: Session, save_store: bool) {
        self.session_store.upsert_session(session.clone());
        let store = self.session_store.clone();
        relm4::spawn(async move {
            if save_store && let Err(e) = store.save().await {
                tracing::error!("failed to save session: {e:#}");
            }
            if let Err(e) = store.persist_creds(&session).await {
                tracing::error!("failed to persist new session: {e:#}");
            }
        });
    }
}

impl AppWidgets {
    fn save_window_size(&self) -> Result<(), glib::BoolError> {
        let settings = gio::Settings::new(*APP_ID);
        let (width, height) = self.main_window.default_size();

        settings.set_int("window-width", width)?;
        settings.set_int("window-height", height)?;

        settings.set_boolean("is-maximized", self.main_window.is_maximized())?;

        Ok(())
    }

    fn load_window_size(&self) {
        let settings = gio::Settings::new(*APP_ID);

        let width = settings.int("window-width");
        let height = settings.int("window-height");
        let is_maximized = settings.boolean("is-maximized");

        self.main_window.set_default_size(width, height);

        if is_maximized {
            self.main_window.maximize();
        }
    }
}
