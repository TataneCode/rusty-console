//! Container screen routing: container list, logs and file explorer handlers.

use crate::application::container::FILE_VIEW_MAX_BYTES;
use crate::presentation::tui::app::{
    App, PendingFileOp, PendingFileOpKind, Screen,
};
use crate::presentation::tui::common::{copy_text, resources, AppAction, PopupMessage};
use crate::presentation::tui::confirm::ConfirmAction;

impl App {
    pub(crate) async fn handle_container_list_action(&mut self, action: AppAction) {
        match action {
            AppAction::Back => {
                self.stop_container_stats_subscription();
                self.container_presenter.clear_runtime_stats();
                self.screen = Screen::MainMenu;
            }
            AppAction::NavigateUp => self.container_presenter.navigate_up(),
            AppAction::NavigateDown => self.container_presenter.navigate_down(),
            AppAction::ViewLogs => {
                if let Some(container) = self.container_presenter.selected_container().cloned() {
                    self.container_presenter.deactivate_log_search();
                    self.load_container_logs(&container).await;
                    if self.container_presenter.logs.is_some() {
                        self.logs_return_screen = Some(Screen::ContainerList);
                        self.screen = Screen::ContainerLogs;
                    }
                }
            }
            AppAction::Select | AppAction::ViewDetails => {
                if let Some(container) = self.container_presenter.selected_container().cloned() {
                    self.load_container_details(&container.id).await;
                    if self.container_presenter.selected_container.is_some() {
                        self.details_return_screen = Some(Screen::ContainerList);
                        self.screen = Screen::ContainerDetails;
                    }
                }
            }
            AppAction::StartStop => {
                if let Some(container) = self.container_presenter.selected_container().cloned() {
                    self.toggle_container(&container).await;
                }
            }
            AppAction::Delete => {
                if let Some(container) = self.container_presenter.selected_container() {
                    let force = container.can_stop;
                    self.confirm_dialog = Some((ConfirmAction::ContainerDelete(force), true));
                }
            }
            AppAction::PauseUnpause => {
                if let Some(container) = self.container_presenter.selected_container().cloned() {
                    self.pause_unpause_container(&container).await;
                }
            }
            AppAction::Restart => {
                if let Some(container) = self.container_presenter.selected_container().cloned() {
                    self.restart_container(&container).await;
                }
            }
            AppAction::Refresh => self.load_containers().await,
            AppAction::Prune => {
                self.confirm_dialog = Some((ConfirmAction::ContainersPrune, true));
            }
            AppAction::ActivateFilter => {
                self.container_presenter.activate_filter();
            }
            AppAction::Exec => self.open_exec_shell_dialog(),
            AppAction::Add => self.open_add_dialog(),
            AppAction::ToggleSort => self.container_presenter.toggle_sort(),
            AppAction::BrowseFiles => {
                if let Some(container) = self.container_presenter.selected_container().cloned() {
                    self.open_container_explorer(&container.id, &container.name);
                }
            }
            _ => {}
        }
    }

    pub(crate) async fn handle_container_logs_action(&mut self, action: AppAction) {
        match action {
            AppAction::Back => {
                self.container_presenter.deactivate_log_search();
                self.container_presenter.clear_logs();
                self.screen = self
                    .logs_return_screen
                    .take()
                    .unwrap_or(Screen::ContainerList);
            }
            AppAction::ActivateLogSearch => self.container_presenter.activate_log_search(),
            AppAction::ExportLogs => {
                if let Some(logs) = &self.container_presenter.logs {
                    let container_id = logs.container_id.clone();
                    let container_name = logs.container_name.clone();
                    match self
                        .container_actions
                        .export_logs_by(&container_id, &container_name)
                        .await
                    {
                        Ok(path) => {
                            self.popup_message =
                                Some(PopupMessage::Info(resources::logs_export_success_message(
                                    &path.file_name().unwrap_or_default().to_string_lossy(),
                                )));
                        }
                        Err(e) => {
                            self.popup_message = Some(PopupMessage::Error(
                                resources::logs_export_error_message(&e.to_string()),
                            ));
                        }
                    }
                }
            }
            AppAction::CopyLogLine => {
                let line = self
                    .container_presenter
                    .selected_log_line()
                    .map(|line| line.display_line());
                match line.as_deref().map(copy_text) {
                    Some(Ok(())) => {
                        self.popup_message =
                            Some(PopupMessage::Info(resources::logs_copy_success_message()));
                    }
                    Some(Err(e)) => {
                        self.popup_message =
                            Some(PopupMessage::Error(resources::logs_copy_error_message(&e)));
                    }
                    None => {}
                }
            }
            AppAction::NextLogMatch => self.container_presenter.next_log_match(),
            AppAction::PreviousLogMatch => self.container_presenter.previous_log_match(),
            AppAction::NavigateUp | AppAction::ScrollUp => {
                self.container_presenter.previous_logs_line()
            }
            AppAction::NavigateDown | AppAction::ScrollDown => {
                self.container_presenter.next_logs_line()
            }
            AppAction::PageUp => self.container_presenter.previous_logs_page(10),
            AppAction::PageDown => self.container_presenter.next_logs_page(10),
            AppAction::Select => {
                if let Some(index) = self.container_presenter.selected_logs_line() {
                    self.expanded_log_line = Some(index);
                }
            }
            _ => {}
        }
    }

    pub(crate) fn handle_container_explorer_action(&mut self, action: AppAction) {
        match action {
            AppAction::Back => {
                if self.container_explorer.is_filter_active() {
                    self.container_explorer.deactivate_filter();
                } else {
                    // A pending listing/read is cancelled; a pending copy
                    // keeps running in the background and reports its result
                    // popup when it finishes.
                    self.take_pending_file_op();
                    self.container_explorer.set_loading(false);
                    self.container_explorer.clear();
                    self.screen = self
                        .explorer_return_screen
                        .take()
                        .unwrap_or(Screen::ContainerList);
                }
            }
            AppAction::NavigateUp => self.container_explorer.navigate_up(),
            AppAction::NavigateDown => self.container_explorer.navigate_down(),
            AppAction::PageUp => {
                for _ in 0..10 {
                    self.container_explorer.navigate_up();
                }
            }
            AppAction::PageDown => {
                for _ in 0..10 {
                    self.container_explorer.navigate_down();
                }
            }
            AppAction::Select => {
                if let Some(dir_path) = self.container_explorer.selected_dir_path() {
                    self.start_explorer_listing(&dir_path, PendingFileOpKind::Navigate);
                }
            }
            AppAction::GoToParent => {
                if self.container_explorer.can_go_up() {
                    let parent = self.container_explorer.current_path();
                    let parent = crate::application::container::parent_path(&parent);
                    self.container_explorer.go_to_parent();
                    if let Some(parent) = parent {
                        self.start_explorer_listing(&parent, PendingFileOpKind::Navigate);
                    }
                }
            }
            AppAction::ActivateFilter => self.container_explorer.activate_filter(),
            AppAction::ToggleSort => self.container_explorer.toggle_sort(),
            AppAction::Refresh => {
                if self.container_explorer.listing.is_some() {
                    let path = self.container_explorer.current_path();
                    self.start_explorer_listing(&path, PendingFileOpKind::Refresh);
                }
            }
            AppAction::ViewFile => {
                if let Some(entry) = self.container_explorer.selected_entry().cloned() {
                    if !entry.is_dir() {
                        self.start_file_view(&entry.path);
                    }
                }
            }
            AppAction::CopyFile => {
                if let Some(entry) = self.container_explorer.selected_entry().cloned() {
                    self.start_copy_to_host(&entry.path);
                }
            }
            _ => {}
        }
    }

    pub(crate) fn open_container_explorer(&mut self, container_id: &str, container_name: &str) {
        // Switch to the explorer screen first so the loading bar is visible
        // while the initial listing runs in the background.
        self.container_explorer.open(container_id, container_name);
        self.explorer_return_screen = Some(match self.screen {
            Screen::StackContainers => Screen::StackContainers,
            _ => Screen::ContainerList,
        });
        self.screen = Screen::ContainerExplorer;
        self.start_explorer_listing("/", PendingFileOpKind::Navigate);
    }

    /// Spawns a background listing of `path`. Ignored while another listing
    /// or read is pending (same guard as the image pull); a background copy
    /// does not block navigation.
    fn start_explorer_listing(&mut self, path: &str, kind: PendingFileOpKind) {
        if self.pending_file_op.is_some() {
            return;
        }
        self.container_explorer.set_loading(true);
        let container_id = self.container_explorer.container_id.clone();
        let container_name = self.container_explorer.container_name.clone();
        let subscription =
            self.container_actions
                .spawn_list_files(&container_id, &container_name, path);
        self.pending_file_op = Some(PendingFileOp { subscription, kind });
    }

    fn start_file_view(&mut self, path: &str) {
        if self.pending_file_op.is_some() {
            return;
        }
        self.container_explorer.set_loading(true);
        let container_id = self.container_explorer.container_id.clone();
        let subscription =
            self.container_actions
                .spawn_read_file(&container_id, path, FILE_VIEW_MAX_BYTES);
        self.pending_file_op = Some(PendingFileOp {
            subscription,
            kind: PendingFileOpKind::Read,
        });
    }

    /// Spawns a background copy to the host. Unlike listing and read, the
    /// copy survives leaving the explorer screen: it runs to completion and
    /// reports its result popup via [`App::drain_file_copy`].
    fn start_copy_to_host(&mut self, path: &str) {
        if self.pending_file_op.is_some() || self.pending_file_copy.is_some() {
            return;
        }
        self.container_explorer.set_loading(true);
        let container_id = self.container_explorer.container_id.clone();
        let subscription = self
            .container_actions
            .spawn_copy_to_host(&container_id, path);
        self.pending_file_copy = Some(subscription);
    }
}
