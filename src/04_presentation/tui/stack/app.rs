//! Stack use-case coordination: loading and stack containers refresh.

use crate::presentation::tui::app::App;
use crate::presentation::tui::common::PopupMessage;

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
