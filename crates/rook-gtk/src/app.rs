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

use gtk::prelude::{ApplicationExt, GtkWindowExt, OrientableExt, SettingsExt, WidgetExt};
use gtk::{gio, glib};
use rook_core::session::{Session, SessionStore};

use crate::modals::{about::AboutDialog, connect::DialogOutput, shortcuts::ShortcutsDialog};
use crate::{client, modals::connect::ConnectDialog};
use crate::{
    config::{APP_ID, PROFILE},
    modals::connect::DialogMsg,
};

pub(super) struct App {
    status: String,
    mail_titles: Vec<String>,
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
    MailsLoaded(Vec<String>),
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

                adw::HeaderBar {
                    pack_end = &gtk::MenuButton {
                        set_icon_name: "open-menu-symbolic",
                        set_menu_model: Some(&primary_menu),
                    }
                },

                gtk::Box {
                    set_orientation: gtk::Orientation::Horizontal,
                    set_vexpand: true,

                    gtk::ScrolledWindow {
                        set_vexpand: true,
                        set_hexpand: true,

                        #[name = "mail_list"]
                        gtk::ListBox {
                            set_selection_mode: gtk::SelectionMode::None,
                        },
                    },

                    gtk::Box {
                        set_orientation: gtk::Orientation::Vertical,
                        set_hexpand: true,

                        #[name = "connect_label"]
                        gtk::Label {
                            #[watch]
                            set_label: &model.status,
                            set_wrap: true,
                            set_xalign: 0.0,
                            set_margin_top: 12,
                            set_margin_start: 12,
                            set_margin_end: 12,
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
            mail_titles: Vec::new(),
            connect_dialog,
            session_store,
        };

        let widgets = view_output!();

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
                client::connect_and_fetch_email_subjects(sender, client_name);
            }
            AppMsg::FetchSession(session_name) => {
                self.status = format!("Fetching emails for {session_name} session...");

                let Some(session) = self.session_store.get(&session_name) else {
                    tracing::error!(
                        "failed to fetch session {session_name}: no session with that name"
                    );
                    return;
                };
                client::fetch_email_subjects(sender, session.clone());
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
            AppCmd::MailsLoaded(titles) => {
                self.mail_titles = titles;
                self.status = format!("{} emails", self.mail_titles.len());
            }
            AppCmd::ConnectionFailed(error) => {
                tracing::error!("Connection failed: {error}");
                self.status = format!("Connection failed: {error}");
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
        for title in &model.mail_titles {
            let label = gtk::Label::new(Some(title));
            label.set_wrap(true);
            label.set_xalign(0.0);
            label.set_margin_top(4);
            label.set_margin_bottom(4);
            widgets.mail_list.append(&label);
        }
    }

    fn shutdown(&mut self, widgets: &mut Self::Widgets, _output: relm4::Sender<Self::Output>) {
        widgets.save_window_size().unwrap();
    }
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
