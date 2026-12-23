//! Network use-case coordination: loading.

use crate::application::network::NetworkDto;
use crate::presentation::tui::app::App;
use crate::presentation::tui::common::PopupMessage;
use crate::presentation::tui::network::{render_network_details, render_network_list};
use ratatui::{layout::Rect, Frame};

impl App {
    pub(crate) async fn load_networks(&mut self) {
        self.network_presenter.set_loading(true);
        match self.network_actions.load_networks().await {
            Ok(networks) => self.network_presenter.set_networks(networks),
            Err(e) => self.popup_message = Some(PopupMessage::Error(e.to_string())),
        }
        self.network_presenter.set_loading(false);
    }
}

impl App {
    pub(crate) fn render_network_list_screen(
        &mut self,
        frame: &mut Frame,
        content_area: Rect,
        spinner_char: &str,
    ) {
        let presenter = &mut self.network_presenter;
        let is_loading = presenter.is_loading();
        let active_filter = presenter.active_filter().map(str::to_string);
        let networks: Vec<NetworkDto> =
            presenter.filtered_networks().into_iter().cloned().collect();
        let selection_state = &mut presenter.selection.state;
        render_network_list(
            frame,
            content_area,
            &networks,
            selection_state,
            active_filter.as_deref(),
            is_loading,
            spinner_char,
        );
    }

    pub(crate) fn render_network_details_screen(&mut self, frame: &mut Frame, content_area: Rect) {
        let presenter = &self.network_presenter;
        if let Some(network) = &presenter.selected_network {
            render_network_details(
                frame,
                content_area,
                network,
                presenter.container_selection.selected(),
            );
        }
        self.apply_details_selection(frame, content_area);
    }
}
