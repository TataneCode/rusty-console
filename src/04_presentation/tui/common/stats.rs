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
