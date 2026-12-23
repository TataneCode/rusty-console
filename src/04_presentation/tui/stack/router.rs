//! Stack screen routing: stack list and stack containers handlers.

use crate::presentation::tui::app::{App, Screen};
use crate::presentation::tui::common::{AppAction, PopupMessage};
use crate::presentation::tui::confirm::ConfirmAction;

impl App {
    pub(crate) async fn handle_stack_list_action(&mut self, action: AppAction) {
        match action {
            AppAction::Back => self.screen = Screen::MainMenu,
            AppAction::NavigateUp => self.stack_presenter.navigate_up(),
            AppAction::NavigateDown => self.stack_presenter.navigate_down(),
            AppAction::Select => {
                if let Some(stack) = self.stack_presenter.selected_stack() {
                    let containers = stack.containers.clone();
                    self.stack_presenter.set_stack_containers(containers);
                    self.screen = Screen::StackContainers;
                    self.refresh_container_stats_subscription().await;
                }
            }
            AppAction::StartStop => {
                self.stack_presenter.set_loading(true);
                if let Some(stack) = self.stack_presenter.selected_stack() {
                    let ids = stack
                        .containers
                        .iter()
                        .filter(|c| c.can_start)
                        .map(|c| c.id.clone())
                        .collect::<Vec<_>>();
                    if !ids.is_empty() {
                        if let Err(e) = self.stack_actions.start_all(&ids).await {
                            self.popup_message = Some(PopupMessage::Error(e.to_string()));
                            self.stack_presenter.set_loading(false);
                        } else {
                            self.load_stacks().await;
                        }
                    } else {
                        self.stack_presenter.set_loading(false);
                    }
                } else {
                    self.stack_presenter.set_loading(false);
                }
            }
            AppAction::StopAll => {
                self.stack_presenter.set_loading(true);
                if let Some(stack) = self.stack_presenter.selected_stack() {
                    let ids = stack
                        .containers
                        .iter()
                        .filter(|c| c.can_stop)
                        .map(|c| c.id.clone())
                        .collect::<Vec<_>>();
                    if !ids.is_empty() {
                        if let Err(e) = self.stack_actions.stop_all(&ids).await {
                            self.popup_message = Some(PopupMessage::Error(e.to_string()));
                            self.stack_presenter.set_loading(false);
                        } else {
                            self.load_stacks().await;
                        }
                    } else {
                        self.stack_presenter.set_loading(false);
                    }
                } else {
                    self.stack_presenter.set_loading(false);
                }
            }
            AppAction::RemoveAll => {
                if let Some(stack) = self.stack_presenter.selected_stack() {
                    if !stack.containers.is_empty() {
                        self.confirm_dialog = Some((ConfirmAction::StackContainersRemoveAll, true));
                    }
                }
            }
            AppAction::Refresh => self.load_stacks().await,
            AppAction::ActivateFilter => {
                self.stack_presenter.activate_filter();
            }
            AppAction::ToggleSort => self.stack_presenter.toggle_sort(),
            _ => {}
        }
    }

    pub(crate) async fn handle_stack_containers_action(&mut self, action: AppAction) {
        match action {
            AppAction::Back => {
                self.stop_container_stats_subscription();
                self.stack_presenter.clear_runtime_stats();
                self.screen = Screen::StackList;
                self.stack_presenter.set_stack_containers(vec![]);
                self.load_stacks().await;
            }
            AppAction::NavigateUp => self.stack_presenter.navigate_container_up(),
            AppAction::NavigateDown => self.stack_presenter.navigate_container_down(),
            AppAction::ViewLogs => {
                if let Some(container) = self.stack_presenter.selected_stack_container().cloned() {
                    self.container_presenter.deactivate_log_search();
                    self.load_container_logs_by(&container.id, &container.name)
                        .await;
                    if self.container_presenter.logs.is_some() {
                        self.logs_return_screen = Some(Screen::StackContainers);
                        self.screen = Screen::ContainerLogs;
                    }
                }
            }
            AppAction::Select | AppAction::ViewDetails => {
                if let Some(container) = self.stack_presenter.selected_stack_container().cloned() {
                    self.load_container_details(&container.id).await;
                    if self.container_presenter.selected_container.is_some() {
                        self.details_return_screen = Some(Screen::StackContainers);
                        self.screen = Screen::ContainerDetails;
                    }
                }
            }
            AppAction::StartStop => {
                if let Some(container) = self.stack_presenter.selected_stack_container().cloned() {
                    self.stack_presenter.containers.set_loading(true);
                    let result = if container.can_stop {
                        self.container_actions.stop_container(&container.id).await
                    } else if container.can_start {
                        self.container_actions.start_container(&container.id).await
                    } else {
                        self.stack_presenter.containers.set_loading(false);
                        return;
                    };
                    match result {
                        Ok(_) => self.refresh_stack_containers().await,
                        Err(e) => {
                            self.popup_message = Some(PopupMessage::Error(e.to_string()));
                            self.stack_presenter.containers.set_loading(false);
                        }
                    }
                }
            }
            AppAction::Delete => {
                if let Some(container) = self.stack_presenter.selected_stack_container() {
                    let force = container.can_stop;
                    self.confirm_dialog = Some((ConfirmAction::ContainerDelete(force), true));
                }
            }
            AppAction::PauseUnpause => {
                if let Some(container) = self.stack_presenter.selected_stack_container().cloned() {
                    self.stack_presenter.containers.set_loading(true);
                    let result = if container.can_pause {
                        self.container_actions.pause_container(&container.id).await
                    } else if container.can_unpause {
                        self.container_actions
                            .unpause_container(&container.id)
                            .await
                    } else {
                        self.stack_presenter.containers.set_loading(false);
                        return;
                    };
                    match result {
                        Ok(_) => self.refresh_stack_containers().await,
                        Err(e) => {
                            self.popup_message = Some(PopupMessage::Error(e.to_string()));
                            self.stack_presenter.containers.set_loading(false);
                        }
                    }
                }
            }
            AppAction::Restart => {
                if let Some(container) = self.stack_presenter.selected_stack_container().cloned() {
                    if !container.can_restart {
                        return;
                    }
                    self.stack_presenter.containers.set_loading(true);
                    match self
                        .container_actions
                        .restart_container(&container.id)
                        .await
                    {
                        Ok(_) => self.refresh_stack_containers().await,
                        Err(e) => {
                            self.popup_message = Some(PopupMessage::Error(e.to_string()));
                            self.stack_presenter.containers.set_loading(false);
                        }
                    }
                }
            }
            AppAction::Refresh => self.refresh_stack_containers().await,
            AppAction::Prune => {
                self.confirm_dialog = Some((ConfirmAction::ContainersPrune, true));
            }
            AppAction::ActivateFilter => {
                self.stack_presenter.containers.activate_filter();
            }
            AppAction::Exec => self.open_exec_shell_dialog(),
            AppAction::Add => self.open_add_dialog(),
            AppAction::ToggleSort => self.stack_presenter.containers.toggle_sort(),
            AppAction::BrowseFiles => {
                if let Some(container) = self.stack_presenter.selected_stack_container().cloned() {
                    self.open_container_explorer(&container.id, &container.name);
                }
            }
            _ => {}
        }
    }
}
