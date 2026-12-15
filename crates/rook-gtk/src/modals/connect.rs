use relm4::Component;
use relm4::ComponentParts;
use relm4::ComponentSender;
use relm4::adw;
use relm4::adw::prelude::*;
use relm4::gtk;
pub struct ConnectDialog {}

#[derive(Debug)]
pub enum DialogMsg {
    Open(gtk::Widget),
}

#[derive(Debug)]
pub enum DialogOutput {
    Connect(String),
}

#[relm4::component(pub)]
impl Component for ConnectDialog {
    type Init = ();
    type Input = DialogMsg;
    type Output = DialogOutput;
    type CommandOutput = ();

    view! {
        #[name = "dialog"]
        adw::AlertDialog {
            set_heading: Some("Connect Gmail"),
            set_body: "Sign in with your Google account to list your emails.",
            add_response: ("connect", "Connect Gmail"),
            set_default_response: Some("gmail"),
            set_close_response: "cancel",
        }
    }

    fn init(
        _init: Self::Init,
        root: Self::Root,
        sender: ComponentSender<Self>,
    ) -> ComponentParts<Self> {
        let model = Self {};
        let widgets = view_output!();

        widgets.dialog.connect_response(
            Some("gmail"),
            relm4::gtk::glib::clone!(
                #[strong]
                sender,
                move |dialog, _| {
                    dialog.close();
                    if sender
                        .output(DialogOutput::Connect("gmail".to_string()))
                        .is_err()
                    {
                        tracing::warn!("failed to send connect output");
                    }
                }
            ),
        );

        ComponentParts { model, widgets }
    }

    fn update(&mut self, msg: Self::Input, _sender: ComponentSender<Self>, root: &Self::Root) {
        match msg {
            DialogMsg::Open(parent) => {
                root.present(Some(&parent));
            }
        }
    }
}
