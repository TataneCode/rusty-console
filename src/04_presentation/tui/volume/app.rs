//! Volume use-case coordination: loading.

use crate::application::volume::VolumeDto;
use crate::presentation::tui::app::App;
use crate::presentation::tui::common::PopupMessage;
use crate::presentation::tui::volume::{render_volume_details, render_volume_list};
use ratatui::{layout::Rect, Frame};

impl App {
    pub(crate) async fn load_volumes(&mut self) {
        self.volume_presenter.set_loading(true);
        match self.volume_actions.load_volumes().await {
            Ok(volumes) => self.volume_presenter.set_volumes(volumes),
            Err(e) => self.popup_message = Some(PopupMessage::Error(e.to_string())),
        }
        self.volume_presenter.set_loading(false);
    }
}

impl App {
    pub(crate) fn render_volume_list_screen(
        &mut self,
        frame: &mut Frame,
        content_area: Rect,
        spinner_char: &str,
    ) {
        let presenter = &mut self.volume_presenter;
        let is_loading = presenter.is_loading();
        let active_filter = presenter.active_filter().map(str::to_string);
        let volumes: Vec<VolumeDto> = presenter.filtered_volumes().into_iter().cloned().collect();
        let selection_state = &mut presenter.selection.state;
        render_volume_list(
            frame,
            content_area,
            &volumes,
            selection_state,
            active_filter.as_deref(),
            is_loading,
            spinner_char,
        );
    }

    pub(crate) fn render_volume_details_screen(&mut self, frame: &mut Frame, content_area: Rect) {
        if let Some(volume) = &self.volume_presenter.selected_volume {
            render_volume_details(frame, content_area, volume);
        }
        self.apply_details_selection(frame, content_area);
    }
}
