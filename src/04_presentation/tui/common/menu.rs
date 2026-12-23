use super::{render_action_bar, resources, split_menu_area, AppAction, Theme};
use crate::presentation::tui::app::{App, Screen};
use ratatui::{
    layout::Rect,
    widgets::{List, ListItem, ListState, Paragraph},
    Frame,
};

pub fn render_main_menu(frame: &mut Frame, area: Rect, state: &mut ListState) {
    let [title_area, menu_area, help_area] = split_menu_area(area);

    let title = Paragraph::new(resources::APP_TITLE)
        .style(Theme::title_style())
        .block(Theme::section_block(None));
    frame.render_widget(title, title_area);

    let items: Vec<ListItem> = resources::MAIN_MENU_ITEMS
        .iter()
        .copied()
        .map(ListItem::new)
        .collect();

    let list = List::new(items)
        .block(Theme::section_block(Some(resources::MAIN_MENU_BLOCK_TITLE)))
        .highlight_style(Theme::highlight_style())
        .highlight_symbol(resources::MAIN_MENU_HIGHLIGHT_SYMBOL);

    frame.render_stateful_widget(list, menu_area, state);
    render_action_bar(frame, help_area, resources::MAIN_MENU_HELP);
}

impl App {
    pub(crate) async fn handle_main_menu_action(&mut self, action: AppAction) {
        match action {
            AppAction::NavigateUp => {
                if let Some(selected) = self.menu_state.selected() {
                    let last_index = resources::MAIN_MENU_ITEMS.len() - 1;
                    let new_selected = if selected == 0 {
                        last_index
                    } else {
                        selected - 1
                    };
                    self.menu_state.select(Some(new_selected));
                }
            }
            AppAction::NavigateDown => {
                if let Some(selected) = self.menu_state.selected() {
                    let last_index = resources::MAIN_MENU_ITEMS.len() - 1;
                    let new_selected = if selected >= last_index {
                        0
                    } else {
                        selected + 1
                    };
                    self.menu_state.select(Some(new_selected));
                }
            }
            AppAction::Select => {
                if let Some(selected) = self.menu_state.selected() {
                    match selected {
                        0 => {
                            self.screen = Screen::ContainerList;
                            self.load_containers().await;
                        }
                        1 => {
                            self.screen = Screen::VolumeList;
                            self.load_volumes().await;
                        }
                        2 => {
                            self.screen = Screen::ImageList;
                            self.load_images().await;
                        }
                        3 => {
                            self.screen = Screen::StackList;
                            self.load_stacks().await;
                        }
                        4 => {
                            self.screen = Screen::NetworkList;
                            self.load_networks().await;
                        }
                        5 => self.should_quit = true,
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::render_main_menu;
    use crate::presentation::tui::common::resources;
    use ratatui::{backend::TestBackend, buffer::Buffer, widgets::ListState, Terminal};

    fn buffer_text(buffer: &Buffer) -> String {
        buffer
            .content
            .iter()
            .map(|cell| cell.symbol())
            .collect::<String>()
    }

    #[test]
    fn test_render_main_menu_displays_core_text() {
        let backend = TestBackend::new(80, 20);
        let mut terminal = Terminal::new(backend).unwrap();
        let mut state = ListState::default();
        state.select(Some(1));

        terminal
            .draw(|frame| render_main_menu(frame, frame.area(), &mut state))
            .unwrap();

        let text = buffer_text(terminal.backend().buffer());
        assert!(text.contains(resources::APP_TITLE));
        assert!(text.contains(resources::MAIN_MENU_BLOCK_TITLE.trim()));
        assert!(text.contains(resources::MAIN_MENU_HELP.trim()));
        assert!(text.contains("Containers"));
        assert!(text.contains("Volumes"));
        assert!(text.contains("Images"));
        assert!(text.contains("Stacks"));
        assert!(text.contains("Quit"));
    }
}
