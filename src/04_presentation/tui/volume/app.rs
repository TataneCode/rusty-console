//! Volume use-case coordination: loading.

use crate::presentation::tui::app::App;
use crate::presentation::tui::common::PopupMessage;

impl App {
    pub(crate) async fn load_volumes(&mut self) {
        self.volume_presenter.set_loading(true);
        match self.volume_actions.load_volumes().await {
            Ok(volumes) => self.volume_presenter.set_volumes(volumes),
            Err(e) => self.popup_message = Some(PopupMessage::Error(e.to_string())),
        }
        self.volume_presenter.set_loading(false);
    }
}
