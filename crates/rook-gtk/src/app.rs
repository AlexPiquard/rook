use std::collections::HashSet;

use anyhow::Result;
use gettextrs::gettext;
use relm4::{
    AsyncComponentSender, Component, ComponentController, Controller,
    actions::{AccelsPlus, RelmAction, RelmActionGroup},
    adw,
    component::{AsyncComponent, AsyncComponentParts},
    factory::FactoryVecDeque,
    gtk::{self, glib::object::Cast},
    main_application,
};

use gtk::prelude::{
    ApplicationExt, BoxExt, ButtonExt, GtkWindowExt, ListBoxRowExt, OrientableExt, SettingsExt,
    ToggleButtonExt, WidgetExt,
};
use gtk::{gio, glib};
use rook_core::{
    clients,
    session::{Session, SessionStore},
    thread::Thread,
};

use crate::{
    client,
    config::{APP_NAME, VERSION},
    modals::connect::ConnectDialog,
};
use crate::{
    config::{APP_ID, PROFILE},
    modals::connect::DialogMsg,
};
use crate::{
    modals::{about::AboutDialog, connect::DialogOutput, shortcuts::ShortcutsDialog},
    threads::{thread_row::ThreadRow, thread_row::ThreadRowOutput},
};

pub(super) struct App {
    status: String,
    loading: bool,
    threads: Vec<Thread>,
    threads_factory: FactoryVecDeque<ThreadRow>,
    selected_ids: HashSet<String>,
    connect_dialog: Controller<ConnectDialog>,
    session_store: SessionStore,
}

#[derive(Debug)]
pub(super) enum AppMsg {
    Quit,
    AskConnect,
    ConnectClient(String),
    FetchSession(String),
    ThreadRow(ThreadRowOutput),
}

#[derive(Debug)]
pub(super) enum AppCmd {
    ThreadsLoaded(Vec<Thread>),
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

                                #[local_ref]
                                threads_box -> gtk::ListBox {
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

        clients::init_http_client(*APP_NAME, *VERSION);

        let session_store = match SessionStore::load(glib::user_data_dir()).await {
            Ok(s) => s,
            Err(e) => {
                tracing::error!("failed to load sessions: {e:#}");
                SessionStore::default(glib::user_data_dir())
            }
        };

        let threads = FactoryVecDeque::builder()
            .launch(gtk::ListBox::default())
            .forward(sender.input_sender(), AppMsg::ThreadRow);

        let model = Self {
            status: "Connect to see your emails".into(),
            loading: false,
            threads: Vec::new(),
            threads_factory: threads,
            selected_ids: HashSet::new(),
            connect_dialog,
            session_store,
        };

        let threads_box = model.threads_factory.widget();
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
                client::connect_and_fetch_threads(sender, client_name);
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
                client::fetch_threads(sender, session.clone());
            }
            AppMsg::ThreadRow(ThreadRowOutput::SelectionChanged { id, selected }) => {
                if selected {
                    self.selected_ids.insert(id);
                } else {
                    self.selected_ids.remove(&id);
                }
            }
            AppMsg::ThreadRow(ThreadRowOutput::MarkRead(id)) => {}
            AppMsg::ThreadRow(ThreadRowOutput::Archive(id)) => {}
            AppMsg::ThreadRow(ThreadRowOutput::Delete(id)) => {}
        }
    }

    async fn update_cmd(
        &mut self,
        message: Self::CommandOutput,
        _: AsyncComponentSender<Self>,
        _: &Self::Root,
    ) {
        match message {
            AppCmd::ThreadsLoaded(emails) => {
                self.threads = emails;
                self.status = format!("{} threads", self.threads.len());
                self.loading = false;

                let mut guard = self.threads_factory.guard();
                for thread in &self.threads {
                    let selected = self.selected_ids.contains(&thread.id);
                    guard.push_back(ThreadRow::from_thread(thread, selected));
                }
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
