//! Image screen routing: image list and details handlers.

use crate::presentation::tui::app::{App, Screen};
use crate::presentation::tui::common::{resources, AppAction, PopupMessage};
use crate::presentation::tui::confirm::ConfirmAction;

impl App {
    pub(crate) async fn handle_image_details_action(&mut self, action: AppAction) {
        match action {
            AppAction::Back => {
                self.image_presenter.clear_details();
                self.image_presenter.clear_pull_progress();
                self.screen = Screen::ImageList;
            }
            AppAction::Refresh => {
                self.load_images().await;
                self.restore_selected_image_details();
            }
            AppAction::PullImages => self.pull_selected_image().await,
            AppAction::Copy => self.copy_details_selection(),
            _ => {}
        }
    }
    pub(crate) fn restore_selected_image_details(&mut self) {
        let full_name = self
            .image_presenter
            .selected_image
            .as_ref()
            .map(|image| image.full_name.clone());
        match full_name {
            Some(full_name) => {
                let updated = self
                    .image_presenter
                    .items
                    .iter()
                    .find(|image| image.full_name == full_name)
                    .cloned();
                if let Some(updated) = updated {
                    self.image_presenter.set_details(updated);
                } else {
                    self.image_presenter.clear_details();
                    self.screen = Screen::ImageList;
                }
            }
            None => {
                self.image_presenter.clear_details();
                self.screen = Screen::ImageList;
            }
        }
    }
    pub(crate) async fn handle_image_list_action(&mut self, action: AppAction) {
        match action {
            AppAction::Back => self.screen = Screen::MainMenu,
            AppAction::NavigateUp => self.image_presenter.navigate_up(),
            AppAction::NavigateDown => self.image_presenter.navigate_down(),
            AppAction::Select | AppAction::ViewDetails => {
                if let Some(image) = self.image_presenter.selected_image().cloned() {
                    self.image_presenter.set_details(image);
                    self.screen = Screen::ImageDetails;
                }
            }
            AppAction::Delete => {
                if let Some(image) = self.image_presenter.selected_image() {
                    let force = image.in_use;
                    self.confirm_dialog = Some((ConfirmAction::ImageDelete(force), true));
                }
            }
            AppAction::Refresh => self.load_images().await,
            AppAction::Prune => {
                self.confirm_dialog = Some((ConfirmAction::ImagesPrune, true));
            }
            AppAction::ActivateFilter => {
                self.image_presenter.activate_filter();
            }
            AppAction::Add => self.open_add_dialog(),
            AppAction::ToggleSort => self.image_presenter.toggle_sort(),
            _ => {}
        }
    }
    async fn pull_selected_image(&mut self) {
        if self.pending_image_pull.is_some() {
            return;
        }
        let Some(image) = self.image_presenter.selected_image().cloned() else {
            return;
        };
        if image.is_dangling || image.repository == "<none>" {
            self.popup_message = Some(PopupMessage::Error(
                resources::image_pull_dangling_message().to_string(),
            ));
            return;
        }
        let image_refs = vec![image.full_name.clone()];
        self.start_image_pull(image_refs).await;
    }
}
