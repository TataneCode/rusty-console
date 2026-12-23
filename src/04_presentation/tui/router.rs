//! Screen routing: maps user actions to screen-specific handlers.

use crate::application::container::FILE_VIEW_PAGE_SCROLL;
use crate::presentation::tui::app::{App, Screen};
use crate::presentation::tui::common::{resources, AppAction};

impl App {
    pub async fn handle_action(&mut self, action: AppAction) {
        // Ctrl+C quits the app from any screen, even with a modal overlay open.
        if matches!(action, AppAction::Quit) {
            self.should_quit = true;
            return;
        }
        if matches!(action, AppAction::Select)
            && self.screen == Screen::ContainerLogs
            && self.container_presenter.is_log_search_active()
        {
            self.container_presenter.confirm_log_search();
            return;
        }
        if self.popup_message.is_some() {
            self.popup_message = None;
            return;
        }

        if let Some((confirm_action, selected_yes)) = &mut self.confirm_dialog {
            match action {
                AppAction::NavigateUp | AppAction::NavigateDown => {
                    *selected_yes = !*selected_yes;
                }
                AppAction::Select => {
                    if *selected_yes {
                        let confirm_action = *confirm_action;
                        self.confirm_dialog = None;
                        self.execute_confirm_action(confirm_action).await;
                    } else {
                        self.confirm_dialog = None;
                    }
                }
                AppAction::Back => {
                    self.confirm_dialog = None;
                }
                _ => {}
            }
            return;
        }

        if self.expanded_log_line.is_some() {
            match action {
                AppAction::Back | AppAction::Select => {
                    self.expanded_log_line = None;
                }
                _ => {}
            }
            return;
        }
        if self.exec_shell_dialog.is_some() {
            self.handle_exec_shell_action(action);
            return;
        }
        if self.screen == Screen::ContainerExplorer && self.container_explorer.file_view.is_some() {
            match action {
                AppAction::Back | AppAction::ViewFile => {
                    self.container_explorer.close_file_view();
                }
                AppAction::NavigateDown | AppAction::ScrollDown => {
                    self.container_explorer
                        .scroll_file_view_down(FILE_VIEW_PAGE_SCROLL);
                }
                AppAction::NavigateUp | AppAction::ScrollUp => {
                    self.container_explorer.scroll_file_view_up();
                }
                _ => {}
            }
            return;
        }
        if self.add_dialog.is_some() {
            self.handle_add_dialog_action(action).await;
            return;
        }

        if self.help_popup_open {
            match action {
                AppAction::ToggleHelp | AppAction::Back => {
                    self.help_popup_open = false;
                }
                AppAction::NavigateUp | AppAction::ScrollUp => self.help_popup_state.scroll_up(),
                AppAction::NavigateDown | AppAction::ScrollDown => {
                    self.help_popup_state.scroll_down();
                }
                AppAction::PageUp => {
                    for _ in 0..10 {
                        self.help_popup_state.scroll_up();
                    }
                }
                AppAction::PageDown => {
                    for _ in 0..10 {
                        self.help_popup_state.scroll_down();
                    }
                }
                _ => {}
            }
            return;
        }

        match action {
            AppAction::ToggleHelp => {
                if self.current_help_text().is_some() {
                    self.help_popup_open = true;
                    self.help_popup_state = Default::default();
                }
            }
            _ => match &self.screen {
                Screen::MainMenu => self.handle_main_menu_action(action).await,
                Screen::ContainerList => self.handle_container_list_action(action).await,
                Screen::ContainerLogs => self.handle_container_logs_action(action).await,
                Screen::ContainerDetails => self.handle_details_action(action),
                Screen::ContainerExplorer => self.handle_container_explorer_action(action),
                Screen::VolumeList => self.handle_volume_list_action(action).await,
                Screen::VolumeDetails => self.handle_details_action(action),
                Screen::ImageList => self.handle_image_list_action(action).await,
                Screen::ImageDetails => self.handle_image_details_action(action).await,
                Screen::NetworkList => self.handle_network_list_action(action).await,
                Screen::NetworkDetails => self.handle_network_details_action(action).await,
                Screen::StackList => self.handle_stack_list_action(action).await,
                Screen::StackContainers => self.handle_stack_containers_action(action).await,
            },
        }
    }

    pub(crate) fn current_help_text(&self) -> Option<&'static str> {
        match self.screen {
            Screen::MainMenu => Some(resources::MAIN_MENU_HELP),
            Screen::ContainerList => Some(resources::CONTAINER_LIST_HELP),
            Screen::ContainerLogs => Some(resources::CONTAINER_LOGS_HELP),
            Screen::ContainerDetails => Some(resources::CONTAINER_DETAILS_HELP),
            Screen::ContainerExplorer => Some(resources::CONTAINER_EXPLORER_HELP),
            Screen::VolumeList => Some(resources::VOLUME_LIST_HELP),
            Screen::VolumeDetails => Some(resources::VOLUME_DETAILS_HELP),
            Screen::ImageList => Some(resources::IMAGE_LIST_HELP),
            Screen::ImageDetails => Some(resources::IMAGE_DETAILS_HELP),
            Screen::NetworkList => Some(resources::NETWORK_LIST_HELP),
            Screen::NetworkDetails => Some(resources::NETWORK_DETAILS_HELP),
            Screen::StackList => Some(resources::STACK_LIST_HELP),
            Screen::StackContainers => Some(resources::STACK_CONTAINERS_HELP),
        }
    }
}

impl App {
    pub fn has_modal_overlay(&self) -> bool {
        self.popup_message.is_some()
            || self.confirm_dialog.is_some()
            || self.exec_shell_dialog.is_some()
            || self.add_dialog.is_some()
            || self.help_popup_open
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::presentation::tui::common::test_fixtures::*;
    use crate::presentation::tui::common::PopupMessage;
    use crate::presentation::tui::confirm::ConfirmAction;
    use crate::presentation::tui::exec::{ExecRefreshTarget, ExecShellDialog};
    use crossterm::event::KeyCode;

    #[derive(Debug)]
    enum OverlayKind {
        Popup,
        Confirm,
        Help,
        ExpandedLogLine,
        ExecShellDialog,
        AddDialog,
    }
    #[tokio::test]
    async fn test_help_popup_scrolls_with_navigation_keys() {
        let mut app = empty_app();
        app.screen = Screen::ContainerList;

        app.handle_action(AppAction::ToggleHelp).await;
        assert!(app.help_popup_open);
        assert_eq!(app.help_popup_state.scroll, 0);

        app.handle_action(AppAction::NavigateUp).await;
        assert_eq!(
            app.help_popup_state.scroll, 0,
            "scroll_up at top stays at 0"
        );

        for _ in 0..3 {
            app.handle_action(AppAction::NavigateDown).await;
        }
        // Viewport length is set at render time; without a render it is 0,
        // so scrolling is unbounded until the next draw. Render to bind it.
        let _ = render_app(&mut app);
        let viewport = app.help_popup_state.viewport_length;
        let content = app.help_popup_state.content_length;
        assert!(
            viewport > 0 && content > viewport,
            "test needs a scrollable popup"
        );

        for _ in 0..content {
            app.handle_action(AppAction::NavigateDown).await;
        }
        let max_scroll = content - viewport;
        assert_eq!(
            app.help_popup_state.scroll, max_scroll,
            "scroll_down clamps at content - viewport"
        );

        app.handle_action(AppAction::PageUp).await;
        assert_eq!(app.help_popup_state.scroll, 0, "PageUp scrolls back to top");
    }

    #[tokio::test]
    async fn test_help_popup_toggles_and_is_modal() {
        let mut app = empty_app();
        app.screen = Screen::ContainerList;

        app.handle_action(AppAction::ToggleHelp).await;
        assert!(app.help_popup_open);
        assert!(app.has_modal_overlay());

        // Other actions are swallowed while the popup is open.
        app.handle_action(AppAction::NavigateDown).await;
        assert!(app.help_popup_open);

        app.handle_action(AppAction::ToggleHelp).await;
        assert!(!app.help_popup_open);

        app.handle_action(AppAction::ToggleHelp).await;
        app.handle_action(AppAction::Back).await;
        assert!(!app.help_popup_open);
        assert!(
            !app.should_quit,
            "Esc must close the popup, not quit the app"
        );

        let rendered = render_app(&mut app);
        assert!(!rendered.contains("Keybindings"));
    }

    #[tokio::test]
    async fn test_quit_action_quits_from_every_screen_and_overlay() {
        let screens = [
            Screen::MainMenu,
            Screen::ContainerList,
            Screen::ContainerLogs,
            Screen::ContainerDetails,
            Screen::ContainerExplorer,
            Screen::VolumeList,
            Screen::VolumeDetails,
            Screen::ImageList,
            Screen::ImageDetails,
            Screen::NetworkList,
            Screen::NetworkDetails,
            Screen::StackList,
            Screen::StackContainers,
        ];
        for screen in screens {
            let mut app = empty_app();
            app.screen = screen.clone();
            app.handle_action(AppAction::Quit).await;
            assert!(app.should_quit, "Quit must quit from {screen:?}");
        }

        for overlay in [
            OverlayKind::Popup,
            OverlayKind::Confirm,
            OverlayKind::Help,
            OverlayKind::ExpandedLogLine,
            OverlayKind::ExecShellDialog,
            OverlayKind::AddDialog,
        ] {
            let mut app = empty_app();
            app.screen = Screen::ContainerList;
            match overlay {
                OverlayKind::Popup => {
                    app.popup_message = Some(PopupMessage::Error("boom".to_string()));
                }
                OverlayKind::Confirm => {
                    app.confirm_dialog = Some((ConfirmAction::VolumeDelete, true));
                }
                OverlayKind::Help => {
                    app.handle_action(AppAction::ToggleHelp).await;
                }
                OverlayKind::ExpandedLogLine => app.expanded_log_line = Some(0),
                OverlayKind::ExecShellDialog => {
                    app.exec_shell_dialog = Some(ExecShellDialog::new(
                        "abc123".to_string(),
                        ExecRefreshTarget::Containers,
                    ));
                }
                OverlayKind::AddDialog => app.open_add_dialog(),
            }
            app.handle_action(AppAction::Quit).await;
            assert!(app.should_quit, "Quit must quit with {overlay:?} open");
        }
    }

    #[tokio::test]
    async fn test_toggle_sort_key_reaches_presenter_from_container_list() {
        use crate::presentation::tui::common::{map_key_to_action_for_context, KeyContext};
        use crossterm::event::{KeyEvent, KeyModifiers};

        let mut app = empty_app();
        let mut zeta = make_container_dto();
        zeta.name = "zeta".to_string();
        let mut alpha = make_container_dto();
        alpha.name = "alpha".to_string();
        app.container_presenter.set_containers(vec![zeta, alpha]);
        app.screen = Screen::ContainerList;

        let action = map_key_to_action_for_context(
            KeyEvent::new(KeyCode::Char('o'), KeyModifiers::empty()),
            KeyContext::Global,
        );
        assert_eq!(action, Some(AppAction::ToggleSort));

        app.handle_action(action.unwrap()).await;
        let names: Vec<&str> = app
            .container_presenter
            .filtered_containers()
            .iter()
            .map(|c| c.name.as_str())
            .collect();
        assert_eq!(names, vec!["alpha", "zeta"]);
    }

    #[tokio::test]
    async fn test_handle_action_clears_popup_and_handles_confirm_dialog() {
        let mut app = empty_app();
        app.popup_message = Some(PopupMessage::Error("boom".to_string()));
        app.handle_action(AppAction::Back).await;
        assert!(app.popup_message.is_none());
        assert!(!app.should_quit);

        app.confirm_dialog = Some((ConfirmAction::VolumeDelete, true));
        app.handle_action(AppAction::NavigateDown).await;
        assert_eq!(
            app.confirm_dialog,
            Some((ConfirmAction::VolumeDelete, false))
        );

        app.handle_action(AppAction::Back).await;
        assert!(app.confirm_dialog.is_none());

        app.confirm_dialog = Some((ConfirmAction::VolumeDelete, false));
        app.handle_action(AppAction::Select).await;
        assert!(app.confirm_dialog.is_none());
    }
}
