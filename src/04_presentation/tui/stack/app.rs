//! Stack use-case coordination: loading and stack containers refresh.

use crate::application::stack::{StackContainerDto, StackDto};
use crate::presentation::tui::app::App;
use crate::presentation::tui::common::PopupMessage;
use crate::presentation::tui::stack::{
    render_stack_containers, render_stack_list, StackHelpBarState,
};
use ratatui::{layout::Rect, Frame};

impl App {
    pub(crate) async fn load_stacks(&mut self) {
        self.stack_presenter.set_loading(true);
        match self.stack_actions.load_stacks().await {
            Ok(stacks) => self.stack_presenter.set_stacks(stacks),
            Err(e) => self.popup_message = Some(PopupMessage::Error(e.to_string())),
        }
        self.stack_presenter.set_loading(false);
    }
    pub(crate) async fn refresh_stack_containers(&mut self) {
        self.stack_presenter.containers.set_loading(true);
        let selected_stack_name = self
            .stack_presenter
            .selected_stack()
            .map(|stack| stack.name.clone());
        self.load_stacks().await;
        if let Some(stack_name) = selected_stack_name {
            self.stack_presenter.select_stack_by_name(&stack_name);
        }

        let containers = self
            .stack_presenter
            .selected_stack()
            .map(|stack| stack.containers.clone())
            .unwrap_or_default();
        self.stack_presenter.set_stack_containers(containers);
        self.stack_presenter.containers.set_loading(false);
        self.refresh_container_stats_subscription().await;
    }
}

impl App {
    pub(crate) fn render_stack_list_screen(
        &mut self,
        frame: &mut Frame,
        content_area: Rect,
        spinner_char: &str,
    ) {
        let presenter = &mut self.stack_presenter;
        let is_loading = presenter.is_loading();
        let active_filter = presenter.active_filter().map(str::to_string);
        let stacks: Vec<StackDto> = presenter.filtered_stacks().into_iter().cloned().collect();
        let selection_state = &mut presenter.selection.state;
        render_stack_list(
            frame,
            content_area,
            &stacks,
            selection_state,
            active_filter.as_deref(),
            StackHelpBarState {
                is_loading,
                spinner_char,
            },
        );
    }

    pub(crate) fn render_stack_containers_screen(
        &mut self,
        frame: &mut Frame,
        content_area: Rect,
        spinner_char: &str,
    ) {
        let presenter = &mut self.stack_presenter;
        let stack_name = presenter
            .selected_stack()
            .map(|s| s.name.as_str())
            .unwrap_or("Stack")
            .to_string();
        let is_loading = presenter.containers.is_loading();
        let active_filter = presenter.containers.active_filter().map(str::to_string);
        let containers: Vec<StackContainerDto> = presenter
            .filtered_stack_containers()
            .into_iter()
            .cloned()
            .collect();
        let selection_state = &mut presenter.containers.selection.state;
        render_stack_containers(
            frame,
            content_area,
            &stack_name,
            &containers,
            selection_state,
            active_filter.as_deref(),
            StackHelpBarState {
                is_loading,
                spinner_char,
            },
        );
    }
}
