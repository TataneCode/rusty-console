use crate::presentation::tui::app::{App, Screen};
use crate::presentation::tui::common::{format_bytes, resources, PopupMessage};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfirmAction {
    ContainerDelete(bool),
    VolumeDelete,
    ImageDelete(bool),
    NetworkDelete,
    NetworkDisconnect,
    ContainersPrune,
    VolumesPrune,
    ImagesPrune,
    NetworksPrune,
    StackContainersRemoveAll,
}

pub fn confirm_message(action: ConfirmAction) -> &'static str {
    match action {
        ConfirmAction::ContainerDelete(force) => {
            if force {
                resources::FORCE_DELETE_CONTAINER_MESSAGE
            } else {
                resources::DELETE_CONTAINER_MESSAGE
            }
        }
        ConfirmAction::VolumeDelete => resources::DELETE_VOLUME_MESSAGE,
        ConfirmAction::NetworkDelete => resources::DELETE_NETWORK_MESSAGE,
        ConfirmAction::NetworkDisconnect => resources::DISCONNECT_CONTAINER_MESSAGE,
        ConfirmAction::ImageDelete(force) => {
            if force {
                resources::FORCE_DELETE_IMAGE_MESSAGE
            } else {
                resources::DELETE_IMAGE_MESSAGE
            }
        }
        ConfirmAction::ContainersPrune => resources::PRUNE_CONTAINERS_MESSAGE,
        ConfirmAction::VolumesPrune => resources::PRUNE_VOLUMES_MESSAGE,
        ConfirmAction::NetworksPrune => resources::PRUNE_NETWORKS_MESSAGE,
        ConfirmAction::ImagesPrune => resources::PRUNE_IMAGES_MESSAGE,
        ConfirmAction::StackContainersRemoveAll => resources::REMOVE_ALL_STACK_CONTAINERS_MESSAGE,
    }
}

impl App {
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::container::traits::MockContainerRepository;
    use crate::application::image::traits::MockImageRepository;
    use crate::application::network::traits::MockNetworkRepository;
    use crate::application::shared::PruneResultDto;
    use crate::application::stack::traits::MockStackRepository;
    use crate::application::volume::traits::MockVolumeRepository;
    use crate::presentation::tui::common::test_fixtures::*;

    #[test]
    fn test_confirm_message_delete_container() {
        assert_eq!(
            confirm_message(ConfirmAction::ContainerDelete(false)),
            resources::DELETE_CONTAINER_MESSAGE
        );
        assert_eq!(
            confirm_message(ConfirmAction::ContainerDelete(true)),
            resources::FORCE_DELETE_CONTAINER_MESSAGE
        );
    }

    #[test]
    fn test_confirm_message_prunes() {
        assert_eq!(
            confirm_message(ConfirmAction::ContainersPrune),
            resources::PRUNE_CONTAINERS_MESSAGE
        );
        assert_eq!(
            confirm_message(ConfirmAction::VolumesPrune),
            resources::PRUNE_VOLUMES_MESSAGE
        );
        assert_eq!(
            confirm_message(ConfirmAction::ImagesPrune),
            resources::PRUNE_IMAGES_MESSAGE
        );
    }

    #[test]
    fn test_confirm_message_delete_volume_and_stack() {
        assert_eq!(
            confirm_message(ConfirmAction::VolumeDelete),
            resources::DELETE_VOLUME_MESSAGE
        );
        assert_eq!(
            confirm_message(ConfirmAction::StackContainersRemoveAll),
            resources::REMOVE_ALL_STACK_CONTAINERS_MESSAGE
        );
    }

    #[test]
    fn test_confirm_message_network_actions() {
        assert_eq!(
            confirm_message(ConfirmAction::NetworkDelete),
            resources::DELETE_NETWORK_MESSAGE
        );
        assert_eq!(
            confirm_message(ConfirmAction::NetworkDisconnect),
            resources::DISCONNECT_CONTAINER_MESSAGE
        );
        assert_eq!(
            confirm_message(ConfirmAction::NetworksPrune),
            resources::PRUNE_NETWORKS_MESSAGE
        );
    }

    #[test]
    fn test_confirm_message_delete_image() {
        assert_eq!(
            confirm_message(ConfirmAction::ImageDelete(false)),
            resources::DELETE_IMAGE_MESSAGE
        );
        assert_eq!(
            confirm_message(ConfirmAction::ImageDelete(true)),
            resources::FORCE_DELETE_IMAGE_MESSAGE
        );
    }

    #[tokio::test]
    async fn test_execute_confirm_action_delete_and_prune_paths() {
        let mut container_repo = MockContainerRepository::new();
        container_repo
            .expect_delete()
            .times(2)
            .returning(|_, _| Ok(()));
        container_repo.expect_prune().returning(|| {
            Ok(PruneResultDto {
                deleted_count: 2,
                space_freed: 1024,
            })
        });
        container_repo
            .expect_get_all()
            .times(2)
            .returning(|| Ok(vec![]));
        expect_empty_stats_subscription(&mut container_repo, 1);
        let mut volume_repo = MockVolumeRepository::new();
        volume_repo.expect_delete().returning(|_| Ok(()));
        volume_repo.expect_prune().returning(|| {
            Ok(PruneResultDto {
                deleted_count: 1,
                space_freed: 256,
            })
        });
        volume_repo
            .expect_get_all()
            .times(2)
            .returning(|| Ok(vec![]));
        let mut image_repo = MockImageRepository::new();
        image_repo.expect_delete().returning(|_, _| Ok(()));
        image_repo.expect_prune().returning(|| {
            Ok(PruneResultDto {
                deleted_count: 3,
                space_freed: 2048,
            })
        });
        image_repo
            .expect_get_all()
            .times(2)
            .returning(|| Ok(vec![make_image()]));
        let mut stack_repo = MockStackRepository::new();
        stack_repo
            .expect_get_all()
            .returning(|| Ok(vec![make_stack(1)]));
        stack_repo.expect_remove_all().returning(|_| Ok(()));

        let mut app = build_app(
            container_repo,
            volume_repo,
            image_repo,
            stack_repo,
            MockNetworkRepository::new(),
        );
        app.container_presenter
            .set_containers(vec![make_container_dto()]);
        app.volume_presenter
            .set_volumes(vec![make_volume_dto(false, true)]);
        app.image_presenter.set_images(vec![make_image_dto(true)]);
        app.stack_presenter
            .set_stacks(vec![make_stack_dto(vec![make_stack_container(
                false, true,
            )])]);
        app.stack_presenter
            .set_stack_containers(vec![make_stack_container(false, true)]);

        app.execute_confirm_action(ConfirmAction::ContainerDelete(true))
            .await;
        app.execute_confirm_action(ConfirmAction::ContainersPrune)
            .await;
        assert!(matches!(app.popup_message, Some(PopupMessage::Info(_))));
        assert!(app
            .popup_message
            .as_ref()
            .unwrap()
            .as_str()
            .contains("Pruned 2 container(s)"));

        app.execute_confirm_action(ConfirmAction::VolumeDelete)
            .await;
        app.execute_confirm_action(ConfirmAction::VolumesPrune)
            .await;
        assert!(matches!(app.popup_message, Some(PopupMessage::Info(_))));
        assert!(app
            .popup_message
            .as_ref()
            .unwrap()
            .as_str()
            .contains("Pruned 1 volume(s)"));

        app.execute_confirm_action(ConfirmAction::ImageDelete(true))
            .await;
        app.execute_confirm_action(ConfirmAction::ImagesPrune).await;
        assert!(matches!(app.popup_message, Some(PopupMessage::Info(_))));
        assert!(app
            .popup_message
            .as_ref()
            .unwrap()
            .as_str()
            .contains("Pruned 3 image(s)"));

        app.screen = Screen::StackContainers;
        app.execute_confirm_action(ConfirmAction::ContainerDelete(true))
            .await;
        assert_eq!(app.screen, Screen::StackContainers);

        app.screen = Screen::StackList;
        app.stack_presenter.set_loading(true);
        app.execute_confirm_action(ConfirmAction::StackContainersRemoveAll)
            .await;
        assert!(!app.stack_presenter.is_loading());
    }

    #[tokio::test]
    async fn test_execute_confirm_action_network_paths() {
        let mut network_repo = MockNetworkRepository::new();
        network_repo.expect_get_all().returning(|| Ok(vec![]));
        network_repo.expect_delete().returning(|_| Ok(()));
        network_repo.expect_prune().returning(|| {
            Ok(PruneResultDto {
                deleted_count: 2,
                space_freed: 0,
            })
        });
        network_repo
            .expect_disconnect()
            .withf(|network, container, force| {
                network == "app-net" && container == "container-0" && !force
            })
            .returning(|_, _, _| Ok(()));

        let mut app = build_app(
            MockContainerRepository::new(),
            MockVolumeRepository::new(),
            MockImageRepository::new(),
            MockStackRepository::new(),
            network_repo,
        );

        // Delete reloads the list after success
        app.screen = Screen::NetworkList;
        app.network_presenter
            .set_networks(vec![make_network_dto(false, 0)]);
        app.execute_confirm_action(ConfirmAction::NetworkDelete)
            .await;
        assert!(!app.network_presenter.is_loading());

        // Disconnect refreshes the details view of the same network
        app.screen = Screen::NetworkDetails;
        app.network_presenter
            .set_details(make_network_dto(false, 1));
        app.execute_confirm_action(ConfirmAction::NetworkDisconnect)
            .await;
        assert!(!app.network_presenter.is_loading());

        // Prune reports the deleted count
        app.screen = Screen::NetworkList;
        app.execute_confirm_action(ConfirmAction::NetworksPrune)
            .await;
        assert!(matches!(app.popup_message, Some(PopupMessage::Info(_))));
        assert!(app
            .popup_message
            .as_ref()
            .unwrap()
            .as_str()
            .contains("Pruned 2 network(s)"));
    }
}
