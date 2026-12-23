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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::container::traits::MockContainerRepository;
    use crate::application::image::traits::MockImageRepository;
    use crate::application::network::traits::MockNetworkRepository;
    use crate::application::stack::traits::MockStackRepository;
    use crate::application::volume::traits::MockVolumeRepository;
    use crate::presentation::tui::common::test_fixtures::*;
    #[tokio::test]
    async fn test_network_list_and_details_actions() {
        let mut network_repo = MockNetworkRepository::new();
        network_repo.expect_get_all().returning(|| {
            Ok(vec![crate::domain::network::Network::new(
                crate::domain::network::NetworkId::new("net1").unwrap(),
                "app-net",
                "bridge",
                crate::domain::network::NetworkScope::Local,
            )
            .with_containers(vec![
                crate::domain::network::NetworkContainer::new("container-0", "172.20.0.0/16"),
            ])])
        });

        let mut app = build_app(
            MockContainerRepository::new(),
            MockVolumeRepository::new(),
            MockImageRepository::new(),
            MockStackRepository::new(),
            network_repo,
        );

        // Menu entry loads the network list
        app.menu_state.select(Some(4));
        app.handle_main_menu_action(AppAction::Select).await;
        assert_eq!(app.screen, Screen::NetworkList);
        assert_eq!(app.network_presenter.items.len(), 1);

        app.handle_network_list_action(AppAction::NavigateDown)
            .await;
        app.handle_network_list_action(AppAction::NavigateUp).await;
        app.handle_network_list_action(AppAction::ActivateFilter)
            .await;
        assert!(app.network_presenter.is_filter_active());
        assert!(app.handle_filter_key(crossterm::event::KeyCode::Esc));

        // Enter opens details, container navigation moves the selection
        app.handle_network_list_action(AppAction::Select).await;
        assert_eq!(app.screen, Screen::NetworkDetails);
        assert_eq!(
            app.network_presenter.container_selection.selected(),
            Some(0)
        );

        // 'd' on the details screen disconnects the selected container
        app.handle_network_details_action(AppAction::DisconnectContainer)
            .await;
        assert_eq!(
            app.confirm_dialog,
            Some((ConfirmAction::NetworkDisconnect, true))
        );
        app.confirm_dialog = None;

        // Back returns to the list and clears details
        app.handle_network_details_action(AppAction::Back).await;
        assert_eq!(app.screen, Screen::NetworkList);
        assert!(app.network_presenter.selected_network.is_none());

        // Delete on a network with connected containers is refused
        app.handle_network_list_action(AppAction::Delete).await;
        assert!(matches!(app.popup_message, Some(PopupMessage::Error(_))));
        assert!(app
            .popup_message
            .as_ref()
            .unwrap()
            .as_str()
            .contains(resources::NETWORK_IN_USE_DELETE_MESSAGE));
        app.popup_message = None;

        // Delete on a builtin network is refused
        app.network_presenter
            .set_networks(vec![make_network_dto(true, 0)]);
        app.handle_network_list_action(AppAction::Delete).await;
        assert!(app
            .popup_message
            .as_ref()
            .unwrap()
            .as_str()
            .contains(resources::NETWORK_BUILTIN_DELETE_MESSAGE));
        app.popup_message = None;

        // Delete on a deletable network asks for confirmation
        app.network_presenter
            .set_networks(vec![make_network_dto(false, 0)]);
        app.handle_network_list_action(AppAction::Delete).await;
        assert_eq!(
            app.confirm_dialog,
            Some((ConfirmAction::NetworkDelete, true))
        );
        app.confirm_dialog = None;

        // Prune asks for confirmation
        app.handle_network_list_action(AppAction::Prune).await;
        assert_eq!(
            app.confirm_dialog,
            Some((ConfirmAction::NetworksPrune, true))
        );
        app.confirm_dialog = None;
        app.handle_network_list_action(AppAction::Refresh).await;
        app.handle_network_list_action(AppAction::Back).await;
        assert_eq!(app.screen, Screen::MainMenu);
    }
}
