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
    use crate::application::container::traits::MockContainerRepository;
    use crate::application::image::traits::MockImageRepository;
    use crate::application::network::traits::MockNetworkRepository;
    use crate::application::stack::traits::MockStackRepository;
    use crate::application::volume::traits::MockVolumeRepository;
    use crate::domain::container::ContainerState;
    use crate::presentation::tui::app::Screen;
    use crate::presentation::tui::common::resources;
    use crate::presentation::tui::common::test_fixtures::*;
    use crate::presentation::tui::common::AppAction;
    use chrono::Utc;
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

    #[tokio::test]
    async fn test_handle_main_menu_select_loads_each_screen() {
        let mut container_repo = MockContainerRepository::new();
        container_repo.expect_get_all().returning(|| {
            Ok(vec![crate::domain::container::Container::new(
                crate::domain::container::ContainerId::new("abc123").unwrap(),
                "web",
                "nginx:latest",
                ContainerState::Running,
                "Up",
                Utc::now(),
            )])
        });
        expect_empty_stats_subscription(&mut container_repo, 1);
        let mut volume_repo = MockVolumeRepository::new();
        volume_repo.expect_get_all().returning(|| {
            Ok(vec![crate::domain::volume::Volume::new(
                crate::domain::volume::VolumeId::new("vol1").unwrap(),
                "db-data",
                "local",
                "/tmp".to_string(),
            )])
        });
        let mut image_repo = MockImageRepository::new();
        image_repo
            .expect_get_all()
            .returning(|| Ok(vec![make_image()]));
        let mut stack_repo = MockStackRepository::new();
        stack_repo
            .expect_get_all()
            .returning(|| Ok(vec![make_stack(1)]));
        let mut network_repo = MockNetworkRepository::new();
        network_repo.expect_get_all().returning(|| {
            Ok(vec![crate::domain::network::Network::new(
                crate::domain::network::NetworkId::new("net1").unwrap(),
                "app-net",
                "bridge",
                crate::domain::network::NetworkScope::Local,
            )])
        });

        let mut app = build_app(
            container_repo,
            volume_repo,
            image_repo,
            stack_repo,
            network_repo,
        );

        app.menu_state.select(Some(0));
        app.handle_main_menu_action(AppAction::Select).await;
        assert_eq!(app.screen, Screen::ContainerList);
        assert_eq!(app.container_presenter.items.len(), 1);

        app.screen = Screen::MainMenu;
        app.menu_state.select(Some(1));
        app.handle_main_menu_action(AppAction::Select).await;
        assert_eq!(app.screen, Screen::VolumeList);
        assert_eq!(app.volume_presenter.items.len(), 1);

        app.screen = Screen::MainMenu;
        app.menu_state.select(Some(2));
        app.handle_main_menu_action(AppAction::Select).await;
        assert_eq!(app.screen, Screen::ImageList);
        assert_eq!(app.image_presenter.items.len(), 1);

        app.screen = Screen::MainMenu;
        app.menu_state.select(Some(3));
        app.handle_main_menu_action(AppAction::Select).await;
        assert_eq!(app.screen, Screen::StackList);
        assert_eq!(app.stack_presenter.items.len(), 1);

        app.screen = Screen::MainMenu;
        app.menu_state.select(Some(4));
        app.handle_main_menu_action(AppAction::Select).await;
        assert_eq!(app.screen, Screen::NetworkList);
        assert_eq!(app.network_presenter.items.len(), 1);
    }

    #[tokio::test]
    async fn test_handle_main_menu_navigation_and_quit() {
        let mut app = empty_app();

        app.handle_main_menu_action(AppAction::NavigateUp).await;
        assert_eq!(
            app.menu_state.selected(),
            Some(resources::MAIN_MENU_ITEMS.len() - 1)
        );

        app.handle_main_menu_action(AppAction::NavigateDown).await;
        assert_eq!(app.menu_state.selected(), Some(0));

        app.handle_action(AppAction::Quit).await;
        assert!(app.should_quit);
    }
}
