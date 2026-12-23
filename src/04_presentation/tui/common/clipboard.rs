use super::{map_key_to_action, resources, AppAction, PopupMessage};
use crate::presentation::tui::app::App;
use crossterm::event::KeyEvent;
use std::sync::{Mutex, OnceLock};

/// The clipboard handle is kept alive for the whole process (statics are
/// never dropped): dropping an `arboard::Clipboard` right after `set_text`
/// makes arboard print a warning to stderr — the terminal in a TUI — in
/// debug builds, and releases the X11 selection so the copied text can be
/// lost when no clipboard manager is running.
fn clipboard() -> Result<&'static Mutex<arboard::Clipboard>, String> {
    static CLIPBOARD: OnceLock<Result<Mutex<arboard::Clipboard>, String>> = OnceLock::new();
    CLIPBOARD
        .get_or_init(|| {
            arboard::Clipboard::new()
                .map(Mutex::new)
                .map_err(|e| e.to_string())
        })
        .as_ref()
        .map_err(|e| e.clone())
}

pub fn copy_text(text: &str) -> Result<(), String> {
    clipboard()?
        .lock()
        .map_err(|e| e.to_string())?
        .set_text(text.to_string())
        .map_err(|e| e.to_string())
}

pub fn read_text() -> Result<String, String> {
    clipboard()?
        .lock()
        .map_err(|e| e.to_string())?
        .get_text()
        .map_err(|e| e.to_string())
}

impl App {
    /// Copies `text` to the system clipboard and reports the outcome as a
    /// popup (success, or clipboard error e.g. headless session).
    pub(crate) fn copy_to_clipboard(&mut self, text: &str) {
        match copy_text(text) {
            Ok(()) => {
                self.popup_message = Some(PopupMessage::Info(
                    resources::clipboard_copy_success_message(),
                ))
            }
            Err(e) => {
                self.popup_message = Some(PopupMessage::Error(
                    resources::clipboard_copy_error_message(&e),
                ))
            }
        }
    }

    /// Copies a field value in input mode; only failures raise a popup (a
    /// success popup would swallow the next keypress of the open input).
    fn copy_input_value(&mut self, value: &str) {
        if let Err(e) = copy_text(value) {
            self.popup_message = Some(PopupMessage::Error(
                resources::clipboard_copy_error_message(&e),
            ));
        }
    }

    /// Handles the clipboard shortcuts (Ctrl+Shift+C/X/V) while a text input
    /// is active (add dialog, filter or log search): copy / cut (copy + clear)
    /// / paste (append at the end) the focused field. Returns true when the
    /// key was consumed by an input; plain letters are left to the regular
    /// input handlers so `y`/`x`/`p` stay typeable.
    pub fn handle_input_clipboard_key(&mut self, key: KeyEvent) -> bool {
        let action = match map_key_to_action(key) {
            Some(action @ (AppAction::Copy | AppAction::Cut | AppAction::Paste)) => action,
            _ => return false,
        };
        // An open popup (e.g. a clipboard error) is dismissed by the next
        // mapped key before any clipboard shortcut acts on the input again.
        if self.popup_message.is_some() {
            return false;
        }
        if self.add_dialog.is_some() {
            if self.is_add_dialog_submitting() {
                return true;
            }
            let dialog = self.add_dialog.as_ref().unwrap();
            let value = dialog.state.values()[dialog.state.focused_index()].to_string();
            match action {
                AppAction::Copy => self.copy_input_value(&value),
                AppAction::Cut => {
                    self.copy_input_value(&value);
                    self.add_dialog
                        .as_mut()
                        .unwrap()
                        .state
                        .focused_mut()
                        .clear();
                }
                AppAction::Paste => match read_text() {
                    Ok(text) => self
                        .add_dialog
                        .as_mut()
                        .unwrap()
                        .state
                        .focused_mut()
                        .push_str(&text),
                    Err(e) => {
                        self.popup_message = Some(PopupMessage::Error(
                            resources::clipboard_paste_error_message(&e),
                        ))
                    }
                },
                _ => {}
            }
            return true;
        }
        if self.is_filter_active() {
            let value = self
                .active_filter_mut()
                .map(|filter| filter.value().to_string())
                .unwrap_or_default();
            match action {
                AppAction::Copy => self.copy_input_value(&value),
                AppAction::Cut => {
                    self.copy_input_value(&value);
                    if let Some(filter) = self.active_filter_mut() {
                        filter.clear_value();
                    }
                }
                AppAction::Paste => match read_text() {
                    Ok(text) => {
                        if let Some(filter) = self.active_filter_mut() {
                            filter.push_str(&text);
                        }
                    }
                    Err(e) => {
                        self.popup_message = Some(PopupMessage::Error(
                            resources::clipboard_paste_error_message(&e),
                        ))
                    }
                },
                _ => {}
            }
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::presentation::tui::app::Screen;
    use crate::presentation::tui::common::test_fixtures::*;
    use crossterm::event::KeyCode;

    #[test]
    fn test_clipboard_handle_is_reused_across_calls() {
        let first = clipboard();
        let second = clipboard();
        assert_eq!(
            first.is_ok(),
            second.is_ok(),
            "clipboard availability must be stable across calls"
        );
        if let (Ok(a), Ok(b)) = (first, second) {
            assert!(std::ptr::eq(a, b), "the same static handle must be reused");
        }
    }

    #[test]
    fn test_copy_and_read_text_fail_gracefully_without_display() {
        // Headless CI has no clipboard backend: calls must return Err, not panic.
        let _ = copy_text("hello");
        let _ = read_text();
    }

    #[tokio::test]
    async fn test_input_clipboard_shortcuts_in_add_dialog() {
        use crossterm::event::{KeyEvent, KeyModifiers};
        let ctrl_shift = KeyModifiers::CONTROL | KeyModifiers::SHIFT;
        let mut app = empty_app();
        app.screen = Screen::ImageList;
        app.handle_action(AppAction::Add).await;
        assert!(app.add_dialog.is_some());
        assert!(app.handle_add_dialog_key(KeyCode::Char('n')));
        assert!(app.handle_add_dialog_key(KeyCode::Char('g')));
        // Ctrl+Shift+X cuts the focused field
        assert!(app.handle_input_clipboard_key(KeyEvent::new(KeyCode::Char('x'), ctrl_shift)));
        assert!(app.add_dialog.as_ref().unwrap().state.values()[0].is_empty());
        // Plain letters still type normally
        assert!(!app
            .handle_input_clipboard_key(KeyEvent::new(KeyCode::Char('y'), KeyModifiers::empty())));
        assert!(app.handle_add_dialog_key(KeyCode::Char('y')));
        assert_eq!(app.add_dialog.as_ref().unwrap().state.values()[0], "y");
    }

    #[test]
    fn test_input_clipboard_shortcuts_consumed_only_in_text_inputs() {
        use crossterm::event::{KeyEvent, KeyModifiers};
        let ctrl_shift = KeyModifiers::CONTROL | KeyModifiers::SHIFT;
        let mut app = empty_app();
        // No text input active: the shortcut is not consumed here
        assert!(!app.handle_input_clipboard_key(KeyEvent::new(KeyCode::Char('c'), ctrl_shift)));

        app.screen = Screen::ContainerList;
        app.container_presenter
            .set_containers(vec![make_container_dto()]);
        app.container_presenter.activate_filter();
        app.container_presenter.push_filter_char('a');
        // Plain letters are not clipboard keys: `y`/`x`/`p` stay typeable
        assert!(!app
            .handle_input_clipboard_key(KeyEvent::new(KeyCode::Char('x'), KeyModifiers::empty())));
        // Ctrl+Shift+C copies the filter value (popup only on clipboard error)
        assert!(app.handle_input_clipboard_key(KeyEvent::new(KeyCode::Char('c'), ctrl_shift)));
        // While a popup is open (e.g. clipboard error in headless), the shortcut
        // is not consumed: the popup is dismissed by the next mapped key first
        if app.popup_message.is_some() {
            assert!(!app.handle_input_clipboard_key(KeyEvent::new(KeyCode::Char('x'), ctrl_shift)));
            app.popup_message = None;
        }
        // Ctrl+Shift+X cuts: the value is cleared, the filter stays active
        assert!(app.handle_input_clipboard_key(KeyEvent::new(KeyCode::Char('x'), ctrl_shift)));
        assert!(app.container_presenter.filter.value().is_empty());
        assert!(app.container_presenter.is_filter_active());
        app.popup_message = None;
        // Ctrl+Shift+V pastes (may fail headless -> error popup, still consumed)
        assert!(app.handle_input_clipboard_key(KeyEvent::new(KeyCode::Char('v'), ctrl_shift)));
    }
}
