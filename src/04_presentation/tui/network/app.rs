//! Network use-case coordination: loading.

use crate::presentation::tui::app::App;
use crate::presentation::tui::common::PopupMessage;

impl App {
    pub(crate) async fn load_networks(&mut self) {
        self.network_presenter.set_loading(true);
        match self.network_actions.load_networks().await {
            Ok(networks) => self.network_presenter.set_networks(networks),
            Err(e) => self.popup_message = Some(PopupMessage::Error(e.to_string())),
        }
        self.network_presenter.set_loading(false);
    }
}
