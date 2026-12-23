//! Modal overlays rendered on top of every screen: dimming, help popup,
//! expanded log line, file view, confirm dialog and popup message.

use crate::presentation::tui::app::App;
use crate::presentation::tui::common::{
    dim_background, render_confirm_dialog, render_expanded_log_line, render_help_popup,
    render_popup_message,
};
use crate::presentation::tui::confirm::confirm_message;
use crate::presentation::tui::container::render_file_view;
use ratatui::Frame;

impl App {
    pub(crate) fn render_overlays(&mut self, frame: &mut Frame) {
        let has_overlay = self.expanded_log_line.is_some()
            || self.confirm_dialog.is_some()
            || self.popup_message.is_some()
            || self.exec_shell_dialog.is_some()
            || self.add_dialog.is_some()
            || self.help_popup_open
            || self.container_explorer.file_view.is_some();
        if has_overlay {
            dim_background(frame);
        }
        if self.help_popup_open {
            if let Some(help_text) = self.current_help_text() {
                render_help_popup(frame, help_text, &mut self.help_popup_state);
            }
        }
        if let Some(line) = self.container_presenter.logs.as_ref().and_then(|logs| {
            self.expanded_log_line
                .and_then(|index| logs.lines.get(index))
        }) {
            render_expanded_log_line(frame, &line.timestamp_display(), &line.message);
        }
        if let (Some(content), Some(path)) = (
            self.container_explorer.file_view.as_ref(),
            self.container_explorer.file_view_path.as_deref(),
        ) {
            let scroll = self.container_explorer.file_view_scroll;
            render_file_view(frame, path, content, scroll);
        }
        if let Some((action, selected_yes)) = &self.confirm_dialog {
            render_confirm_dialog(frame, confirm_message(*action), *selected_yes);
        }
        if let Some(message) = &self.popup_message {
            render_popup_message(frame, message);
        }
    }
}
