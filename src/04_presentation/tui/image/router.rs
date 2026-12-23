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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::container::traits::MockContainerRepository;
    use crate::application::image::traits::MockImageRepository;
    use crate::application::network::traits::MockNetworkRepository;
    use crate::application::stack::traits::MockStackRepository;
    use crate::application::volume::traits::MockVolumeRepository;
    use crate::domain::image::{Image, ImageId, ImageSize};
    use crate::presentation::tui::common::test_fixtures::*;
    use chrono::Utc;
    #[tokio::test]
    async fn test_add_key_opens_image_dialog_on_image_list() {
        let mut app = build_app(
            MockContainerRepository::new(),
            MockVolumeRepository::new(),
            MockImageRepository::new(),
            MockStackRepository::new(),
            MockNetworkRepository::new(),
        );
        app.screen = Screen::ImageList;
        app.handle_image_list_action(AppAction::Add).await;
        assert!(app.add_dialog.is_some());
        assert_eq!(app.add_dialog.as_ref().unwrap().state.values().len(), 1);
    }

    #[tokio::test]
    async fn test_image_details_pull_dangling_image_shows_error_without_network_call() {
        let mut image_repo = MockImageRepository::new();
        image_repo.expect_get_all().returning(|| {
            Ok(vec![Image::new(
                ImageId::new("sha256:abc").unwrap(),
                "<none>",
                "latest",
                ImageSize::new(1_000_000),
                Utc::now(),
            )])
        });
        let mut app = build_app(
            MockContainerRepository::new(),
            MockVolumeRepository::new(),
            image_repo,
            MockStackRepository::new(),
            MockNetworkRepository::new(),
        );
        app.screen = Screen::ImageList;
        app.load_images().await;
        app.handle_image_list_action(AppAction::ViewDetails).await;
        app.handle_image_details_action(AppAction::PullImages).await;
        assert!(matches!(app.popup_message, Some(PopupMessage::Error(_))));
        let message = app.popup_message.as_ref().unwrap().as_str();
        assert!(message.contains("dangling"), "{message}");
        assert!(!app.image_presenter.is_loading());
        assert!(app.pending_image_pull.is_none());
    }
}
