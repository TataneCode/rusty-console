//! Container screen routing: container list, logs and file explorer handlers.

use crate::application::container::FILE_VIEW_MAX_BYTES;
use crate::presentation::tui::app::{App, PendingFileOp, PendingFileOpKind, Screen};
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::container::traits::MockContainerRepository;
    use crate::application::container::{FileOpEvent, FileOpSubscription};
    use crate::application::image::traits::MockImageRepository;
    use crate::application::network::traits::MockNetworkRepository;
    use crate::application::stack::traits::MockStackRepository;
    use crate::application::volume::traits::MockVolumeRepository;
    use crate::domain::container::ContainerState;
    use crate::presentation::tui::common::test_fixtures::*;
    use chrono::Utc;
    use crossterm::event::KeyCode;
    #[tokio::test]
    async fn test_explorer_copy_survives_leaving_the_explorer() {
        // A completed-copy subscription proves the popup shows even when the
        // user left the explorer before the copy finished.
        let mut app = explorer_app();
        app.screen = Screen::ContainerList;
        app.container_presenter
            .set_containers(vec![make_container_dto()]);
        app.handle_container_list_action(AppAction::BrowseFiles)
            .await;
        drain_pending_file_ops(&mut app).await;

        // Start a copy, then leave the explorer before it completes.
        app.handle_action(AppAction::CopyFile).await;
        assert!(app.pending_file_copy.is_some());
        app.handle_action(AppAction::Back).await;
        assert_eq!(app.screen, Screen::ContainerList);
        assert!(
            app.pending_file_copy.is_some(),
            "copy must keep running in the background"
        );

        // Replace the pending subscription with a completed one: the next
        // drain must show the result popup even outside the explorer screen.
        app.pending_file_copy = Some(FileOpSubscription::completed(FileOpEvent::CopyCompleted {
            result: Ok(std::path::PathBuf::from("/tmp/app.conf")),
        }));
        drain_pending_file_copy(&mut app).await;
        assert!(app.pending_file_copy.is_none());
        match &app.popup_message {
            Some(PopupMessage::Info(msg)) => assert!(msg.contains("Copied to")),
            other => panic!("expected info popup, got {other:?}"),
        }
    }

    #[tokio::test]
    async fn test_explorer_file_ops_ignored_while_one_is_pending() {
        let mut app = explorer_app();
        app.screen = Screen::ContainerList;
        app.container_presenter
            .set_containers(vec![make_container_dto()]);
        app.handle_container_list_action(AppAction::BrowseFiles)
            .await;

        // Replace the spawned listing with one that never completes.
        app.take_pending_file_op();
        app.pending_file_op = Some(never_completing_file_op(PendingFileOpKind::Navigate));
        assert!(app.container_explorer.is_loading());

        // Navigation actions are ignored while an operation is pending.
        app.handle_action(AppAction::Select).await;
        assert!(app.pending_file_op.is_some());
        app.handle_action(AppAction::GoToParent).await;
        assert!(!app.container_explorer.can_go_up());
        app.handle_action(AppAction::Refresh).await;
        app.handle_action(AppAction::ViewFile).await;
        assert!(app.container_explorer.file_view.is_none());
        app.handle_action(AppAction::CopyFile).await;
        assert!(app.pending_file_copy.is_none());

        // Esc cancels the pending operation and leaves the explorer.
        app.handle_action(AppAction::Back).await;
        assert!(app.pending_file_op.is_none());
        assert!(!app.container_explorer.is_loading());
        assert_eq!(app.screen, Screen::ContainerList);
    }

    #[tokio::test]
    async fn test_explorer_listing_error_shows_popup_and_stays() {
        let mut container_repo = MockContainerRepository::new();
        container_repo
            .expect_list_files()
            .returning(|_, _| Err(crate::application::error::AppError::repository("boom")));
        let mut app = build_app(
            container_repo,
            MockVolumeRepository::new(),
            MockImageRepository::new(),
            MockStackRepository::new(),
            MockNetworkRepository::new(),
        );
        app.screen = Screen::ContainerList;
        app.container_presenter
            .set_containers(vec![make_container_dto()]);
        app.handle_container_list_action(AppAction::BrowseFiles)
            .await;
        assert_eq!(app.screen, Screen::ContainerExplorer);
        assert!(app.container_explorer.is_loading());

        drain_pending_file_ops(&mut app).await;
        assert!(!app.container_explorer.is_loading());
        match &app.popup_message {
            Some(PopupMessage::Error(msg)) => assert!(msg.contains("boom")),
            other => panic!("expected error popup, got {other:?}"),
        }
        // The initial listing failed: the explorer steps back to the caller.
        assert_eq!(app.container_explorer.current_path(), "/");
        assert!(app.container_explorer.listing.is_none());
    }

    #[tokio::test]
    async fn test_explorer_help_popup_lists_explorer_commands() {
        let mut app = explorer_app();
        app.screen = Screen::ContainerList;
        app.container_presenter
            .set_containers(vec![make_container_dto()]);
        app.handle_container_list_action(AppAction::BrowseFiles)
            .await;
        drain_pending_file_ops(&mut app).await;

        app.handle_action(AppAction::ToggleHelp).await;
        assert!(app.help_popup_open);
        let rendered = render_app(&mut app);
        assert!(rendered.contains("Keybindings"));
        assert!(rendered.contains("c: Copy"));
        assert!(rendered.contains("v: View"));
        assert!(rendered.contains("h: Up"));
    }

    #[tokio::test]
    async fn test_explorer_filter_and_sort() {
        let mut app = explorer_app();
        app.screen = Screen::ContainerList;
        app.container_presenter
            .set_containers(vec![make_container_dto()]);
        app.handle_container_list_action(AppAction::BrowseFiles)
            .await;
        drain_pending_file_ops(&mut app).await;

        app.handle_action(AppAction::ActivateFilter).await;
        assert!(app.container_explorer.is_filter_active());
        assert!(app.handle_filter_key(KeyCode::Char('a')));
        assert!(app.handle_filter_key(KeyCode::Char('p')));
        assert_eq!(app.container_explorer.filtered_items().len(), 1);
        assert!(app.handle_filter_key(KeyCode::Esc));
        assert!(!app.container_explorer.is_filter_active());
        assert_eq!(app.container_explorer.filtered_items().len(), 2);

        app.handle_action(AppAction::ToggleSort).await;
        let names: Vec<&str> = app
            .container_explorer
            .filtered_items()
            .iter()
            .map(|e| e.name.as_str())
            .collect();
        assert_eq!(names, vec!["app.conf", "etc"]);
    }

    #[tokio::test]
    async fn test_explorer_copy_file_shows_success_popup() {
        // Completed subscription: the copy result drives the info popup and
        // clears the loading state. Extraction into a real directory is
        // covered by the service-level test.
        let mut app = explorer_app();
        app.screen = Screen::ContainerList;
        app.container_presenter
            .set_containers(vec![make_container_dto()]);
        app.handle_container_list_action(AppAction::BrowseFiles)
            .await;
        drain_pending_file_ops(&mut app).await;

        app.handle_action(AppAction::NavigateDown).await;
        app.handle_action(AppAction::CopyFile).await;
        assert!(app.pending_file_copy.is_some());
        assert!(app.container_explorer.is_loading());

        app.pending_file_copy = Some(FileOpSubscription::completed(FileOpEvent::CopyCompleted {
            result: Ok(std::path::PathBuf::from("/tmp/app.conf")),
        }));
        drain_pending_file_copy(&mut app).await;
        assert!(app.pending_file_copy.is_none());
        assert!(!app.container_explorer.is_loading());
        match &app.popup_message {
            Some(PopupMessage::Info(msg)) => assert!(msg.contains("Copied to")),
            other => panic!("expected info popup, got {other:?}"),
        }
    }

    #[tokio::test]
    async fn test_explorer_view_file_inert_on_directories() {
        let mut app = explorer_app();
        app.screen = Screen::ContainerList;
        app.container_presenter
            .set_containers(vec![make_container_dto()]);
        app.handle_container_list_action(AppAction::BrowseFiles)
            .await;
        drain_pending_file_ops(&mut app).await;

        app.handle_action(AppAction::ViewFile).await;
        assert!(app.container_explorer.file_view.is_none());
    }

    #[tokio::test]
    async fn test_explorer_view_file_opens_and_closes_popup() {
        let mut app = explorer_app();
        app.screen = Screen::ContainerList;
        app.container_presenter
            .set_containers(vec![make_container_dto()]);
        app.handle_container_list_action(AppAction::BrowseFiles)
            .await;
        drain_pending_file_ops(&mut app).await;

        app.handle_action(AppAction::NavigateDown).await;
        app.handle_action(AppAction::ViewFile).await;
        assert!(app.pending_file_op.is_some());
        assert!(app.container_explorer.is_loading());
        drain_pending_file_ops(&mut app).await;
        assert!(app.container_explorer.file_view.is_some());
        assert_eq!(
            app.container_explorer.file_view_path.as_deref(),
            Some("/app.conf")
        );
        let rendered = render_app(&mut app);
        assert!(rendered.contains("File content /app.conf"));
        assert!(rendered.contains("hello world"));

        // Navigation scrolls the popup, Esc closes it.
        app.handle_action(AppAction::NavigateDown).await;
        app.handle_action(AppAction::Back).await;
        assert!(app.container_explorer.file_view.is_none());
        assert_eq!(app.screen, Screen::ContainerExplorer);
    }

    #[tokio::test]
    async fn test_explorer_enter_on_file_does_not_navigate() {
        let mut app = explorer_app();
        app.screen = Screen::ContainerList;
        app.container_presenter
            .set_containers(vec![make_container_dto()]);
        app.handle_container_list_action(AppAction::BrowseFiles)
            .await;
        drain_pending_file_ops(&mut app).await;

        app.handle_action(AppAction::NavigateDown).await;
        app.handle_action(AppAction::Select).await;
        assert_eq!(app.container_explorer.current_path(), "/");
        assert_eq!(app.screen, Screen::ContainerExplorer);
    }

    #[tokio::test]
    async fn test_explorer_navigation_enter_parent_and_back() {
        let mut app = explorer_app();
        app.screen = Screen::ContainerList;
        app.container_presenter
            .set_containers(vec![make_container_dto()]);
        app.handle_container_list_action(AppAction::BrowseFiles)
            .await;
        drain_pending_file_ops(&mut app).await;

        // Enter selects the first directory (etc).
        app.handle_action(AppAction::Select).await;
        assert!(app.pending_file_op.is_some());
        assert!(app.container_explorer.is_loading());
        drain_pending_file_ops(&mut app).await;
        assert_eq!(app.container_explorer.current_path(), "/etc");
        assert!(app.container_explorer.can_go_up());

        // h goes back to the parent.
        app.handle_action(AppAction::GoToParent).await;
        drain_pending_file_ops(&mut app).await;
        assert_eq!(app.container_explorer.current_path(), "/");

        // Esc leaves the explorer and returns to the container list.
        app.handle_action(AppAction::Back).await;
        assert_eq!(app.screen, Screen::ContainerList);
        assert!(app.container_explorer.listing.is_none());
    }

    #[tokio::test]
    async fn test_browse_files_opens_explorer_on_container_root() {
        let mut app = explorer_app();
        app.screen = Screen::ContainerList;
        app.container_presenter
            .set_containers(vec![make_container_dto()]);

        app.handle_container_list_action(AppAction::BrowseFiles)
            .await;

        // The screen switches immediately and shows the loading bar while
        // the listing runs in the background.
        assert_eq!(app.screen, Screen::ContainerExplorer);
        assert_eq!(app.explorer_return_screen, Some(Screen::ContainerList));
        assert_eq!(app.container_explorer.current_path(), "/");
        assert!(app.pending_file_op.is_some());
        assert!(app.container_explorer.is_loading());
        let rendered = render_app(&mut app);
        assert!(rendered.contains("Files: web /"));
        assert!(rendered.contains("Loading..."));

        drain_pending_file_ops(&mut app).await;
        assert!(app.pending_file_op.is_none());
        assert!(!app.container_explorer.is_loading());
        assert_eq!(app.container_explorer.list.items.len(), 2);
        let rendered = render_app(&mut app);
        assert!(rendered.contains("Files: web /"));
        assert!(rendered.contains("etc/"));
        assert!(rendered.contains("app.conf"));
    }

    #[tokio::test]
    async fn test_add_key_opens_container_dialog_on_container_list() {
        let mut app = build_app(
            MockContainerRepository::new(),
            MockVolumeRepository::new(),
            MockImageRepository::new(),
            MockStackRepository::new(),
            MockNetworkRepository::new(),
        );
        app.screen = Screen::ContainerList;
        app.handle_container_list_action(AppAction::Add).await;
        assert!(app.add_dialog.is_some());
        assert_eq!(app.add_dialog.as_ref().unwrap().state.values().len(), 3);
    }

    #[tokio::test]
    async fn test_export_logs_action_success_and_error_feedback() {
        let mut mock = MockContainerRepository::new();
        mock.expect_export_logs()
            .withf(|id| id == "abc123")
            .returning(|_| Ok("2026-10-26T10:30:00Z line1\n".to_string()));
        let mut app = build_app(
            mock,
            MockVolumeRepository::new(),
            MockImageRepository::new(),
            MockStackRepository::new(),
            MockNetworkRepository::new(),
        );
        app.screen = Screen::ContainerLogs;
        app.container_presenter
            .set_logs(crate::application::container::ContainerLogsDto {
                container_id: "abc123".to_string(),
                container_name: "web".to_string(),
                lines: vec![crate::application::container::LogLineDto {
                    timestamp: None,
                    message: "line1".to_string(),
                }],
            });

        // No logs loaded -> E does nothing
        app.container_presenter.clear_logs();
        app.handle_action(AppAction::ExportLogs).await;
        assert!(app.popup_message.is_none());

        // With logs -> export succeeds, info popup with file name
        let dir =
            std::env::temp_dir().join(format!("rusty_app_test_{}_{}", std::process::id(), line!()));
        std::fs::create_dir_all(&dir).unwrap();
        let _cwd_guard = CwdGuard::new(&dir);
        app.container_presenter
            .set_logs(crate::application::container::ContainerLogsDto {
                container_id: "abc123".to_string(),
                container_name: "web".to_string(),
                lines: vec![crate::application::container::LogLineDto {
                    timestamp: None,
                    message: "line1".to_string(),
                }],
            });
        app.handle_action(AppAction::ExportLogs).await;
        match &app.popup_message {
            Some(PopupMessage::Info(msg)) => {
                assert!(msg.starts_with("Logs exported to web_"));
                assert!(msg.ends_with(".log"));
            }
            other => panic!("expected info popup, got {other:?}"),
        }
        app.popup_message = None;
        drop(_cwd_guard);
        std::fs::remove_dir_all(&dir).ok();

        // Error case -> error popup
        let mut mock = MockContainerRepository::new();
        mock.expect_export_logs().returning(|_| {
            Err(crate::application::error::AppError::repository(
                "docker down",
            ))
        });
        let mut app = build_app(
            mock,
            MockVolumeRepository::new(),
            MockImageRepository::new(),
            MockStackRepository::new(),
            MockNetworkRepository::new(),
        );
        app.screen = Screen::ContainerLogs;
        app.container_presenter
            .set_logs(crate::application::container::ContainerLogsDto {
                container_id: "abc123".to_string(),
                container_name: "web".to_string(),
                lines: vec![crate::application::container::LogLineDto {
                    timestamp: None,
                    message: "line1".to_string(),
                }],
            });
        app.handle_action(AppAction::ExportLogs).await;
        match &app.popup_message {
            Some(PopupMessage::Error(msg)) => assert!(msg.contains("docker down")),
            other => panic!("expected error popup, got {other:?}"),
        }
    }

    #[tokio::test]
    async fn test_log_search_workflow_via_actions() {
        let mut app = empty_app();
        app.screen = Screen::ContainerLogs;
        app.container_presenter
            .set_logs(crate::application::container::ContainerLogsDto {
                container_id: "abc123".to_string(),
                container_name: "web".to_string(),
                lines: vec![
                    crate::application::container::LogLineDto {
                        timestamp: None,
                        message: "starting app".to_string(),
                    },
                    crate::application::container::LogLineDto {
                        timestamp: None,
                        message: "ERROR disk full".to_string(),
                    },
                    crate::application::container::LogLineDto {
                        timestamp: None,
                        message: "error retrying".to_string(),
                    },
                ],
            });

        // '/' on the logs screen activates the log search
        app.handle_action(AppAction::ActivateLogSearch).await;
        assert!(app.container_presenter.is_log_search_active());

        // Typed characters are consumed by the input handler
        assert!(app.handle_filter_key(KeyCode::Char('e')));
        assert!(app.handle_filter_key(KeyCode::Char('r')));
        assert!(app.handle_filter_key(KeyCode::Char('r')));
        assert!(app.handle_filter_key(KeyCode::Char('o')));
        assert!(app.handle_filter_key(KeyCode::Char('r')));
        assert_eq!(app.container_presenter.log_search_value(), "error");

        // Enter confirms and jumps to the first match
        app.handle_action(AppAction::Select).await;
        assert!(!app.container_presenter.is_log_search_active());
        assert_eq!(app.container_presenter.log_search_results, vec![1, 2]);
        assert_eq!(app.container_presenter.selected_logs_line(), Some(1));

        // n / N navigate between matches with wrap-around
        app.handle_action(AppAction::NextLogMatch).await;
        assert_eq!(app.container_presenter.selected_logs_line(), Some(2));
        app.handle_action(AppAction::NextLogMatch).await;
        assert_eq!(app.container_presenter.selected_logs_line(), Some(1));
        app.handle_action(AppAction::PreviousLogMatch).await;
        assert_eq!(app.container_presenter.selected_logs_line(), Some(2));

        // Esc during input closes without validating
        app.handle_action(AppAction::ActivateLogSearch).await;
        assert!(app.handle_filter_key(KeyCode::Char('x')));
        assert!(app.handle_filter_key(KeyCode::Esc));
        assert!(!app.container_presenter.is_log_search_active());
        assert_eq!(app.container_presenter.log_search_value(), "");
        assert!(app.container_presenter.log_search_results.is_empty());

        // Leaving the screen clears the search
        app.handle_action(AppAction::ActivateLogSearch).await;
        app.handle_action(AppAction::Back).await;
        assert!(app.container_presenter.log_search_results.is_empty());
        assert!(app.container_presenter.logs.is_none());
    }

    #[tokio::test]
    async fn test_expanded_log_line_overlay_open_and_close() {
        let mut app = empty_app();
        app.screen = Screen::ContainerLogs;
        app.container_presenter
            .set_logs(crate::application::container::ContainerLogsDto {
                container_id: "abc123".to_string(),
                container_name: "web".to_string(),
                lines: vec![
                    crate::application::container::LogLineDto {
                        timestamp: None,
                        message: "line1".to_string(),
                    },
                    crate::application::container::LogLineDto {
                        timestamp: None,
                        message: "line2".to_string(),
                    },
                ],
            });
        app.handle_action(AppAction::Select).await;
        assert_eq!(app.expanded_log_line, Some(0));
        // While the overlay is open, screen actions are intercepted
        app.handle_action(AppAction::Back).await;
        assert_eq!(app.expanded_log_line, None);
        assert_eq!(app.screen, Screen::ContainerLogs);
        // Selection still intact after closing
        app.handle_container_logs_action(AppAction::NavigateDown)
            .await;
        assert_eq!(app.container_presenter.selected_logs_line(), Some(1));
        app.handle_action(AppAction::Select).await;
        assert_eq!(app.expanded_log_line, Some(1));
        app.handle_action(AppAction::Select).await;
        assert_eq!(app.expanded_log_line, None);
        app.expanded_log_line = Some(0);
        app.handle_action(AppAction::Back).await;
        assert_eq!(app.expanded_log_line, None);
        assert!(!app.should_quit);

        app.screen = Screen::ContainerDetails;
        app.container_presenter.set_details(make_container_dto());
        app.handle_details_action(AppAction::Back);
        assert_eq!(app.screen, Screen::ContainerList);

        app.screen = Screen::ImageDetails;
        app.image_presenter.set_details(make_image_dto(true));
        app.handle_image_details_action(AppAction::Back).await;
        assert_eq!(app.screen, Screen::ImageList);

        app.screen = Screen::VolumeDetails;
        app.volume_presenter
            .set_details(make_volume_dto(true, false));
        app.handle_details_action(AppAction::Back);
        assert_eq!(app.screen, Screen::VolumeList);
    }

    #[tokio::test]
    async fn test_copy_log_line_without_selection_is_noop() {
        let mut app = empty_app();
        app.screen = Screen::ContainerLogs;
        app.handle_action(AppAction::CopyLogLine).await;
        assert!(app.popup_message.is_none());
    }

    #[tokio::test]
    async fn test_copy_log_line_shows_popup_feedback() {
        let mut app = empty_app();
        app.screen = Screen::ContainerLogs;
        app.container_presenter
            .set_logs(crate::application::container::ContainerLogsDto {
                container_id: "abc123".to_string(),
                container_name: "web".to_string(),
                lines: vec![crate::application::container::LogLineDto {
                    timestamp: None,
                    message: "line1".to_string(),
                }],
            });
        app.handle_action(AppAction::CopyLogLine).await;
        assert!(
            app.popup_message.is_some(),
            "copy feedback popup should be shown (success or clipboard error)"
        );
    }

    #[tokio::test]
    async fn test_handle_container_log_and_details_actions() {
        let mut app = empty_app();
        app.screen = Screen::ContainerLogs;
        app.container_presenter
            .set_logs(crate::application::container::ContainerLogsDto {
                container_id: "abc123".to_string(),
                container_name: "web".to_string(),
                lines: vec![crate::application::container::LogLineDto {
                    timestamp: None,
                    message: "line1".to_string(),
                }],
            });
        app.handle_container_logs_action(AppAction::ScrollDown)
            .await;
        app.handle_container_logs_action(AppAction::ScrollUp).await;
        app.handle_container_logs_action(AppAction::Back).await;
        assert_eq!(app.screen, Screen::ContainerList);
        assert!(app.container_presenter.logs.is_none());
    }

    #[tokio::test]
    async fn test_handle_container_list_actions_cover_navigation_and_mutations() {
        let mut container_repo = MockContainerRepository::new();
        container_repo
            .expect_get_logs()
            .returning(|_, _| Ok("line1\nline2".to_string()));
        container_repo.expect_get_by_id().returning(|_| {
            Ok(Some(crate::domain::container::Container::new(
                crate::domain::container::ContainerId::new("abc123").unwrap(),
                "web",
                "nginx:latest",
                ContainerState::Running,
                "Up",
                Utc::now(),
            )))
        });
        container_repo.expect_stop().returning(|_| Ok(()));
        container_repo.expect_pause().returning(|_| Ok(()));
        container_repo.expect_restart().returning(|_| Ok(()));
        container_repo.expect_get_all().times(4).returning(|| {
            Ok(vec![crate::domain::container::Container::new(
                crate::domain::container::ContainerId::new("abc123").unwrap(),
                "web",
                "nginx:latest",
                ContainerState::Running,
                "Up",
                Utc::now(),
            )])
        });
        expect_empty_stats_subscription(&mut container_repo, 4);

        let mut app = build_app(
            container_repo,
            MockVolumeRepository::new(),
            MockImageRepository::new(),
            MockStackRepository::new(),
            MockNetworkRepository::new(),
        );
        app.screen = Screen::ContainerList;
        app.container_presenter
            .set_containers(vec![make_container_dto()]);

        app.handle_container_list_action(AppAction::NavigateDown)
            .await;
        app.handle_container_list_action(AppAction::NavigateUp)
            .await;
        app.handle_container_list_action(AppAction::ActivateFilter)
            .await;
        assert!(app.container_presenter.is_filter_active());

        app.handle_container_list_action(AppAction::ViewLogs).await;
        assert_eq!(app.screen, Screen::ContainerLogs);

        app.screen = Screen::ContainerList;
        app.handle_container_list_action(AppAction::ViewDetails)
            .await;
        assert_eq!(app.screen, Screen::ContainerDetails);

        app.screen = Screen::ContainerList;
        app.handle_container_list_action(AppAction::StartStop).await;
        app.handle_container_list_action(AppAction::PauseUnpause)
            .await;
        app.handle_container_list_action(AppAction::Restart).await;
        app.handle_container_list_action(AppAction::Refresh).await;

        app.handle_container_list_action(AppAction::Delete).await;
        assert_eq!(
            app.confirm_dialog,
            Some((ConfirmAction::ContainerDelete(true), true))
        );

        app.confirm_dialog = None;
        app.handle_container_list_action(AppAction::Prune).await;
        assert_eq!(
            app.confirm_dialog,
            Some((ConfirmAction::ContainersPrune, true))
        );

        app.confirm_dialog = None;
        app.handle_container_list_action(AppAction::Exec).await;
        assert!(app.exec_shell_dialog.is_some());

        app.handle_container_list_action(AppAction::Back).await;
        assert_eq!(app.screen, Screen::MainMenu);
        assert!(app.container_stats_subscription.is_none());
        assert!(app
            .container_presenter
            .items
            .iter()
            .all(|container| container.runtime_stats.is_none()));
    }
}
