//! Volume screen routing: volume list handler.

use crate::presentation::tui::app::{App, Screen};
use crate::presentation::tui::common::{resources, AppAction, PopupMessage};
use crate::presentation::tui::confirm::ConfirmAction;

impl App {
    pub(crate) async fn handle_volume_list_action(&mut self, action: AppAction) {
        match action {
            AppAction::Back => self.screen = Screen::MainMenu,
            AppAction::NavigateUp => self.volume_presenter.navigate_up(),
            AppAction::NavigateDown => self.volume_presenter.navigate_down(),
            AppAction::Select | AppAction::ViewDetails => {
                if let Some(volume) = self.volume_presenter.selected_volume().cloned() {
                    self.volume_presenter.set_details(volume);
                    self.screen = Screen::VolumeDetails;
                }
            }
            AppAction::Delete => {
                if let Some(volume) = self.volume_presenter.selected_volume() {
                    if volume.can_delete {
                        self.confirm_dialog = Some((ConfirmAction::VolumeDelete, true));
                    } else {
                        self.popup_message = Some(PopupMessage::Error(
                            resources::VOLUME_IN_USE_DELETE_MESSAGE.to_string(),
                        ));
                    }
                }
            }
            AppAction::Refresh => self.load_volumes().await,
            AppAction::Prune => {
                self.confirm_dialog = Some((ConfirmAction::VolumesPrune, true));
            }
            AppAction::ActivateFilter => {
                self.volume_presenter.activate_filter();
            }
            AppAction::ToggleSort => self.volume_presenter.toggle_sort(),
            _ => {}
        }
    }
}
