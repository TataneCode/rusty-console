//! Live container stats subscription management.

use crate::application::container::ContainerStatsEvent;
use crate::presentation::tui::app::{App, Screen};
use crate::presentation::tui::common::PopupMessage;
use std::collections::HashSet;
use tokio::sync::mpsc::error::TryRecvError;

impl App {
    pub(crate) async fn refresh_container_stats_subscription(&mut self) {
        self.stop_container_stats_subscription();

        let active_container_ids: HashSet<String> = match self.screen {
            Screen::StackContainers => self
                .stack_presenter
                .containers
                .items
                .iter()
                .filter(|container| container.state.is_active())
                .map(|container| container.id.clone())
                .collect(),
            _ => self
                .container_presenter
                .items
                .iter()
                .filter(|container| container.state.is_active())
                .map(|container| container.id.clone())
                .collect(),
        };
        match self.screen {
            Screen::StackContainers => self
                .stack_presenter
                .retain_runtime_stats(&active_container_ids),
            _ => self
                .container_presenter
                .retain_runtime_stats(&active_container_ids),
        }

        if active_container_ids.is_empty() {
            return;
        }

        match self
            .container_actions
            .subscribe_stats(active_container_ids.iter().cloned().collect())
            .await
        {
            Ok(subscription) => {
                self.container_stats_subscription = Some(subscription);
            }
            Err(error) => {
                self.popup_message = Some(PopupMessage::Error(error.to_string()));
            }
        }
    }

    pub(crate) fn stop_container_stats_subscription(&mut self) {
        if let Some(mut subscription) = self.container_stats_subscription.take() {
            subscription.abort();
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::container::{
        ContainerRuntimeStatsDto, ContainerStatsSubscription, ContainerStatsUpdate,
    };
    use crate::presentation::tui::common::test_fixtures::*;
    #[tokio::test]
    async fn test_drain_container_stats_clears_dead_subscription_on_disconnect() {
        let mut app = empty_app();
        app.container_presenter
            .set_containers(vec![make_container_dto()]);
        let (sender, receiver) = tokio::sync::mpsc::channel(1);
        drop(sender);

        app.container_stats_subscription =
            Some(ContainerStatsSubscription::new(receiver, Vec::new()));
        app.drain_container_stats();

        assert!(app.container_stats_subscription.is_none());
        assert!(app
            .container_presenter
            .items
            .iter()
            .all(|container| container.runtime_stats.is_none()));
    }

    #[tokio::test]
    async fn test_drain_container_stats_applies_updates_and_surfaces_errors() {
        let mut app = empty_app();
        app.container_presenter
            .set_containers(vec![make_container_dto()]);
        let (sender, receiver) = tokio::sync::mpsc::channel(4);
        sender
            .send(ContainerStatsEvent::Update(ContainerStatsUpdate {
                container_id: "abc123".to_string(),
                stats: ContainerRuntimeStatsDto {
                    cpu_percent: 80.0,
                    memory_usage: crate::domain::shared::ByteSize::new(256),
                    memory_limit: crate::domain::shared::ByteSize::new(512),
                    memory_percent: 50.0,
                    network_rx: crate::domain::shared::ByteSize::new(64),
                    network_tx: crate::domain::shared::ByteSize::new(32),
                },
            }))
            .await
            .unwrap();
        sender
            .send(ContainerStatsEvent::Error {
                container_id: "abc123".to_string(),
                message: "boom".to_string(),
            })
            .await
            .unwrap();
        drop(sender);

        app.container_stats_subscription =
            Some(ContainerStatsSubscription::new(receiver, Vec::new()));
        app.drain_container_stats();

        assert_eq!(app.container_presenter.items[0].cpu_display(), "80.0%");
        assert!(matches!(app.popup_message, Some(PopupMessage::Error(_))));
        assert!(app
            .popup_message
            .as_ref()
            .unwrap()
            .as_str()
            .contains("Stats stream failed for abc123"));
    }
}
