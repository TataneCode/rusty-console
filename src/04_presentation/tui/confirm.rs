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
}
