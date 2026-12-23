//! Screen routing: maps user actions to screen-specific handlers.

use crate::application::container::ContainerStatsEvent;
use crate::application::container::{
    parse_port_mappings, CreateContainerRequest, FILE_VIEW_PAGE_SCROLL,
};
use crate::presentation::tui::app::{AddDialog, AddDialogKind, App, PendingImagePull, Screen};
use crate::presentation::tui::common::{
    copy_text, format_bytes, map_key_to_action, read_text, resources, AppAction, FilterState,
    InputDialogState, PopupMessage,
};
use crate::presentation::tui::confirm::ConfirmAction;
use crossterm::event::{KeyCode, KeyEvent, MouseButton, MouseEvent, MouseEventKind};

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

    pub(crate) async fn execute_confirm_action(&mut self, action: ConfirmAction) {
        // Set loading state based on current screen
        match self.screen {
            Screen::ContainerList => {
                self.container_presenter.set_loading(true);
            }
            Screen::StackContainers => {
                self.stack_presenter.containers.set_loading(true);
            }
            Screen::VolumeList => {
                self.volume_presenter.set_loading(true);
            }
            Screen::ImageList => {
                self.image_presenter.set_loading(true);
            }
            Screen::StackList => {
                self.stack_presenter.set_loading(true);
            }
            Screen::NetworkList | Screen::NetworkDetails => {
                self.network_presenter.set_loading(true);
            }
            _ => {}
        }

        match action {
            ConfirmAction::ContainerDelete(force) => {
                let container_id = match self.screen {
                    Screen::StackContainers => self
                        .stack_presenter
                        .selected_stack_container()
                        .map(|container| container.id.clone()),
                    _ => self
                        .container_presenter
                        .selected_container()
                        .map(|container| container.id.clone()),
                };

                if let Some(container_id) = container_id {
                    if let Err(e) = self
                        .container_actions
                        .delete_container(&container_id, force)
                        .await
                    {
                        self.popup_message = Some(PopupMessage::Error(e.to_string()));
                        self.set_container_list_loading(false);
                    } else if matches!(self.screen, Screen::StackContainers) {
                        self.refresh_stack_containers().await;
                    } else {
                        self.load_containers().await;
                    }
                } else {
                    self.set_container_list_loading(false);
                }
            }
            ConfirmAction::VolumeDelete => {
                if let Some(volume) = self.volume_presenter.selected_volume().cloned() {
                    if let Err(e) = self.volume_actions.delete_volume(&volume.name).await {
                        self.popup_message = Some(PopupMessage::Error(e.to_string()));
                        self.volume_presenter.set_loading(false);
                    } else {
                        self.load_volumes().await;
                    }
                } else {
                    self.volume_presenter.set_loading(false);
                }
            }
            ConfirmAction::ImageDelete(force) => {
                if let Some(image) = self.image_presenter.selected_image().cloned() {
                    if let Err(e) = self.image_actions.delete_image(&image.id, force).await {
                        self.popup_message = Some(PopupMessage::Error(e.to_string()));
                        self.image_presenter.set_loading(false);
                    } else {
                        self.load_images().await;
                    }
                } else {
                    self.image_presenter.set_loading(false);
                }
            }
            ConfirmAction::NetworkDelete => {
                if let Some(network) = self.network_presenter.selected_network().cloned() {
                    if let Err(e) = self.network_actions.delete_network(&network.name).await {
                        self.popup_message = Some(PopupMessage::Error(e.to_string()));
                        self.network_presenter.set_loading(false);
                    } else {
                        self.load_networks().await;
                    }
                } else {
                    self.network_presenter.set_loading(false);
                }
            }
            ConfirmAction::NetworkDisconnect => {
                let target = self
                    .network_presenter
                    .selected_network
                    .as_ref()
                    .map(|network| network.name.clone())
                    .zip(
                        self.network_presenter
                            .selected_network_container()
                            .map(|container| container.name.clone()),
                    );

                if let Some((network_name, container_name)) = target {
                    if let Err(e) = self
                        .network_actions
                        .disconnect_container(&network_name, &container_name)
                        .await
                    {
                        self.popup_message = Some(PopupMessage::Error(e.to_string()));
                        self.network_presenter.set_loading(false);
                    } else {
                        self.refresh_network_details().await;
                    }
                } else {
                    self.network_presenter.set_loading(false);
                }
            }
            ConfirmAction::ContainersPrune => {
                self.set_container_list_loading(true);
                match self.container_actions.prune_containers().await {
                    Ok(result) => {
                        self.popup_message =
                            Some(PopupMessage::Info(resources::prune_result_message(
                                "container",
                                result.deleted_count,
                                &format_bytes(result.space_freed),
                            )));
                        if matches!(self.screen, Screen::StackContainers) {
                            self.refresh_stack_containers().await;
                        } else {
                            self.load_containers().await;
                        }
                    }
                    Err(e) => {
                        self.popup_message = Some(PopupMessage::Error(e.to_string()));
                        self.set_container_list_loading(false);
                    }
                }
            }
            ConfirmAction::VolumesPrune => {
                self.volume_presenter.set_loading(true);
                match self.volume_actions.prune_volumes().await {
                    Ok(result) => {
                        self.popup_message =
                            Some(PopupMessage::Info(resources::prune_result_message(
                                "volume",
                                result.deleted_count,
                                &format_bytes(result.space_freed),
                            )));
                        self.load_volumes().await;
                    }
                    Err(e) => {
                        self.popup_message = Some(PopupMessage::Error(e.to_string()));
                        self.volume_presenter.set_loading(false);
                    }
                }
            }
            ConfirmAction::ImagesPrune => {
                self.image_presenter.set_loading(true);
                match self.image_actions.prune_images().await {
                    Ok(result) => {
                        self.popup_message =
                            Some(PopupMessage::Info(resources::prune_result_message(
                                "image",
                                result.deleted_count,
                                &format_bytes(result.space_freed),
                            )));
                        self.load_images().await;
                    }
                    Err(e) => {
                        self.popup_message = Some(PopupMessage::Error(e.to_string()));
                        self.image_presenter.set_loading(false);
                    }
                }
            }
            ConfirmAction::NetworksPrune => {
                self.network_presenter.set_loading(true);
                match self.network_actions.prune_networks().await {
                    Ok(result) => {
                        self.popup_message = Some(PopupMessage::Info(
                            resources::prune_networks_result_message(result.deleted_count),
                        ));
                        self.load_networks().await;
                    }
                    Err(e) => {
                        self.popup_message = Some(PopupMessage::Error(e.to_string()));
                        self.network_presenter.set_loading(false);
                    }
                }
            }
            ConfirmAction::StackContainersRemoveAll => {
                let ids: Vec<String> = self
                    .stack_presenter
                    .selected_stack()
                    .map(|stack| stack.containers.iter().map(|c| c.id.clone()).collect())
                    .unwrap_or_default();
                match self.stack_actions.remove_all(&ids).await {
                    Ok(_) => {
                        self.load_stacks().await;
                    }
                    Err(e) => {
                        self.popup_message = Some(PopupMessage::Error(e.to_string()));
                        self.stack_presenter.set_loading(false);
                    }
                }
            }
        }
    }

    pub(crate) fn is_filter_active(&self) -> bool {
        match self.screen {
            Screen::ContainerList => self.container_presenter.is_filter_active(),
            Screen::VolumeList => self.volume_presenter.is_filter_active(),
            Screen::ImageList => self.image_presenter.is_filter_active(),
            Screen::NetworkList => self.network_presenter.is_filter_active(),
            Screen::StackList => self.stack_presenter.is_filter_active(),
            Screen::StackContainers => self.stack_presenter.containers.is_filter_active(),
            Screen::ContainerLogs => self.container_presenter.is_log_search_active(),
            Screen::ContainerExplorer => self.container_explorer.is_filter_active(),
            _ => false,
        }
    }

    /// Returns true if the key was consumed by the filter input.
    pub fn handle_filter_key(&mut self, code: KeyCode) -> bool {
        match code {
            KeyCode::Esc => {
                match self.screen {
                    Screen::ContainerList => self.container_presenter.deactivate_filter(),
                    Screen::VolumeList => self.volume_presenter.deactivate_filter(),
                    Screen::ImageList => self.image_presenter.deactivate_filter(),
                    Screen::NetworkList => self.network_presenter.deactivate_filter(),
                    Screen::StackList => self.stack_presenter.deactivate_filter(),
                    Screen::StackContainers => self.stack_presenter.containers.deactivate_filter(),
                    Screen::ContainerLogs => self.container_presenter.deactivate_log_search(),
                    Screen::ContainerExplorer => self.container_explorer.deactivate_filter(),
                    _ => {}
                }
                true
            }
            KeyCode::Backspace => {
                match self.screen {
                    Screen::ContainerList => self.container_presenter.pop_filter_char(),
                    Screen::VolumeList => self.volume_presenter.pop_filter_char(),
                    Screen::ImageList => self.image_presenter.pop_filter_char(),
                    Screen::NetworkList => self.network_presenter.pop_filter_char(),
                    Screen::StackList => self.stack_presenter.pop_filter_char(),
                    Screen::StackContainers => self.stack_presenter.containers.pop_filter_char(),
                    Screen::ContainerLogs => self.container_presenter.pop_log_search_char(),
                    Screen::ContainerExplorer => self.container_explorer.pop_filter_char(),
                    _ => {}
                }
                true
            }
            KeyCode::Char(c) => {
                match self.screen {
                    Screen::ContainerList => self.container_presenter.push_filter_char(c),
                    Screen::VolumeList => self.volume_presenter.push_filter_char(c),
                    Screen::ImageList => self.image_presenter.push_filter_char(c),
                    Screen::NetworkList => self.network_presenter.push_filter_char(c),
                    Screen::StackList => self.stack_presenter.push_filter_char(c),
                    Screen::StackContainers => self.stack_presenter.containers.push_filter_char(c),
                    Screen::ContainerLogs => self.container_presenter.push_log_search_char(c),
                    Screen::ContainerExplorer => self.container_explorer.push_filter_char(c),
                    _ => {}
                }
                true
            }
            _ => false,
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

    /// Copies `text` to the system clipboard and reports the outcome as a
    /// popup (success, or clipboard error e.g. headless session).
    pub(crate) fn copy_to_clipboard(&mut self, text: &str) {
        match copy_text(text) {
            Ok(()) => {
                self.popup_message = Some(PopupMessage::Info(
                    resources::clipboard_copy_success_message(),
                ))
            }
            Err(e) => {
                self.popup_message = Some(PopupMessage::Error(
                    resources::clipboard_copy_error_message(&e),
                ))
            }
        }
    }

    /// Mutable access to the filter/search input active on the current screen.
    fn active_filter_mut(&mut self) -> Option<&mut FilterState> {
        match self.screen {
            Screen::ContainerList => Some(&mut self.container_presenter.filter),
            Screen::VolumeList => Some(&mut self.volume_presenter.filter),
            Screen::ImageList => Some(&mut self.image_presenter.filter),
            Screen::NetworkList => Some(&mut self.network_presenter.filter),
            Screen::StackList => Some(&mut self.stack_presenter.filter),
            Screen::StackContainers => Some(&mut self.stack_presenter.containers.filter),
            Screen::ContainerLogs => Some(&mut self.container_presenter.log_search),
            Screen::ContainerExplorer => Some(&mut self.container_explorer.filter),
            _ => None,
        }
    }

    /// Copies a field value in input mode; only failures raise a popup (a
    /// success popup would swallow the next keypress of the open input).
    fn copy_input_value(&mut self, value: &str) {
        if let Err(e) = copy_text(value) {
            self.popup_message = Some(PopupMessage::Error(
                resources::clipboard_copy_error_message(&e),
            ));
        }
    }

    /// Handles the clipboard shortcuts (Ctrl+Shift+C/X/V) while a text input
    /// is active (add dialog, filter or log search): copy / cut (copy + clear)
    /// / paste (append at the end) the focused field. Returns true when the
    /// key was consumed by an input; plain letters are left to the regular
    /// input handlers so `y`/`x`/`p` stay typeable.
    pub fn handle_input_clipboard_key(&mut self, key: KeyEvent) -> bool {
        let action = match map_key_to_action(key) {
            Some(action @ (AppAction::Copy | AppAction::Cut | AppAction::Paste)) => action,
            _ => return false,
        };
        // An open popup (e.g. a clipboard error) is dismissed by the next
        // mapped key before any clipboard shortcut acts on the input again.
        if self.popup_message.is_some() {
            return false;
        }
        if self.add_dialog.is_some() {
            if self.is_add_dialog_submitting() {
                return true;
            }
            let dialog = self.add_dialog.as_ref().unwrap();
            let value = dialog.state.values()[dialog.state.focused_index()].to_string();
            match action {
                AppAction::Copy => self.copy_input_value(&value),
                AppAction::Cut => {
                    self.copy_input_value(&value);
                    self.add_dialog
                        .as_mut()
                        .unwrap()
                        .state
                        .focused_mut()
                        .clear();
                }
                AppAction::Paste => match read_text() {
                    Ok(text) => self
                        .add_dialog
                        .as_mut()
                        .unwrap()
                        .state
                        .focused_mut()
                        .push_str(&text),
                    Err(e) => {
                        self.popup_message = Some(PopupMessage::Error(
                            resources::clipboard_paste_error_message(&e),
                        ))
                    }
                },
                _ => {}
            }
            return true;
        }
        if self.is_filter_active() {
            let value = self
                .active_filter_mut()
                .map(|filter| filter.value().to_string())
                .unwrap_or_default();
            match action {
                AppAction::Copy => self.copy_input_value(&value),
                AppAction::Cut => {
                    self.copy_input_value(&value);
                    if let Some(filter) = self.active_filter_mut() {
                        filter.clear_value();
                    }
                }
                AppAction::Paste => match read_text() {
                    Ok(text) => {
                        if let Some(filter) = self.active_filter_mut() {
                            filter.push_str(&text);
                        }
                    }
                    Err(e) => {
                        self.popup_message = Some(PopupMessage::Error(
                            resources::clipboard_paste_error_message(&e),
                        ))
                    }
                },
                _ => {}
            }
            return true;
        }
        false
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

impl App {
    pub fn has_modal_overlay(&self) -> bool {
        self.popup_message.is_some()
            || self.confirm_dialog.is_some()
            || self.exec_shell_dialog.is_some()
            || self.add_dialog.is_some()
            || self.help_popup_open
    }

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
