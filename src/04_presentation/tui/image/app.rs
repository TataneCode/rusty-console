//! Image use-case coordination: loading and the pull workflow drains.

use crate::application::image::{ImageDto, ImagePullEvent, ImagePullOutcome};
use crate::presentation::tui::app::{App, Screen};
use crate::presentation::tui::common::{resources, PopupMessage};
use crate::presentation::tui::image::{render_image_details, render_image_list, ImageHelpBarState};
use ratatui::{layout::Rect, Frame};
use tokio::sync::mpsc::error::TryRecvError;

impl App {
    pub(crate) async fn load_images(&mut self) {
        self.image_presenter.set_loading(true);
        match self.image_actions.load_images().await {
            Ok(images) => self.image_presenter.set_images(images),
            Err(e) => self.popup_message = Some(PopupMessage::Error(e.to_string())),
        }
        self.image_presenter.set_loading(false);
    }
    pub(crate) async fn drain_image_pull(&mut self) {
        let Some(pending) = self.pending_image_pull.as_mut() else {
            return;
        };
        let mut outcome: Option<Result<ImagePullOutcome, crate::application::error::AppError>> =
            None;
        loop {
            match pending.subscription.try_recv() {
                Ok(ImagePullEvent::Progress(progress)) => {
                    self.image_presenter.set_pull_progress(progress);
                }
                Ok(ImagePullEvent::Completed(result)) => {
                    outcome = Some(result);
                    break;
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    outcome = Some(Err(crate::application::error::AppError::operation_failed(
                        "Image pull stream ended unexpectedly".to_string(),
                    )));
                    break;
                }
            }
        }
        let Some(result) = outcome else {
            return;
        };
        self.take_pending_image_pull();
        if self.pending_create_after_pull.is_some() {
            self.finish_pending_container_create(result.is_ok()).await;
            if let Err(e) = result {
                self.popup_message = Some(PopupMessage::Error(e.to_string()));
            }
            return;
        }
        match result {
            Ok(outcome) => {
                self.add_dialog = None;
                self.load_images().await;
                if self.screen == Screen::ImageDetails {
                    self.restore_selected_image_details();
                }
                self.popup_message = Some(PopupMessage::Info(
                    resources::image_pull_result_message(&outcome.pulled, &outcome.up_to_date),
                ));
            }
            Err(e) => {
                self.popup_message = Some(PopupMessage::Error(e.to_string()));
            }
        }
    }
    async fn finish_pending_container_create(&mut self, pull_ok: bool) {
        self.set_container_list_loading(false);
        let Some(request) = self.pending_create_after_pull.take() else {
            return;
        };
        if !pull_ok {
            return;
        }
        match self.container_actions.create_container(&request).await {
            Ok(id) => {
                if let Err(e) = self.container_actions.start_container(&id).await {
                    self.popup_message = Some(PopupMessage::Error(e.to_string()));
                }
                self.add_dialog = None;
                match self.screen {
                    Screen::StackContainers => self.refresh_stack_containers().await,
                    _ => self.load_containers().await,
                }
                if self.popup_message.is_none() {
                    self.popup_message = Some(PopupMessage::Info(
                        resources::container_created_message(&request.name),
                    ));
                }
            }
            Err(e) => {
                self.popup_message = Some(PopupMessage::Error(e.to_string()));
            }
        }
    }
    fn take_pending_image_pull(&mut self) {
        self.pending_image_pull.take();
        self.image_presenter.clear_pull_progress();
        self.image_presenter.set_loading(false);
    }
}

impl App {
    pub(crate) fn render_image_list_screen(
        &mut self,
        frame: &mut Frame,
        content_area: Rect,
        spinner_char: &str,
    ) {
        let presenter = &mut self.image_presenter;
        let is_loading = presenter.is_loading();
        let active_filter = presenter.active_filter().map(str::to_string);
        let images: Vec<ImageDto> = presenter.filtered_images().into_iter().cloned().collect();
        let pull_progress = presenter.pull_progress.clone();
        let selection_state = &mut presenter.selection.state;
        render_image_list(
            frame,
            content_area,
            &images,
            selection_state,
            active_filter.as_deref(),
            ImageHelpBarState {
                is_loading,
                spinner_char,
                pull_progress: pull_progress.as_ref(),
            },
        );
    }

    pub(crate) fn render_image_details_screen(
        &mut self,
        frame: &mut Frame,
        content_area: Rect,
        spinner_char: &str,
    ) {
        if let Some(image) = &self.image_presenter.selected_image {
            render_image_details(
                frame,
                content_area,
                image,
                ImageHelpBarState {
                    is_loading: self.image_presenter.is_loading(),
                    spinner_char,
                    pull_progress: self.image_presenter.pull_progress.as_ref(),
                },
            );
        }
        self.apply_details_selection(frame, content_area);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::container::traits::MockContainerRepository;
    use crate::application::image::traits::MockImageRepository;
    use crate::application::image::ImagePullSubscription;
    use crate::application::network::traits::MockNetworkRepository;
    use crate::application::stack::traits::MockStackRepository;
    use crate::application::volume::traits::MockVolumeRepository;
    use crate::presentation::tui::common::test_fixtures::*;
    use crate::presentation::tui::common::AppAction;
    #[tokio::test]
    async fn test_image_details_pull_images_up_to_date_reports_no_download() {
        let mut image_repo = MockImageRepository::new();
        image_repo
            .expect_get_all()
            .returning(|| Ok(vec![make_image()]));
        image_repo
            .expect_local_digest()
            .returning(|_| Ok(Some("sha256:aaa".to_string())));
        image_repo
            .expect_registry_digest()
            .returning(|_| Ok(Some("sha256:aaa".to_string())));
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
        app.drain_image_pull().await;
        let message = app.popup_message.as_ref().unwrap().as_str();
        assert!(message.contains("1 already up to date"), "{message}");
    }

    #[tokio::test]
    async fn test_image_details_pull_images_shows_progress_and_result() {
        let mut image_repo = MockImageRepository::new();
        image_repo
            .expect_get_all()
            .returning(|| Ok(vec![make_image()]));
        image_repo.expect_local_digest().returning(|_| Ok(None));
        image_repo.expect_registry_digest().returning(|_| Ok(None));
        image_repo
            .expect_pull_images()
            .withf(|image_refs| *image_refs == ["nginx:latest".to_string()])
            .returning(|_| {
                Ok(ImagePullSubscription::completed(Ok(ImagePullOutcome {
                    pulled: vec!["nginx:latest".to_string()],
                    up_to_date: vec![],
                })))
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
        assert_eq!(app.screen, Screen::ImageDetails);
        app.handle_image_details_action(AppAction::PullImages).await;
        assert!(app.image_presenter.is_loading());
        app.drain_image_pull().await;
        assert!(matches!(app.popup_message, Some(PopupMessage::Info(_))));
        let message = app.popup_message.as_ref().unwrap().as_str();
        assert!(message.contains("pulled 1 image(s)"), "{message}");
        assert!(!app.image_presenter.is_loading());
        assert!(app.image_presenter.pull_progress.is_none());
        assert_eq!(app.screen, Screen::ImageDetails);
        let details = app.image_presenter.selected_image.as_ref().unwrap();
        assert_eq!(details.full_name, "nginx:latest");
    }
}
