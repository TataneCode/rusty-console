use super::{resources, theme::Theme};
use crate::presentation::tui::app::{App, Screen};
use ratatui::{layout::Rect, widgets::Paragraph, Frame};

pub const BREADCRUMB_BAR_HEIGHT: u16 = 3;
const BREADCRUMB_HORIZONTAL_CHROME: u16 = 4;

pub fn breadcrumb_text(segments: &[&str]) -> String {
    segments.join(resources::BREADCRUMB_SEPARATOR)
}

/// Builds the breadcrumb text fitted to `max_chars` display width: the
/// current (last) segment is preserved; leading segments are dropped first,
/// and the last segment is cut from the left only when it alone overflows.
pub fn fit_breadcrumb_text(segments: &[&str], max_chars: usize) -> String {
    let full = breadcrumb_text(segments);
    if full.chars().count() <= max_chars {
        return full;
    }

    for start in 1..segments.len() {
        let tail = breadcrumb_text(&segments[start..]);
        if tail.chars().count() <= max_chars {
            return format!("{}{}", resources::TRUNCATION_MARKER, tail);
        }
    }

    let marker_len = resources::TRUNCATION_MARKER.chars().count();
    if max_chars <= marker_len {
        return resources::TRUNCATION_MARKER
            .chars()
            .take(max_chars)
            .collect();
    }
    let visible = max_chars - marker_len;
    let last = segments.last().map_or(String::new(), ToString::to_string);
    let skipped = last.chars().count().saturating_sub(visible);
    let tail: String = last.chars().skip(skipped).collect();
    format!("{}{}", resources::TRUNCATION_MARKER, tail)
}

pub fn render_breadcrumb(frame: &mut Frame, area: Rect, segments: &[&str]) {
    let max_chars = area
        .width
        .saturating_sub(BREADCRUMB_HORIZONTAL_CHROME)
        .saturating_sub(1) as usize;
    let text = fit_breadcrumb_text(segments, max_chars);

    let breadcrumb = Paragraph::new(text)
        .style(Theme::title_style())
        .block(Theme::section_block(None));
    frame.render_widget(breadcrumb, area);
}

impl App {
    pub(crate) fn breadcrumb_segments(&self) -> Vec<String> {
        let mut segments = vec![resources::APP_TITLE.to_string()];
        match self.screen {
            Screen::MainMenu => return segments,
            Screen::ContainerList => segments.push(resources::CONTAINER_TITLE.to_string()),
            Screen::ContainerLogs => {
                segments.push(resources::CONTAINER_TITLE.to_string());
                let name = self
                    .container_presenter
                    .logs
                    .as_ref()
                    .map(|logs| logs.container_name.clone())
                    .or_else(|| {
                        self.container_presenter
                            .selected_container
                            .as_ref()
                            .map(|container| container.name.clone())
                    });
                if let Some(name) = name {
                    segments.push(format!("{name} {}", resources::BREADCRUMB_LOGS_LABEL));
                }
            }
            Screen::ContainerDetails => {
                segments.push(resources::CONTAINER_TITLE.to_string());
                if let Some(container) = &self.container_presenter.selected_container {
                    segments.push(format!(
                        "{} {}",
                        container.name,
                        resources::BREADCRUMB_DETAILS_LABEL
                    ));
                }
            }
            Screen::ContainerExplorer => {
                segments.push(resources::CONTAINER_TITLE.to_string());
                let name = if self.container_explorer.container_name.is_empty() {
                    self.container_presenter
                        .selected_container
                        .as_ref()
                        .map(|container| container.name.clone())
                } else {
                    Some(self.container_explorer.container_name.clone())
                };
                if let Some(name) = name {
                    segments.push(format!(
                        "{} {} {}",
                        name,
                        resources::BREADCRUMB_FILES_LABEL,
                        self.container_explorer.current_path()
                    ));
                }
            }
            Screen::VolumeList => segments.push(resources::VOLUME_TITLE.to_string()),
            Screen::VolumeDetails => {
                segments.push(resources::VOLUME_TITLE.to_string());
                if let Some(volume) = &self.volume_presenter.selected_volume {
                    segments.push(format!(
                        "{} {}",
                        volume.name,
                        resources::BREADCRUMB_DETAILS_LABEL
                    ));
                }
            }
            Screen::ImageList => segments.push(resources::IMAGE_TITLE.to_string()),
            Screen::ImageDetails => {
                segments.push(resources::IMAGE_TITLE.to_string());
                if let Some(image) = &self.image_presenter.selected_image {
                    segments.push(format!(
                        "{} {}",
                        image.full_name,
                        resources::BREADCRUMB_DETAILS_LABEL
                    ));
                }
            }
            Screen::NetworkList => segments.push(resources::NETWORK_TITLE.to_string()),
            Screen::NetworkDetails => {
                segments.push(resources::NETWORK_TITLE.to_string());
                if let Some(network) = &self.network_presenter.selected_network {
                    segments.push(format!(
                        "{} {}",
                        network.name,
                        resources::BREADCRUMB_DETAILS_LABEL
                    ));
                }
            }
            Screen::StackList => segments.push(resources::STACK_TITLE.to_string()),
            Screen::StackContainers => {
                segments.push(resources::STACK_TITLE.to_string());
                if let Some(stack) = self.stack_presenter.selected_stack() {
                    segments.push(format!(
                        "{} {}",
                        stack.name,
                        resources::BREADCRUMB_CONTAINERS_LABEL
                    ));
                }
            }
        }
        segments
    }
}

#[cfg(test)]
mod tests {
    use super::{breadcrumb_text, fit_breadcrumb_text, render_breadcrumb, BREADCRUMB_BAR_HEIGHT};
    use crate::presentation::tui::app::Screen;
    use crate::presentation::tui::common::resources;
    use crate::presentation::tui::common::test_fixtures::*;
    use crate::presentation::tui::common::widgets::MAIN_MENU_TITLE_HEIGHT;
    use ratatui::{backend::TestBackend, buffer::Buffer, Terminal};

    fn buffer_text(buffer: &Buffer) -> String {
        buffer
            .content
            .iter()
            .map(|cell| cell.symbol())
            .collect::<String>()
    }

    #[test]
    fn test_breadcrumb_text_joins_segments_with_separator() {
        assert_eq!(
            breadcrumb_text(&[resources::APP_TITLE, "Containers", "web logs"]),
            format!(
                "{}{}Containers{}web logs",
                resources::APP_TITLE,
                resources::BREADCRUMB_SEPARATOR,
                resources::BREADCRUMB_SEPARATOR
            )
        );
    }

    #[test]
    fn test_breadcrumb_text_single_segment_has_no_separator() {
        assert_eq!(
            breadcrumb_text(&[resources::APP_TITLE]),
            resources::APP_TITLE
        );
    }

    #[test]
    fn test_render_breadcrumb_displays_full_path() {
        let backend = TestBackend::new(80, 20);
        let mut terminal = Terminal::new(backend).unwrap();

        terminal
            .draw(|frame| {
                render_breadcrumb(
                    frame,
                    frame.area(),
                    &[resources::APP_TITLE, "Containers", "web logs"],
                )
            })
            .unwrap();

        let text = buffer_text(terminal.backend().buffer());
        assert!(text.contains("Rusty - docker manager > Containers > web logs"));
    }

    #[test]
    fn test_fit_breadcrumb_text_returns_full_path_when_it_fits() {
        let segments = [resources::APP_TITLE, "Containers", "web logs"];
        assert_eq!(
            fit_breadcrumb_text(&segments, 80),
            breadcrumb_text(&segments)
        );
    }

    #[test]
    fn test_fit_breadcrumb_text_drops_leading_segments_first() {
        let segments = [
            resources::APP_TITLE,
            "Containers",
            "my-extremely-long-container-name",
        ];
        assert_eq!(
            fit_breadcrumb_text(&segments, 50),
            "...Containers > my-extremely-long-container-name"
        );
    }

    #[test]
    fn test_fit_breadcrumb_text_cuts_last_segment_from_the_left() {
        let segments = [resources::APP_TITLE, "0123456789abcdefghij"];
        assert_eq!(fit_breadcrumb_text(&segments, 10), "...defghij");
    }

    #[test]
    fn test_render_breadcrumb_truncates_long_paths() {
        let backend = TestBackend::new(30, 20);
        let mut terminal = Terminal::new(backend).unwrap();
        let long_name = "a-very-long-container-name-that-exceeds-width";

        terminal
            .draw(|frame| {
                render_breadcrumb(
                    frame,
                    frame.area(),
                    &[resources::APP_TITLE, "Containers", long_name],
                )
            })
            .unwrap();

        let text = buffer_text(terminal.backend().buffer());
        assert!(text.contains(resources::TRUNCATION_MARKER));
        assert!(!text.contains(long_name));
        // The current segment stays readable, only its left side is cut.
        assert!(text.contains("exceeds-width"));
    }

    #[test]
    fn test_breadcrumb_bar_height_matches_menu_title_height() {
        assert_eq!(BREADCRUMB_BAR_HEIGHT, MAIN_MENU_TITLE_HEIGHT);
    }

    #[test]
    fn test_main_menu_renders_title_without_breadcrumb_path() {
        let mut app = empty_app();
        let rendered = render_app(&mut app);
        assert!(rendered.contains(resources::APP_TITLE));
        assert!(!rendered.contains(&format!(
            "{}{}",
            resources::APP_TITLE,
            resources::BREADCRUMB_SEPARATOR
        )));
    }

    #[test]
    fn test_breadcrumb_on_every_non_menu_screen() {
        let mut app = empty_app();
        let container = make_container_dto();
        let volume = make_volume_dto(false, true);
        let image = make_image_dto(true);
        let stack = make_stack_dto(vec![make_stack_container(false, true)]);

        app.container_presenter.set_details(container.clone());
        app.container_presenter
            .set_logs(crate::application::container::ContainerLogsDto {
                container_id: container.id.clone(),
                container_name: container.name.clone(),
                lines: vec![],
            });
        app.volume_presenter.set_details(volume);
        app.image_presenter.set_details(image);
        app.stack_presenter.set_stacks(vec![stack]);
        app.stack_presenter
            .set_stack_containers(vec![make_stack_container(false, true)]);

        app.screen = Screen::ContainerList;
        assert!(render_app(&mut app).contains("Rusty - docker manager > Containers"));
        app.screen = Screen::ContainerLogs;
        assert!(render_app(&mut app).contains("Rusty - docker manager > Containers > web logs"));
        app.screen = Screen::ContainerDetails;
        assert!(render_app(&mut app).contains("Rusty - docker manager > Containers > web details"));
        app.screen = Screen::VolumeList;
        assert!(render_app(&mut app).contains("Rusty - docker manager > Volumes"));
        app.screen = Screen::VolumeDetails;
        assert!(render_app(&mut app).contains("Rusty - docker manager > Volumes > db-data details"));
        app.screen = Screen::ImageList;
        assert!(render_app(&mut app).contains("Rusty - docker manager > Images"));
        app.screen = Screen::ImageDetails;
        assert!(
            render_app(&mut app).contains("Rusty - docker manager > Images > nginx:latest details")
        );
        app.screen = Screen::NetworkList;
        assert!(render_app(&mut app).contains("Rusty - docker manager > Networks"));
        app.network_presenter.set_details(make_network_dto(true, 2));
        app.screen = Screen::NetworkDetails;
        assert!(render_app(&mut app).contains("Rusty - docker manager > Networks > bridge details"));
        app.screen = Screen::StackList;
        assert!(render_app(&mut app).contains("Rusty - docker manager > Stacks"));
        app.screen = Screen::StackContainers;
        assert!(render_app(&mut app)
            .contains("Rusty - docker manager > Stacks > compose-app containers"));
    }
}
