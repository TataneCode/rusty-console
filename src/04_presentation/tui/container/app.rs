//! Container use-case coordination: loading, mutations and file-op drains.

use crate::application::container::{ContainerDto, FileOpEvent};
use crate::presentation::tui::app::{App, PendingFileOpKind, Screen};
use crate::presentation::tui::common::{resources, PopupMessage};
use tokio::sync::mpsc::error::TryRecvError;

impl App {
    pub(crate) async fn load_containers(&mut self) {
        self.container_presenter.set_loading(true);
        match self.container_actions.load_containers().await {
            Ok(containers) => {
                self.container_presenter.set_containers(containers);
                self.refresh_container_stats_subscription().await;
            }
            Err(e) => self.popup_message = Some(PopupMessage::Error(e.to_string())),
        }
        self.container_presenter.set_loading(false);
    }
    pub(crate) async fn load_container_details(&mut self, id: &str) {
        self.container_presenter.set_loading(true);
        match self.container_actions.load_container_details(id).await {
            Ok(Some(container)) => self.container_presenter.set_details(container),
            Ok(None) => {
                self.popup_message = Some(PopupMessage::Error(
                    resources::CONTAINER_NOT_FOUND_MESSAGE.to_string(),
                ))
            }
            Err(e) => self.popup_message = Some(PopupMessage::Error(e.to_string())),
        }
        self.container_presenter.set_loading(false);
    }
    pub(crate) async fn load_container_logs(&mut self, container: &ContainerDto) {
        self.container_presenter.set_loading(true);
        match self.container_actions.load_logs(container, Some(500)).await {
            Ok(logs) => self.container_presenter.set_logs(logs),
            Err(e) => self.popup_message = Some(PopupMessage::Error(e.to_string())),
        }
        self.container_presenter.set_loading(false);
    }
    pub(crate) async fn load_container_logs_by(&mut self, id: &str, name: &str) {
        self.container_presenter.set_loading(true);
        match self
            .container_actions
            .load_logs_by(id, name, Some(500))
            .await
        {
            Ok(logs) => self.container_presenter.set_logs(logs),
            Err(e) => self.popup_message = Some(PopupMessage::Error(e.to_string())),
        }
        self.container_presenter.set_loading(false);
    }
    pub(crate) async fn toggle_container(&mut self, container: &ContainerDto) {
        self.container_presenter.set_loading(true);
        let result = if container.can_stop {
            self.container_actions.stop_container(&container.id).await
        } else if container.can_start {
            self.container_actions.start_container(&container.id).await
        } else {
            self.container_presenter.set_loading(false);
            return;
        };

        match result {
            Ok(_) => self.load_containers().await,
            Err(e) => {
                self.popup_message = Some(PopupMessage::Error(e.to_string()));
                self.container_presenter.set_loading(false);
            }
        }
    }
    pub(crate) async fn pause_unpause_container(&mut self, container: &ContainerDto) {
        self.container_presenter.set_loading(true);
        let result = if container.can_pause {
            self.container_actions.pause_container(&container.id).await
        } else if container.can_unpause {
            self.container_actions
                .unpause_container(&container.id)
                .await
        } else {
            self.container_presenter.set_loading(false);
            return;
        };

        match result {
            Ok(_) => self.load_containers().await,
            Err(e) => {
                self.popup_message = Some(PopupMessage::Error(e.to_string()));
                self.container_presenter.set_loading(false);
            }
        }
    }
    pub(crate) async fn restart_container(&mut self, container: &ContainerDto) {
        if !container.can_restart {
            return;
        }

        self.container_presenter.set_loading(true);
        match self
            .container_actions
            .restart_container(&container.id)
            .await
        {
            Ok(_) => self.load_containers().await,
            Err(e) => {
                self.popup_message = Some(PopupMessage::Error(e.to_string()));
                self.container_presenter.set_loading(false);
            }
        }
    }
    pub(crate) fn set_container_list_loading(&mut self, loading: bool) {
        match self.screen {
            Screen::StackContainers => self.stack_presenter.containers.set_loading(loading),
            _ => self.container_presenter.set_loading(loading),
        }
    }
    /// Polls the pending background file operation (explorer listing, file
    /// read) and applies its result once it completes.
    pub(crate) async fn drain_file_ops(&mut self) {
        let Some(pending) = self.pending_file_op.as_mut() else {
            return;
        };
        let is_navigation = matches!(pending.kind, PendingFileOpKind::Navigate);
        let event = match pending.subscription.try_recv() {
            Ok(event) => event,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => {
                self.take_pending_file_op();
                self.container_explorer.set_loading(false);
                self.popup_message = Some(PopupMessage::Error(
                    crate::application::error::AppError::operation_failed(
                        "File operation ended unexpectedly".to_string(),
                    )
                    .to_string(),
                ));
                return;
            }
        };
        self.take_pending_file_op();
        self.container_explorer.set_loading(false);
        match event {
            FileOpEvent::ListingCompleted { result } => match result {
                Ok(listing) => {
                    if is_navigation {
                        self.container_explorer.set_listing(listing);
                    } else {
                        self.container_explorer.refresh_listing(listing);
                    }
                }
                Err(e) => {
                    self.popup_message = Some(PopupMessage::Error(e.to_string()));
                    if is_navigation {
                        self.container_explorer.go_to_parent();
                    }
                }
            },
            FileOpEvent::FileReadCompleted { path, result } => match result {
                Ok(content) => self.container_explorer.show_file(&path, content),
                Err(e) => self.popup_message = Some(PopupMessage::Error(e.to_string())),
            },
            FileOpEvent::CopyCompleted { .. } => {}
        }
    }
    /// Polls the pending background host copy (if any) and shows the result
    /// popup once it finishes. A copy is never cancelled by leaving the
    /// explorer, so it runs to completion even when the user navigates away.
    pub(crate) async fn drain_file_copy(&mut self) {
        let Some(subscription) = self.pending_file_copy.as_mut() else {
            return;
        };
        let event = match subscription.try_recv() {
            Ok(event) => event,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => {
                self.pending_file_copy = None;
                self.popup_message = Some(PopupMessage::Error(resources::file_copy_error_message(
                    "file operation ended unexpectedly",
                )));
                return;
            }
        };
        let FileOpEvent::CopyCompleted { result } = event else {
            return;
        };
        self.pending_file_copy = None;
        if self.pending_file_op.is_none() {
            self.container_explorer.set_loading(false);
        }
        match result {
            Ok(dest) => {
                self.popup_message = Some(PopupMessage::Info(
                    resources::file_copy_success_message(&dest.to_string_lossy()),
                ));
            }
            Err(e) => {
                self.popup_message = Some(PopupMessage::Error(resources::file_copy_error_message(
                    &e.to_string(),
                )));
            }
        }
    }
    pub(crate) fn take_pending_file_op(&mut self) {
        if let Some(mut pending) = self.pending_file_op.take() {
            pending.subscription.abort();
        }
    }
}
