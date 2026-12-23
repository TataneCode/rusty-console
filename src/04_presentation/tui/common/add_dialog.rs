//! Add dialog routing: image/container creation dialog handlers and the
//! image pull + create workflow they trigger.

use crate::application::container::{parse_port_mappings, CreateContainerRequest};
use crate::presentation::tui::app::{AddDialog, AddDialogKind, App, PendingImagePull, Screen};
use crate::presentation::tui::common::{resources, AppAction, InputDialogState, PopupMessage};
use crossterm::event::KeyCode;

impl App {
    pub fn is_add_dialog_submitting(&self) -> bool {
        self.pending_create_after_pull.is_some() || self.pending_image_pull.is_some()
    }
    pub fn handle_add_dialog_key(&mut self, code: KeyCode) -> bool {
        if self.add_dialog.is_none() {
            return false;
        }
        if self.is_add_dialog_submitting() {
            return true;
        }
        let dialog = self.add_dialog.as_mut().unwrap();
        match code {
            KeyCode::Tab => dialog.state.focus_next(),
            KeyCode::BackTab => dialog.state.focus_previous(),
            KeyCode::Backspace => dialog.state.focused_mut().pop_char(),
            KeyCode::Char(c) => dialog.state.focused_mut().push_char(c),
            _ => return false,
        }
        true
    }
    pub(crate) async fn handle_add_dialog_action(&mut self, action: AppAction) {
        if self.is_add_dialog_submitting() {
            return;
        }
        match action {
            AppAction::Back => self.add_dialog = None,
            AppAction::NavigateUp => {
                if let Some(dialog) = self.add_dialog.as_mut() {
                    dialog.state.focus_previous();
                }
            }
            AppAction::NavigateDown => {
                if let Some(dialog) = self.add_dialog.as_mut() {
                    dialog.state.focus_next();
                }
            }
            AppAction::Select => self.confirm_add_dialog().await,
            _ => {}
        }
    }
    async fn confirm_add_dialog(&mut self) {
        let Some(dialog) = self.add_dialog.as_ref() else {
            return;
        };
        match dialog.kind {
            AddDialogKind::Image => {
                let image_ref = normalize_image_ref(dialog.state.values()[0]);
                if image_ref.is_empty() {
                    self.popup_message = Some(PopupMessage::Error(
                        resources::add_image_missing_message().to_string(),
                    ));
                    return;
                }
                self.start_image_pull(vec![image_ref]).await;
            }
            AddDialogKind::Container => {
                let values = dialog.state.values();
                let name = values[0].trim().to_string();
                let image = normalize_image_ref(values[1]);
                if name.is_empty() || image.is_empty() {
                    self.popup_message = Some(PopupMessage::Error(
                        resources::add_container_missing_fields_message().to_string(),
                    ));
                    return;
                }
                let port_mappings = match parse_port_mappings(values[2]) {
                    Ok(mappings) => mappings,
                    Err(e) => {
                        self.popup_message = Some(PopupMessage::Error(e.to_string()));
                        return;
                    }
                };
                self.start_container_pull_then_create(CreateContainerRequest::new(
                    &name,
                    &image,
                    &port_mappings,
                ))
                .await;
            }
        }
    }
    pub(crate) fn open_add_dialog(&mut self) {
        if self.is_add_dialog_submitting() {
            return;
        }
        let kind = match self.screen {
            Screen::ImageList | Screen::ImageDetails => AddDialogKind::Image,
            Screen::ContainerList | Screen::StackContainers => AddDialogKind::Container,
            _ => return,
        };
        let field_count = match kind {
            AddDialogKind::Image => 1,
            AddDialogKind::Container => 3,
        };
        self.add_dialog = Some(AddDialog {
            kind,
            state: InputDialogState::new(field_count),
        });
    }
    pub(crate) async fn start_image_pull(&mut self, image_refs: Vec<String>) {
        if self.pending_image_pull.is_some() {
            return;
        }
        self.image_presenter.set_loading(true);
        match self.image_actions.pull_images(&image_refs).await {
            Ok(subscription) => {
                self.image_presenter.clear_pull_progress();
                self.pending_image_pull = Some(PendingImagePull { subscription });
            }
            Err(e) => {
                self.image_presenter.set_loading(false);
                self.popup_message = Some(PopupMessage::Error(e.to_string()));
            }
        }
    }
    async fn start_container_pull_then_create(&mut self, request: CreateContainerRequest) {
        self.pending_create_after_pull = Some(request);
        self.set_container_list_loading(true);
        self.start_image_pull_for_create().await;
    }
    async fn start_image_pull_for_create(&mut self) {
        if self.pending_image_pull.is_some() {
            return;
        }
        let Some(request) = self.pending_create_after_pull.clone() else {
            return;
        };
        let image_ref = normalize_image_ref(&request.image);
        self.image_presenter.set_loading(true);
        match self.image_actions.pull_images(&[image_ref]).await {
            Ok(subscription) => {
                self.image_presenter.clear_pull_progress();
                self.pending_image_pull = Some(PendingImagePull { subscription });
            }
            Err(e) => {
                self.pending_create_after_pull = None;
                self.set_container_list_loading(false);
                self.image_presenter.set_loading(false);
                self.popup_message = Some(PopupMessage::Error(e.to_string()));
            }
        }
    }
}

pub(crate) fn normalize_image_ref(input: &str) -> String {
    let trimmed = input.trim();
    if trimmed.is_empty() || trimmed.contains(':') {
        trimmed.to_string()
    } else {
        format!("{trimmed}:latest")
    }
}
