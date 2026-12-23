//! Container use-case coordination: loading, mutations and file-op drains.

use crate::application::container::{ContainerDto, FileOpEvent};
use crate::presentation::tui::app::{App, PendingFileOpKind, Screen};
use crate::presentation::tui::common::{resources, PopupMessage};
use crate::presentation::tui::container::{
    render_container_details, render_container_explorer, render_container_list,
    render_container_logs, ExplorerView, LogSearchView,
};
use ratatui::{layout::Rect, Frame};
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

impl App {
    pub(crate) fn render_container_list_screen(
        &mut self,
        frame: &mut Frame,
        content_area: Rect,
        spinner_char: &str,
    ) {
        let presenter = &mut self.container_presenter;
        let is_loading = presenter.is_loading();
        let active_filter = presenter.active_filter().map(str::to_string);
        let containers: Vec<ContainerDto> = presenter
            .filtered_containers()
            .into_iter()
            .cloned()
            .collect();
        let selection_state = &mut presenter.selection.state;
        render_container_list(
            frame,
            content_area,
            &containers,
            selection_state,
            active_filter.as_deref(),
            is_loading,
            spinner_char,
        );
    }

    pub(crate) fn render_container_logs_screen(&mut self, frame: &mut Frame, content_area: Rect) {
        let presenter = &mut self.container_presenter;
        if let Some(logs) = presenter.logs.as_ref() {
            let search_value = presenter.log_search_value().to_string();
            let active_search = presenter.active_search_value().map(str::to_string);
            let search = LogSearchView {
                active: presenter.is_log_search_active(),
                value: &search_value,
                active_term: active_search.as_deref(),
                counter: presenter.search_counter(),
                matches: &presenter.log_search_results,
            };
            render_container_logs(
                frame,
                content_area,
                logs,
                &mut presenter.logs_state,
                &search,
            );
        }
    }

    pub(crate) fn render_container_details_screen(
        &mut self,
        frame: &mut Frame,
        content_area: Rect,
    ) {
        if let Some(container) = &self.container_presenter.selected_container {
            render_container_details(frame, content_area, container);
        }
        self.apply_details_selection(frame, content_area);
    }

    pub(crate) fn render_container_explorer_screen(
        &mut self,
        frame: &mut Frame,
        content_area: Rect,
        spinner_char: &str,
    ) {
        let explorer = &mut self.container_explorer;
        let is_loading = explorer.is_loading();
        let active_filter = explorer.active_filter().map(str::to_string);
        let entries: Vec<_> = explorer.filtered_items().into_iter().cloned().collect();
        let container_name = explorer.container_name.clone();
        let path = explorer.current_path();
        render_container_explorer(
            frame,
            content_area,
            ExplorerView {
                entries: &entries,
                state: &mut explorer.selection.state,
                container_name: &container_name,
                path: &path,
                active_filter: active_filter.as_deref(),
                is_loading,
                spinner_char,
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::container::FileOpSubscription;
    use crate::presentation::tui::app::PendingFileOp;
    use crate::presentation::tui::common::test_fixtures::*;
    use crate::presentation::tui::common::AppAction;
    #[tokio::test]
    async fn test_drain_file_ops_disconnected_shows_error_popup() {
        let mut app = explorer_app();
        app.screen = Screen::ContainerList;
        app.container_presenter
            .set_containers(vec![make_container_dto()]);
        app.handle_container_list_action(AppAction::BrowseFiles)
            .await;

        // Drop the sender side without sending: the channel disconnects.
        app.take_pending_file_op();
        let (sender, receiver) = tokio::sync::mpsc::channel(1);
        drop(sender);
        app.pending_file_op = Some(PendingFileOp {
            subscription: FileOpSubscription::new(
                receiver,
                tokio::spawn(std::future::pending::<()>()),
            ),
            kind: PendingFileOpKind::Navigate,
        });
        drain_pending_file_ops(&mut app).await;
        assert!(app.pending_file_op.is_none());
        assert!(!app.container_explorer.is_loading());
        match &app.popup_message {
            Some(PopupMessage::Error(msg)) => {
                assert!(msg.contains("ended unexpectedly"), "got: {msg}")
            }
            other => panic!("expected error popup, got {other:?}"),
        }
    }

    #[tokio::test]
    async fn test_explorer_read_error_shows_popup() {
        let mut app = explorer_app();
        app.screen = Screen::ContainerList;
        app.container_presenter
            .set_containers(vec![make_container_dto()]);
        app.handle_container_list_action(AppAction::BrowseFiles)
            .await;

        app.take_pending_file_op();
        app.pending_file_op = Some(PendingFileOp {
            subscription: FileOpSubscription::completed(FileOpEvent::FileReadCompleted {
                path: "/x".to_string(),
                result: Err(crate::application::error::AppError::repository("gone")),
            }),
            kind: PendingFileOpKind::Read,
        });
        drain_pending_file_ops(&mut app).await;
        assert!(app.pending_file_op.is_none());
        assert!(!app.container_explorer.is_loading());
        match &app.popup_message {
            Some(PopupMessage::Error(msg)) => assert!(msg.contains("gone")),
            other => panic!("expected error popup, got {other:?}"),
        }
    }
}
