use crate::presentation::tui::app::{App, Screen};
use crossterm::event::KeyCode;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FilterState {
    value: String,
    active: bool,
}

impl FilterState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn value(&self) -> &str {
        &self.value
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    pub fn active_value(&self) -> Option<&str> {
        self.active.then_some(self.value())
    }

    pub fn activate(&mut self) {
        self.active = true;
    }

    pub fn deactivate(&mut self) {
        self.active = false;
        self.value.clear();
    }

    pub fn stop_input(&mut self) {
        self.active = false;
    }

    pub fn push_char(&mut self, c: char) {
        self.value.push(c);
    }

    pub fn push_str(&mut self, text: &str) {
        self.value.push_str(text);
    }

    pub fn pop_char(&mut self) {
        self.value.pop();
    }

    /// Clears the typed value without deactivating the filter.
    pub fn clear_value(&mut self) {
        self.value.clear();
    }
}

impl App {
    pub(crate) fn is_filter_active(&self) -> bool {
        match self.screen {
            Screen::ContainerList => self.container_presenter.is_filter_active(),
            Screen::VolumeList => self.volume_presenter.is_filter_active(),
            Screen::ImageList => self.image_presenter.is_filter_active(),
            Screen::NetworkList => self.network_presenter.is_filter_active(),
            Screen::StackList => self.stack_presenter.is_filter_active(),
            Screen::StackContainers => self.stack_presenter.containers.is_filter_active(),
            Screen::ContainerLogs => self.container_presenter.is_log_search_active(),
            Screen::ContainerExplorer => self.container_explorer.is_filter_active(),
            _ => false,
        }
    }

    /// Returns true if the key was consumed by the filter input.
    pub fn handle_filter_key(&mut self, code: KeyCode) -> bool {
        match code {
            KeyCode::Esc => {
                match self.screen {
                    Screen::ContainerList => self.container_presenter.deactivate_filter(),
                    Screen::VolumeList => self.volume_presenter.deactivate_filter(),
                    Screen::ImageList => self.image_presenter.deactivate_filter(),
                    Screen::NetworkList => self.network_presenter.deactivate_filter(),
                    Screen::StackList => self.stack_presenter.deactivate_filter(),
                    Screen::StackContainers => self.stack_presenter.containers.deactivate_filter(),
                    Screen::ContainerLogs => self.container_presenter.deactivate_log_search(),
                    Screen::ContainerExplorer => self.container_explorer.deactivate_filter(),
                    _ => {}
                }
                true
            }
            KeyCode::Backspace => {
                match self.screen {
                    Screen::ContainerList => self.container_presenter.pop_filter_char(),
                    Screen::VolumeList => self.volume_presenter.pop_filter_char(),
                    Screen::ImageList => self.image_presenter.pop_filter_char(),
                    Screen::NetworkList => self.network_presenter.pop_filter_char(),
                    Screen::StackList => self.stack_presenter.pop_filter_char(),
                    Screen::StackContainers => self.stack_presenter.containers.pop_filter_char(),
                    Screen::ContainerLogs => self.container_presenter.pop_log_search_char(),
                    Screen::ContainerExplorer => self.container_explorer.pop_filter_char(),
                    _ => {}
                }
                true
            }
            KeyCode::Char(c) => {
                match self.screen {
                    Screen::ContainerList => self.container_presenter.push_filter_char(c),
                    Screen::VolumeList => self.volume_presenter.push_filter_char(c),
                    Screen::ImageList => self.image_presenter.push_filter_char(c),
                    Screen::NetworkList => self.network_presenter.push_filter_char(c),
                    Screen::StackList => self.stack_presenter.push_filter_char(c),
                    Screen::StackContainers => self.stack_presenter.containers.push_filter_char(c),
                    Screen::ContainerLogs => self.container_presenter.push_log_search_char(c),
                    Screen::ContainerExplorer => self.container_explorer.push_filter_char(c),
                    _ => {}
                }
                true
            }
            _ => false,
        }
    }

    /// Mutable access to the filter/search input active on the current screen.
    pub(crate) fn active_filter_mut(&mut self) -> Option<&mut FilterState> {
        match self.screen {
            Screen::ContainerList => Some(&mut self.container_presenter.filter),
            Screen::VolumeList => Some(&mut self.volume_presenter.filter),
            Screen::ImageList => Some(&mut self.image_presenter.filter),
            Screen::NetworkList => Some(&mut self.network_presenter.filter),
            Screen::StackList => Some(&mut self.stack_presenter.filter),
            Screen::StackContainers => Some(&mut self.stack_presenter.containers.filter),
            Screen::ContainerLogs => Some(&mut self.container_presenter.log_search),
            Screen::ContainerExplorer => Some(&mut self.container_explorer.filter),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::FilterState;
    use crate::presentation::tui::app::Screen;
    use crate::presentation::tui::common::test_fixtures::*;
    use crossterm::event::KeyCode;

    #[test]
    fn test_active_value_only_when_filter_is_active() {
        let mut filter = FilterState::new();
        filter.push_char('a');
        assert_eq!(filter.active_value(), None);

        filter.activate();
        assert_eq!(filter.active_value(), Some("a"));
    }

    #[test]
    fn test_push_str_and_clear_value_keep_active_state() {
        let mut filter = FilterState::new();
        filter.activate();
        filter.push_char('a');
        filter.push_str("bc");
        assert_eq!(filter.value(), "abc");

        filter.clear_value();
        assert!(filter.value().is_empty());
        assert!(filter.is_active());
    }

    #[test]
    fn test_deactivate_clears_value() {
        let mut filter = FilterState::new();
        filter.activate();
        filter.push_char('a');
        filter.push_char('b');

        filter.deactivate();

        assert!(!filter.is_active());
        assert!(filter.value().is_empty());
    }

    #[tokio::test]
    async fn test_filter_input_consumes_letter_action_keys() {
        let mut app = empty_app();

        app.screen = Screen::ContainerList;
        app.container_presenter.activate_filter();
        for c in [
            's', 'd', 'o', 'r', 'p', 'e', 'l', 'A', 'X', 'R', 'S', 'D', 'P', 'c',
        ] {
            assert!(app.handle_filter_key(KeyCode::Char(c)), "char {c}");
        }
        assert_eq!(app.container_presenter.filter.value(), "sdorpelAXRSDPc");
        assert_eq!(app.screen, Screen::ContainerList);
        assert!(app.confirm_dialog.is_none());
        assert!(app.exec_shell_dialog.is_none());
        assert!(app.add_dialog.is_none());

        app.screen = Screen::StackList;
        app.stack_presenter.activate_filter();
        assert!(app.handle_filter_key(KeyCode::Char('s')));
        assert_eq!(app.stack_presenter.filter.value(), "s");
        assert_eq!(app.screen, Screen::StackList);
    }
}
