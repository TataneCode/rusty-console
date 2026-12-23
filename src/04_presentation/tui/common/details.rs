//! Details screens shared behavior: back/copy actions, mouse text selection
//! and selection highlighting.

use crate::presentation::tui::app::{App, Screen};
use crate::presentation::tui::common::AppAction;
use crossterm::event::{MouseButton, MouseEvent, MouseEventKind};
use ratatui::{layout::Rect, style::Modifier, Frame};

impl App {
    pub(crate) fn handle_details_action(&mut self, action: AppAction) {
        match action {
            AppAction::Back => match &self.screen {
                Screen::ContainerDetails => {
                    self.container_presenter.clear_details();
                    self.screen = self
                        .details_return_screen
                        .take()
                        .unwrap_or(Screen::ContainerList);
                }
                Screen::VolumeDetails => {
                    self.volume_presenter.clear_details();
                    self.screen = Screen::VolumeList;
                }
                _ => {}
            },
            AppAction::Copy => self.copy_details_selection(),
            _ => {}
        }
    }
    /// Updates the in-app text selection on the details screens from a mouse
    /// event: left-button down starts a selection, drag extends it. Other
    /// screens and modal overlays ignore the mouse.
    pub(crate) fn handle_details_mouse(&mut self, mouse: MouseEvent) {
        let on_details = matches!(
            self.screen,
            Screen::ContainerDetails
                | Screen::VolumeDetails
                | Screen::ImageDetails
                | Screen::NetworkDetails
        );
        if !on_details || self.has_modal_overlay() {
            return;
        }
        let pos = (mouse.column, mouse.row);
        match mouse.kind {
            MouseEventKind::Down(MouseButton::Left) => {
                self.details_selection = Some((pos, pos));
            }
            MouseEventKind::Drag(MouseButton::Left) => {
                if let Some((start, _)) = self.details_selection {
                    self.details_selection = Some((start, pos));
                }
            }
            _ => {}
        }
    }
    /// Copies the current in-app text selection of a details screen. Without a
    /// selection this is a no-op (same as `CopyLogLine` without a selected
    /// line).
    pub(crate) fn copy_details_selection(&mut self) {
        if let Some(text) = self.details_selection_text.clone() {
            self.copy_to_clipboard(&text);
        }
    }
    /// Highlights the current in-app text selection on a details screen and
    /// refreshes `details_selection_text` from the rendered buffer, so `y`
    /// copies exactly what is selected on screen.
    pub(crate) fn apply_details_selection(&mut self, frame: &mut Frame, content_area: Rect) {
        self.details_selection_text = None;
        let Some((a, b)) = self.details_selection else {
            return;
        };
        // Clamp to the inner area (inside the section border).
        let inner = Rect {
            x: content_area.x + 1,
            y: content_area.y + 1,
            width: content_area.width.saturating_sub(2),
            height: content_area.height.saturating_sub(2),
        };
        let selected = Rect::new(
            a.0.min(b.0),
            a.1.min(b.1),
            a.0.abs_diff(b.0) + 1,
            a.1.abs_diff(b.1) + 1,
        )
        .intersection(inner);
        if selected.width == 0 || selected.height == 0 {
            return;
        }
        let buf = frame.buffer_mut();
        let buf_area = buf.area;
        let cell_index =
            |x: u16, y: u16| ((y - buf_area.y) * buf_area.width + (x - buf_area.x)) as usize;
        for y in selected.y..selected.y + selected.height {
            for x in selected.x..selected.x + selected.width {
                buf.content[cell_index(x, y)].modifier |= Modifier::REVERSED;
            }
        }
        let mut lines: Vec<String> = Vec::new();
        for y in selected.y..selected.y + selected.height {
            let mut line = String::new();
            for x in selected.x..selected.x + selected.width {
                line.push_str(buf.content[cell_index(x, y)].symbol());
            }
            lines.push(line.trim_end().to_string());
        }
        while lines.last().is_some_and(|line| line.is_empty()) {
            lines.pop();
        }
        let text = lines.join("\n");
        if !text.is_empty() {
            self.details_selection_text = Some(text);
        }
    }
}
