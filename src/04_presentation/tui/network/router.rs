//! Network screen routing: network list and details handlers.

use crate::presentation::tui::app::{App, Screen};
use crate::presentation::tui::common::{resources, AppAction, PopupMessage};
use crate::presentation::tui::confirm::ConfirmAction;
use crate::presentation::tui::network::{network_container_line, network_details_text};

impl App {
    pub(crate) async fn handle_network_list_action(&mut self, action: AppAction) {
        match action {
            AppAction::Back => self.screen = Screen::MainMenu,
            AppAction::NavigateUp => self.network_presenter.navigate_up(),
            AppAction::NavigateDown => self.network_presenter.navigate_down(),
            AppAction::Select | AppAction::ViewDetails => {
                if let Some(network) = self.network_presenter.selected_network().cloned() {
                    self.network_presenter.set_details(network);
                    self.screen = Screen::NetworkDetails;
                }
            }
            AppAction::Delete => {
                if let Some(network) = self.network_presenter.selected_network() {
                    if network.builtin {
                        self.popup_message = Some(PopupMessage::Error(
                            resources::NETWORK_BUILTIN_DELETE_MESSAGE.to_string(),
                        ));
                    } else if !network.can_delete {
                        self.popup_message = Some(PopupMessage::Error(
                            resources::NETWORK_IN_USE_DELETE_MESSAGE.to_string(),
                        ));
                    } else {
                        self.confirm_dialog = Some((ConfirmAction::NetworkDelete, true));
                    }
                }
            }
            AppAction::Refresh => self.load_networks().await,
            AppAction::Prune => {
                self.confirm_dialog = Some((ConfirmAction::NetworksPrune, true));
            }
            AppAction::ActivateFilter => {
                self.network_presenter.activate_filter();
            }
            AppAction::ToggleSort => self.network_presenter.toggle_sort(),
            _ => {}
        }
    }
    pub(crate) async fn handle_network_details_action(&mut self, action: AppAction) {
        match action {
            AppAction::Back => {
                self.network_presenter.clear_details();
                self.screen = Screen::NetworkList;
            }
            AppAction::NavigateUp => self.network_presenter.navigate_container_up(),
            AppAction::NavigateDown => self.network_presenter.navigate_container_down(),
            AppAction::Copy => {
                if self.details_selection_text.is_some() {
                    self.copy_details_selection();
                } else {
                    // No mouse selection: fall back to the container line
                    // selected with j/k (network details only).
                    let text = self
                        .network_presenter
                        .selected_network
                        .as_ref()
                        .map(
                            |network| match self.network_presenter.selected_network_container() {
                                Some(container) => network_container_line(container),
                                None => network_details_text(network, None),
                            },
                        );
                    if let Some(text) = text {
                        self.copy_to_clipboard(&text);
                    }
                }
            }
            AppAction::DisconnectContainer => {
                if self
                    .network_presenter
                    .selected_network_container()
                    .is_some()
                {
                    self.confirm_dialog = Some((ConfirmAction::NetworkDisconnect, true));
                }
            }
            AppAction::Refresh => self.refresh_network_details().await,
            _ => {}
        }
    }
    /// Reloads networks and restores the details view for the currently
    /// selected network, falling back to the list screen if it disappeared.
    pub(crate) async fn refresh_network_details(&mut self) {
        let selected_name = self
            .network_presenter
            .selected_network
            .as_ref()
            .map(|network| network.name.clone());

        self.load_networks().await;

        match selected_name {
            Some(name)
                if self
                    .network_presenter
                    .items
                    .iter()
                    .any(|network| network.name == name) =>
            {
                self.network_presenter.select_network_by_name(&name);
            }
            Some(_) => {
                self.network_presenter.clear_details();
                self.screen = Screen::NetworkList;
            }
            None => {}
        }
        self.network_presenter.set_loading(false);
    }
}
