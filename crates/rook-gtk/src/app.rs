use std::collections::{HashMap, HashSet};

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
    ApplicationExt, ButtonExt, GtkWindowExt, OrientableExt, SettingsExt, ToggleButtonExt, WidgetExt,
};
use gtk::{gio, glib};
use rook_core::{
    clients,
    filter::Filter,
    mail::Label,
    session::{Session, SessionStore},
    thread::Thread,
};

use crate::{config::APP_ID, modals::connect::DialogMsg};
use crate::{
    config::{APP_NAME, PROFILE, VERSION},
    modals::connect::ConnectDialog,
    services,
    sidebar::{self, Sidebar, SidebarOutput},
};
use crate::{
    modals::{about::AboutDialog, connect::DialogOutput, shortcuts::ShortcutsDialog},
    threads::{thread_row::ThreadRow, thread_row::ThreadRowOutput},
};

pub(super) struct App {
    loading: bool,
    labels: Vec<Label>,
    threads: HashMap<String, Thread>,
    active_filter: Filter,
    threads_factory: FactoryVecDeque<ThreadRow>,
    selected_ids: HashSet<String>,
    session_store: SessionStore,
    connect_dialog: Controller<ConnectDialog>,
    sidebar: Controller<Sidebar>,
}

#[derive(Debug)]
pub(super) enum AppMsg {
    Quit,
    AskConnect,
    ConnectClient(String),
    ReconnectClient,
    FetchThreads,
    ThreadRow(ThreadRowOutput),
    SidebarFilter(Filter),
}

#[derive(Debug)]
pub(super) enum AppCmd {
    Loaded {
        threads: Vec<Thread>,
        labels: Vec<Label>,
    },
    ConnectionFailed(services::ServiceError),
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

                    set_sidebar = Some(model.sidebar.widget()),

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

                        add_top_bar = &adw::Banner {
                            #[watch]
                            set_revealed: model.session_store.active().map(Session::expired).unwrap_or(false),
                            #[watch]
                            set_title: &gettext("Session expired, please reconnect."),
                            set_button_label: Some("Reconnect"),
                            connect_button_clicked => AppMsg::ReconnectClient,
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
                SessionStore::default(SessionStore::file_path(glib::user_data_dir()))
            }
        };

        let active_account = session_store.active().map(|s| s.name().to_owned());
        let accounts = session_store
            .sessions()
            .into_iter()
            .cloned()
            .collect::<Vec<_>>();

        let sidebar = Sidebar::builder()
            .launch((accounts, active_account))
            .forward(sender.input_sender(), |output| match output {
                SidebarOutput::Filter(filter) => AppMsg::SidebarFilter(filter),
            });

        let threads = FactoryVecDeque::builder()
            .launch(gtk::ListBox::default())
            .forward(sender.input_sender(), AppMsg::ThreadRow);

        let model = Self {
            loading: false,
            labels: Vec::new(),
            threads: HashMap::new(),
            active_filter: sidebar::DEFAULT_FILTER.clone(),
            threads_factory: threads,
            selected_ids: HashSet::new(),
            session_store,
            connect_dialog,
            sidebar,
        };

        let threads_box = model.threads_factory.widget();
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
        if model.session_store.active().is_some() {
            let _ = tx.send(AppMsg::FetchThreads);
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
                self.loading = true;

                services::connect_and_fetch_threads(
                    sender,
                    client_name,
                    None,
                    Some(self.active_filter.clone()),
                );
            }
            AppMsg::ReconnectClient => {
                self.loading = true;

                let Some(session) = self.session_store.active() else {
                    tracing::error!("failed to reconnect: no active session");
                    return;
                };

                let client_name = session.client_name().to_string();

                services::connect_and_fetch_threads(
                    sender,
                    client_name,
                    Some(session.clone()),
                    Some(self.active_filter.clone()),
                );
            }
            AppMsg::FetchThreads => {
                let Some(session) = self.session_store.active() else {
                    tracing::error!("failed to fetch threads: no active session");
                    return;
                };

                if session.expired() {
                    return;
                }

                self.loading = true;

                services::fetch_threads(
                    sender,
                    session.clone(),
                    Some(self.active_filter.clone()),
                    self.labels.clone(),
                );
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
            AppMsg::SidebarFilter(filter) => {
                // TODO: check already loaded for this filter?
                self.loading = true;
                self.active_filter = filter;
                sender.input(AppMsg::FetchThreads)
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
            AppCmd::Loaded { threads, labels } => {
                for thread in threads {
                    self.threads.insert(thread.id.clone(), thread);
                }
                if !labels.is_empty() {
                    self.labels = labels;
                }
                self.loading = false;
                self.set_threads_rows();
            }
            AppCmd::ConnectionFailed(error) => match error {
                services::ServiceError::ReauthRequired => {
                    self.session_store.active_mut().unwrap().expire();
                    self.save_session(self.session_store.active().unwrap().clone(), false);
                    self.loading = false;
                }
                services::ServiceError::MissingEnv(env) => {
                    tracing::error!("Missing env var {env}");
                    self.loading = false;
                }
                services::ServiceError::Other(other) => {
                    tracing::error!("Connection failed: {other}");
                    self.loading = false;
                }
            },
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

    fn set_threads_rows(&mut self) {
        let mut guard = self.threads_factory.guard();
        guard.clear();
        for thread in self.threads.values() {
            if !self.active_filter.filter_thread(thread) {
                continue;
            }
            let selected = self.selected_ids.contains(&thread.id);
            let insert_pos = (0..guard.len())
                .find(|&i| thread.last_message().received_at > guard[i].date)
                .unwrap_or(guard.len());
            guard.insert(insert_pos, ThreadRow::from_thread(thread, selected));
        }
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
