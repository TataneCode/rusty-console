//! Screen routing: maps user actions to screen-specific handlers.

use crate::application::container::ContainerStatsEvent;
use crate::application::container::FILE_VIEW_PAGE_SCROLL;
use crate::presentation::tui::app::{App, Screen};
use crate::presentation::tui::common::{resources, AppAction, PopupMessage};
use crossterm::event::{MouseButton, MouseEvent, MouseEventKind};

use tokio::sync::mpsc::error::TryRecvError;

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

    pub(crate) fn handle_details_action(&mut self, action: AppAction) {
        match action {
            AppAction::Back => match &self.screen {
                Screen::ContainerDetails => {
                    self.container_presenter.clear_details();
                    self.screen = self
                        .details_return_screen
                        .take()
                        .unwrap_or(Screen::ContainerList);
                }
                Screen::VolumeDetails => {
                    self.volume_presenter.clear_details();
                    self.screen = Screen::VolumeList;
                }
                _ => {}
            },
            AppAction::Copy => self.copy_details_selection(),
            _ => {}
        }
    }

    /// Updates the in-app text selection on the details screens from a mouse
    /// event: left-button down starts a selection, drag extends it. Other
    /// screens and modal overlays ignore the mouse.
    pub(crate) fn handle_details_mouse(&mut self, mouse: MouseEvent) {
        let on_details = matches!(
            self.screen,
            Screen::ContainerDetails
                | Screen::VolumeDetails
                | Screen::ImageDetails
                | Screen::NetworkDetails
        );
        if !on_details || self.has_modal_overlay() {
            return;
        }
        let pos = (mouse.column, mouse.row);
        match mouse.kind {
            MouseEventKind::Down(MouseButton::Left) => {
                self.details_selection = Some((pos, pos));
            }
            MouseEventKind::Drag(MouseButton::Left) => {
                if let Some((start, _)) = self.details_selection {
                    self.details_selection = Some((start, pos));
                }
            }
            _ => {}
        }
    }

    /// Copies the current in-app text selection of a details screen. Without a
    /// selection this is a no-op (same as `CopyLogLine` without a selected
    /// line).
    pub(crate) fn copy_details_selection(&mut self) {
        if let Some(text) = self.details_selection_text.clone() {
            self.copy_to_clipboard(&text);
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

    pub(crate) fn drain_container_stats(&mut self) {
        let mut drained_events = Vec::new();
        let mut disconnected = false;

        if let Some(subscription) = self.container_stats_subscription.as_mut() {
            loop {
                match subscription.try_recv() {
                    Ok(event) => drained_events.push(event),
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        disconnected = true;
                        break;
                    }
                }
            }
        }

        if disconnected {
            self.container_stats_subscription = None;
            self.container_presenter.clear_runtime_stats();
            self.stack_presenter.clear_runtime_stats();
        }

        for event in drained_events {
            match event {
                ContainerStatsEvent::Update(update) => {
                    self.container_presenter.apply_stats_update(update.clone());
                    self.stack_presenter.apply_stats_update(update);
                }
                ContainerStatsEvent::Error {
                    container_id,
                    message,
                } => {
                    self.popup_message = Some(PopupMessage::Error(format!(
                        "Stats stream failed for {container_id}: {message}"
                    )));
                }
            }
        }
    }
}
