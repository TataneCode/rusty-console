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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::presentation::tui::common::test_fixtures::*;
    use crate::presentation::tui::common::PopupMessage;
    use ratatui::{backend::TestBackend, Terminal};
    #[test]
    fn test_render_extracts_selected_text_and_highlights_cells() {
        use ratatui::style::Modifier;
        let mut app = empty_app();
        app.screen = Screen::ContainerDetails;
        app.container_presenter.set_details(make_container_dto());
        // Select the first two text lines of the details block (100x20
        // terminal: breadcrumb 3 rows, help bar 3 rows, border 1 row).
        app.details_selection = Some(((2, 4), (40, 5)));
        let backend = TestBackend::new(100, 20);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal.draw(|frame| app.render(frame)).unwrap();

        let text = app
            .details_selection_text
            .clone()
            .expect("selection text extracted on render");
        assert!(text.contains("abc123"), "selected text: {text:?}");
        assert!(text.contains("web"), "selected text: {text:?}");
        assert_eq!(text.lines().count(), 2, "selected text: {text:?}");

        let buffer = terminal.backend().buffer();
        let reversed = buffer
            .content
            .iter()
            .filter(|cell| cell.modifier.contains(Modifier::REVERSED))
            .count();
        assert!(reversed > 0, "selection cells should be highlighted");

        // Leaving the details screen clears the selection
        app.screen = Screen::ContainerList;
        terminal.draw(|frame| app.render(frame)).unwrap();
        assert!(app.details_selection_text.is_none());
    }

    #[test]
    fn test_details_mouse_down_and_drag_update_selection() {
        use crossterm::event::{KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
        let mouse = |kind, column, row| MouseEvent {
            kind,
            column,
            row,
            modifiers: KeyModifiers::empty(),
        };
        let mut app = empty_app();
        // Mouse is ignored off the details screens
        app.screen = Screen::ContainerList;
        app.handle_details_mouse(mouse(MouseEventKind::Down(MouseButton::Left), 5, 4));
        assert!(app.details_selection.is_none());

        app.screen = Screen::ContainerDetails;
        app.handle_details_mouse(mouse(MouseEventKind::Down(MouseButton::Left), 5, 4));
        assert_eq!(app.details_selection, Some(((5, 4), (5, 4))));
        app.handle_details_mouse(mouse(MouseEventKind::Drag(MouseButton::Left), 20, 8));
        assert_eq!(app.details_selection, Some(((5, 4), (20, 8))));
        // A modal overlay freezes the selection
        app.popup_message = Some(PopupMessage::Error("boom".to_string()));
        app.handle_details_mouse(mouse(MouseEventKind::Down(MouseButton::Left), 1, 1));
        assert_eq!(app.details_selection, Some(((5, 4), (20, 8))));
    }

    #[tokio::test]
    async fn test_copy_action_without_selection_is_noop() {
        let mut app = empty_app();
        app.screen = Screen::ContainerDetails;
        app.container_presenter.set_details(make_container_dto());
        app.handle_action(AppAction::Copy).await;
        assert!(
            app.popup_message.is_none(),
            "copy without a text selection must be a no-op"
        );
    }

    #[tokio::test]
    async fn test_copy_action_on_each_details_screen_shows_popup_feedback() {
        for screen in [
            Screen::ContainerDetails,
            Screen::VolumeDetails,
            Screen::ImageDetails,
            Screen::NetworkDetails,
        ] {
            let mut app = empty_app();
            app.screen = screen.clone();
            match &screen {
                Screen::ContainerDetails => {
                    app.container_presenter.set_details(make_container_dto())
                }
                Screen::VolumeDetails => app
                    .volume_presenter
                    .set_details(make_volume_dto(true, false)),
                Screen::ImageDetails => app.image_presenter.set_details(make_image_dto(true)),
                Screen::NetworkDetails => app
                    .network_presenter
                    .set_details(make_network_dto(false, 1)),
                _ => {}
            }
            app.details_selection_text = Some("selected text".to_string());
            app.handle_action(AppAction::Copy).await;
            assert!(
                app.popup_message.is_some(),
                "copy feedback popup should be shown on {screen:?} (success or clipboard error)"
            );
        }
    }
}
