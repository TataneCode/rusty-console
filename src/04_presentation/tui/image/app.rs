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
