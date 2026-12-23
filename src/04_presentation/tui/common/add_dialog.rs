//! Add dialog routing: image/container creation dialog handlers and the
//! image pull + create workflow they trigger.

use crate::application::container::{parse_port_mappings, CreateContainerRequest};
use crate::presentation::tui::app::{AddDialog, AddDialogKind, App, PendingImagePull, Screen};
use crate::presentation::tui::common::{
    render_input_dialog, resources, AppAction, InputDialogBusy, InputDialogState, InputField,
    PopupMessage,
};
use crossterm::event::KeyCode;
use ratatui::Frame;

impl App {
    pub fn is_add_dialog_submitting(&self) -> bool {
        self.pending_create_after_pull.is_some() || self.pending_image_pull.is_some()
    }
    pub fn handle_add_dialog_key(&mut self, code: KeyCode) -> bool {
        if self.add_dialog.is_none() {
            return false;
        }
        if self.is_add_dialog_submitting() {
            return true;
        }
        let dialog = self.add_dialog.as_mut().unwrap();
        match code {
            KeyCode::Tab => dialog.state.focus_next(),
            KeyCode::BackTab => dialog.state.focus_previous(),
            KeyCode::Backspace => dialog.state.focused_mut().pop_char(),
            KeyCode::Char(c) => dialog.state.focused_mut().push_char(c),
            _ => return false,
        }
        true
    }
    pub(crate) async fn handle_add_dialog_action(&mut self, action: AppAction) {
        if self.is_add_dialog_submitting() {
            return;
        }
        match action {
            AppAction::Back => self.add_dialog = None,
            AppAction::NavigateUp => {
                if let Some(dialog) = self.add_dialog.as_mut() {
                    dialog.state.focus_previous();
                }
            }
            AppAction::NavigateDown => {
                if let Some(dialog) = self.add_dialog.as_mut() {
                    dialog.state.focus_next();
                }
            }
            AppAction::Select => self.confirm_add_dialog().await,
            _ => {}
        }
    }
    async fn confirm_add_dialog(&mut self) {
        let Some(dialog) = self.add_dialog.as_ref() else {
            return;
        };
        match dialog.kind {
            AddDialogKind::Image => {
                let image_ref = normalize_image_ref(dialog.state.values()[0]);
                if image_ref.is_empty() {
                    self.popup_message = Some(PopupMessage::Error(
                        resources::add_image_missing_message().to_string(),
                    ));
                    return;
                }
                self.start_image_pull(vec![image_ref]).await;
            }
            AddDialogKind::Container => {
                let values = dialog.state.values();
                let name = values[0].trim().to_string();
                let image = normalize_image_ref(values[1]);
                if name.is_empty() || image.is_empty() {
                    self.popup_message = Some(PopupMessage::Error(
                        resources::add_container_missing_fields_message().to_string(),
                    ));
                    return;
                }
                let port_mappings = match parse_port_mappings(values[2]) {
                    Ok(mappings) => mappings,
                    Err(e) => {
                        self.popup_message = Some(PopupMessage::Error(e.to_string()));
                        return;
                    }
                };
                self.start_container_pull_then_create(CreateContainerRequest::new(
                    &name,
                    &image,
                    &port_mappings,
                ))
                .await;
            }
        }
    }
    pub(crate) fn open_add_dialog(&mut self) {
        if self.is_add_dialog_submitting() {
            return;
        }
        let kind = match self.screen {
            Screen::ImageList | Screen::ImageDetails => AddDialogKind::Image,
            Screen::ContainerList | Screen::StackContainers => AddDialogKind::Container,
            _ => return,
        };
        let field_count = match kind {
            AddDialogKind::Image => 1,
            AddDialogKind::Container => 3,
        };
        self.add_dialog = Some(AddDialog {
            kind,
            state: InputDialogState::new(field_count),
        });
    }
    pub(crate) async fn start_image_pull(&mut self, image_refs: Vec<String>) {
        if self.pending_image_pull.is_some() {
            return;
        }
        self.image_presenter.set_loading(true);
        match self.image_actions.pull_images(&image_refs).await {
            Ok(subscription) => {
                self.image_presenter.clear_pull_progress();
                self.pending_image_pull = Some(PendingImagePull { subscription });
            }
            Err(e) => {
                self.image_presenter.set_loading(false);
                self.popup_message = Some(PopupMessage::Error(e.to_string()));
            }
        }
    }
    async fn start_container_pull_then_create(&mut self, request: CreateContainerRequest) {
        self.pending_create_after_pull = Some(request);
        self.set_container_list_loading(true);
        self.start_image_pull_for_create().await;
    }
    async fn start_image_pull_for_create(&mut self) {
        if self.pending_image_pull.is_some() {
            return;
        }
        let Some(request) = self.pending_create_after_pull.clone() else {
            return;
        };
        let image_ref = normalize_image_ref(&request.image);
        self.image_presenter.set_loading(true);
        match self.image_actions.pull_images(&[image_ref]).await {
            Ok(subscription) => {
                self.image_presenter.clear_pull_progress();
                self.pending_image_pull = Some(PendingImagePull { subscription });
            }
            Err(e) => {
                self.pending_create_after_pull = None;
                self.set_container_list_loading(false);
                self.image_presenter.set_loading(false);
                self.popup_message = Some(PopupMessage::Error(e.to_string()));
            }
        }
    }
}

impl App {
    pub(crate) fn render_add_dialog_overlay(&mut self, frame: &mut Frame, spinner_char: &str) {
        if let Some(dialog) = self.add_dialog.as_ref() {
            let focused = dialog.state.focused_index();
            let values = dialog.state.values();
            let mut fields: Vec<InputField<'_>> = Vec::new();
            match dialog.kind {
                AddDialogKind::Image => fields.push(InputField {
                    label: resources::ADD_IMAGE_FIELD_LABEL,
                    value: values[0],
                    focused: focused == 0,
                }),
                AddDialogKind::Container => {
                    fields.push(InputField {
                        label: resources::ADD_CONTAINER_NAME_LABEL,
                        value: values[0],
                        focused: focused == 0,
                    });
                    fields.push(InputField {
                        label: resources::ADD_CONTAINER_IMAGE_LABEL,
                        value: values[1],
                        focused: focused == 1,
                    });
                    fields.push(InputField {
                        label: resources::ADD_CONTAINER_PORTS_LABEL,
                        value: values[2],
                        focused: focused == 2,
                    });
                }
            }
            let (title, help) = match dialog.kind {
                AddDialogKind::Image => (
                    resources::ADD_IMAGE_DIALOG_TITLE,
                    resources::ADD_IMAGE_DIALOG_HELP,
                ),
                AddDialogKind::Container => (
                    resources::ADD_CONTAINER_DIALOG_TITLE,
                    resources::ADD_CONTAINER_DIALOG_HELP,
                ),
            };
            let busy = if self.is_add_dialog_submitting() {
                match dialog.kind {
                    AddDialogKind::Container => Some(InputDialogBusy {
                        spinner_char,
                        message: resources::ADD_CONTAINER_CREATING_HELP,
                        progress: None,
                    }),
                    AddDialogKind::Image => Some(InputDialogBusy {
                        spinner_char,
                        message: resources::ADD_IMAGE_PULLING_HELP,
                        progress: self.image_presenter.pull_progress.as_ref(),
                    }),
                }
            } else {
                None
            };
            render_input_dialog(
                frame,
                title,
                &fields,
                help,
                resources::INPUT_DIALOG_WIDTH_PERCENT,
                busy,
            );
        }
    }
}

pub(crate) fn normalize_image_ref(input: &str) -> String {
    let trimmed = input.trim();
    if trimmed.is_empty() || trimmed.contains(':') {
        trimmed.to_string()
    } else {
        format!("{trimmed}:latest")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::container::traits::MockContainerRepository;
    use crate::application::image::traits::MockImageRepository;
    use crate::application::image::{ImagePullOutcome, ImagePullProgress, ImagePullSubscription};
    use crate::application::network::traits::MockNetworkRepository;
    use crate::application::stack::traits::MockStackRepository;
    use crate::application::volume::traits::MockVolumeRepository;
    use crate::domain::container::ContainerState;
    use crate::presentation::tui::common::test_fixtures::*;
    use chrono::Utc;
    #[tokio::test]
    async fn test_add_container_dialog_refreshes_stack_containers_after_create() {
        let mut container_repo = MockContainerRepository::new();
        container_repo
            .expect_create()
            .returning(|_| Ok("abc123".to_string()));
        container_repo.expect_start().returning(|_| Ok(()));
        expect_empty_stats_subscription(&mut container_repo, 1);
        let mut image_repo = MockImageRepository::new();
        image_repo.expect_local_digest().returning(|_| Ok(None));
        image_repo.expect_pull_images().returning(|_| {
            Ok(ImagePullSubscription::completed(Ok(ImagePullOutcome {
                pulled: vec!["nginx:latest".to_string()],
                up_to_date: vec![],
            })))
        });
        let mut stack_repo = MockStackRepository::new();
        stack_repo
            .expect_get_all()
            .returning(|| Ok(vec![make_stack(2)]));
        let mut app = build_app(
            container_repo,
            MockVolumeRepository::new(),
            image_repo,
            stack_repo,
            MockNetworkRepository::new(),
        );
        app.screen = Screen::StackContainers;
        app.stack_presenter
            .set_stacks(vec![make_stack_dto(vec![make_stack_container(
                false, true,
            )])]);
        app.handle_stack_containers_action(AppAction::Add).await;
        fill_add_dialog(&mut app, &["web", "nginx", ""]);
        app.handle_add_dialog_action(AppAction::Select).await;
        assert!(app.add_dialog.is_some());
        assert!(app.stack_presenter.containers.is_loading());
        app.drain_image_pull().await;
        assert!(app.add_dialog.is_none());
        assert!(!app.stack_presenter.containers.is_loading());
        assert_eq!(app.stack_presenter.containers.items.len(), 2);
        match &app.popup_message {
            Some(PopupMessage::Info(msg)) => assert!(msg.contains("Container web created")),
            other => panic!("expected info popup, got {other:?}"),
        }
    }

    #[tokio::test]
    async fn test_add_container_dialog_blocks_input_and_actions_while_creating() {
        use crossterm::event::{KeyEvent, KeyModifiers};
        let ctrl_shift = KeyModifiers::CONTROL | KeyModifiers::SHIFT;
        let mut container_repo = MockContainerRepository::new();
        container_repo.expect_get_all().returning(|| Ok(vec![]));
        container_repo
            .expect_create()
            .returning(|_| Ok("abc123".to_string()));
        container_repo.expect_start().returning(|_| Ok(()));
        let mut image_repo = MockImageRepository::new();
        image_repo.expect_local_digest().returning(|_| Ok(None));
        image_repo.expect_pull_images().returning(|_| {
            Ok(ImagePullSubscription::completed(Ok(ImagePullOutcome {
                pulled: vec!["nginx:latest".to_string()],
                up_to_date: vec![],
            })))
        });
        let mut app = build_app(
            container_repo,
            MockVolumeRepository::new(),
            image_repo,
            MockStackRepository::new(),
            MockNetworkRepository::new(),
        );
        app.screen = Screen::ContainerList;
        app.handle_container_list_action(AppAction::Add).await;
        fill_add_dialog(&mut app, &["web", "nginx", "8080:80"]);
        app.handle_add_dialog_action(AppAction::Select).await;
        assert!(app.add_dialog.is_some());
        assert!(app.is_add_dialog_submitting());

        assert!(app.handle_add_dialog_key(KeyCode::Char('x')));
        assert!(app.handle_add_dialog_key(KeyCode::Tab));
        assert!(app.handle_add_dialog_key(KeyCode::Backspace));
        assert!(app.handle_input_clipboard_key(KeyEvent::new(KeyCode::Char('v'), ctrl_shift)));
        assert_eq!(
            app.add_dialog.as_ref().unwrap().state.values(),
            vec!["web", "nginx", "8080:80"]
        );

        app.handle_add_dialog_action(AppAction::Back).await;
        assert!(app.add_dialog.is_some());
        app.handle_action(AppAction::Back).await;
        assert_eq!(app.screen, Screen::ContainerList);
        app.handle_action(AppAction::Select).await;
        assert_eq!(app.screen, Screen::ContainerList);
        assert!(app.container_presenter.selected_container.is_none());

        let rendered = render_app(&mut app);
        assert!(rendered.contains(resources::ADD_CONTAINER_CREATING_HELP));
    }

    #[tokio::test]
    async fn test_add_container_dialog_reports_create_error() {
        let mut container_repo = MockContainerRepository::new();
        container_repo.expect_get_all().returning(|| Ok(vec![]));
        container_repo.expect_create().returning(|_| {
            Err(crate::application::error::AppError::repository(
                "name taken",
            ))
        });
        let mut image_repo = MockImageRepository::new();
        image_repo.expect_local_digest().returning(|_| Ok(None));
        image_repo.expect_pull_images().returning(|_| {
            Ok(ImagePullSubscription::completed(Ok(ImagePullOutcome {
                pulled: vec!["nginx:latest".to_string()],
                up_to_date: vec![],
            })))
        });
        let mut app = build_app(
            container_repo,
            MockVolumeRepository::new(),
            image_repo,
            MockStackRepository::new(),
            MockNetworkRepository::new(),
        );
        app.screen = Screen::ContainerList;
        app.handle_container_list_action(AppAction::Add).await;
        fill_add_dialog(&mut app, &["web", "nginx", ""]);
        app.handle_add_dialog_action(AppAction::Select).await;
        app.drain_image_pull().await;
        assert!(app.pending_create_after_pull.is_none());
        assert!(app.add_dialog.is_some());
        assert_eq!(
            app.add_dialog.as_ref().unwrap().state.values(),
            vec!["web", "nginx", ""]
        );
        match &app.popup_message {
            Some(PopupMessage::Error(msg)) => assert!(msg.contains("name taken")),
            other => panic!("expected error popup, got {other:?}"),
        }
    }

    #[tokio::test]
    async fn test_add_container_dialog_creates_and_starts_container_after_pull() {
        let mut container_repo = MockContainerRepository::new();
        container_repo.expect_get_all().returning(|| {
            Ok(vec![crate::domain::container::Container::new(
                crate::domain::container::ContainerId::new("abc123").unwrap(),
                "web",
                "nginx:latest",
                ContainerState::Stopped,
                "Exited",
                Utc::now(),
            )])
        });
        container_repo
            .expect_create()
            .withf(|request| {
                request.name == "web"
                    && request.image == "nginx:latest"
                    && request.port_mappings.len() == 1
                    && request.port_mappings[0].host_port == 8080
                    && request.port_mappings[0].container_port == 80
            })
            .returning(|_| Ok("abc123".to_string()));
        container_repo
            .expect_start()
            .withf(|id| id == "abc123")
            .returning(|_| Ok(()));
        let mut image_repo = MockImageRepository::new();
        image_repo.expect_local_digest().returning(|_| Ok(None));
        image_repo.expect_pull_images().returning(|refs| {
            assert_eq!(refs, vec!["nginx:latest".to_string()]);
            Ok(ImagePullSubscription::completed(Ok(ImagePullOutcome {
                pulled: vec!["nginx:latest".to_string()],
                up_to_date: vec![],
            })))
        });
        let mut app = build_app(
            container_repo,
            MockVolumeRepository::new(),
            image_repo,
            MockStackRepository::new(),
            MockNetworkRepository::new(),
        );
        app.screen = Screen::ContainerList;
        app.handle_container_list_action(AppAction::Add).await;
        fill_add_dialog(&mut app, &["web", "nginx", "8080:80"]);
        app.handle_add_dialog_action(AppAction::Select).await;
        assert!(app.add_dialog.is_some());
        assert!(app.pending_create_after_pull.is_some());
        assert!(app.pending_image_pull.is_some());
        assert!(app.container_presenter.is_loading());
        app.drain_image_pull().await;
        assert!(app.pending_create_after_pull.is_none());
        assert!(app.add_dialog.is_none());
        assert!(!app.container_presenter.is_loading());
        assert_eq!(app.container_presenter.items.len(), 1);
        match &app.popup_message {
            Some(PopupMessage::Info(msg)) => assert!(msg.contains("Container web created")),
            other => panic!("expected info popup, got {other:?}"),
        }
    }

    #[tokio::test]
    async fn test_add_container_dialog_validates_port_mappings() {
        let mut app = build_app(
            MockContainerRepository::new(),
            MockVolumeRepository::new(),
            MockImageRepository::new(),
            MockStackRepository::new(),
            MockNetworkRepository::new(),
        );
        app.screen = Screen::ContainerList;
        app.handle_container_list_action(AppAction::Add).await;
        fill_add_dialog(&mut app, &["web", "nginx", "8080"]);
        app.handle_add_dialog_action(AppAction::Select).await;
        assert!(app.add_dialog.is_some());
        match &app.popup_message {
            Some(PopupMessage::Error(msg)) => assert!(msg.contains("invalid port mapping")),
            other => panic!("expected error popup, got {other:?}"),
        }
        assert_eq!(
            app.add_dialog.as_ref().unwrap().state.values(),
            vec!["web", "nginx", "8080"]
        );
        assert!(app.pending_create_after_pull.is_none());
    }

    #[tokio::test]
    async fn test_add_container_dialog_validates_required_fields() {
        let mut app = build_app(
            MockContainerRepository::new(),
            MockVolumeRepository::new(),
            MockImageRepository::new(),
            MockStackRepository::new(),
            MockNetworkRepository::new(),
        );
        app.screen = Screen::ContainerList;
        app.handle_container_list_action(AppAction::Add).await;
        fill_add_dialog(&mut app, &["web", ""]);
        app.handle_add_dialog_action(AppAction::Select).await;
        assert!(app.add_dialog.is_some());
        match &app.popup_message {
            Some(PopupMessage::Error(msg)) => assert!(msg.contains("required")),
            other => panic!("expected error popup, got {other:?}"),
        }
        assert_eq!(
            app.add_dialog.as_ref().unwrap().state.values(),
            vec!["web", "", ""]
        );
    }

    #[tokio::test]
    async fn test_add_image_dialog_pull_error_keeps_dialog_open_with_value() {
        let mut image_repo = MockImageRepository::new();
        image_repo.expect_local_digest().returning(|_| Ok(None));
        image_repo.expect_pull_images().returning(|_| {
            Ok(ImagePullSubscription::completed(Err(
                crate::application::error::AppError::repository("registry unreachable"),
            )))
        });
        let mut app = build_app(
            MockContainerRepository::new(),
            MockVolumeRepository::new(),
            image_repo,
            MockStackRepository::new(),
            MockNetworkRepository::new(),
        );
        app.screen = Screen::ImageList;
        app.handle_image_list_action(AppAction::Add).await;
        fill_add_dialog(&mut app, &["nginx"]);
        app.handle_add_dialog_action(AppAction::Select).await;
        assert!(app.add_dialog.is_some());
        app.drain_image_pull().await;
        assert!(!app.is_add_dialog_submitting());
        assert!(app.add_dialog.is_some());
        assert_eq!(
            app.add_dialog.as_ref().unwrap().state.values(),
            vec!["nginx"]
        );
        match &app.popup_message {
            Some(PopupMessage::Error(msg)) => assert!(msg.contains("registry unreachable")),
            other => panic!("expected error popup, got {other:?}"),
        }
    }

    #[tokio::test]
    async fn test_add_image_dialog_blocks_input_and_shows_progress_while_pulling() {
        use crossterm::event::{KeyEvent, KeyModifiers};
        let ctrl_shift = KeyModifiers::CONTROL | KeyModifiers::SHIFT;
        let mut image_repo = MockImageRepository::new();
        image_repo.expect_get_all().returning(|| Ok(vec![]));
        image_repo.expect_local_digest().returning(|_| Ok(None));
        image_repo.expect_pull_images().returning(|_| {
            Ok(ImagePullSubscription::completed(Ok(ImagePullOutcome {
                pulled: vec!["nginx:latest".to_string()],
                up_to_date: vec![],
            })))
        });
        let mut app = build_app(
            MockContainerRepository::new(),
            MockVolumeRepository::new(),
            image_repo,
            MockStackRepository::new(),
            MockNetworkRepository::new(),
        );
        app.screen = Screen::ImageList;
        app.handle_image_list_action(AppAction::Add).await;
        fill_add_dialog(&mut app, &["nginx"]);
        app.handle_add_dialog_action(AppAction::Select).await;
        assert!(app.add_dialog.is_some());
        assert!(app.is_add_dialog_submitting());

        assert!(app.handle_add_dialog_key(KeyCode::Char('x')));
        assert!(app.handle_add_dialog_key(KeyCode::Backspace));
        assert!(app.handle_input_clipboard_key(KeyEvent::new(KeyCode::Char('v'), ctrl_shift)));
        assert_eq!(
            app.add_dialog.as_ref().unwrap().state.values(),
            vec!["nginx"]
        );

        app.handle_add_dialog_action(AppAction::Back).await;
        assert!(app.add_dialog.is_some());
        app.handle_action(AppAction::Back).await;
        assert_eq!(app.screen, Screen::ImageList);

        app.image_presenter.set_pull_progress(ImagePullProgress {
            image: "nginx:latest".to_string(),
            downloaded_bytes: 5_000_000,
            total_bytes: 10_000_000,
        });
        let rendered = render_app(&mut app);
        assert!(rendered.contains(resources::ADD_IMAGE_PULLING_HELP));
        assert!(
            rendered.contains("(50%)"),
            "progress bar missing: {rendered}"
        );
    }

    #[tokio::test]
    async fn test_add_image_dialog_pulls_image_with_latest_default_tag() {
        let mut image_repo = MockImageRepository::new();
        image_repo.expect_get_all().returning(|| Ok(vec![]));
        image_repo.expect_local_digest().returning(|_| Ok(None));
        image_repo.expect_pull_images().returning(|refs| {
            assert_eq!(refs, vec!["nginx:latest".to_string()]);
            Ok(ImagePullSubscription::completed(Ok(ImagePullOutcome {
                pulled: vec!["nginx:latest".to_string()],
                up_to_date: vec![],
            })))
        });
        let mut app = build_app(
            MockContainerRepository::new(),
            MockVolumeRepository::new(),
            image_repo,
            MockStackRepository::new(),
            MockNetworkRepository::new(),
        );
        app.screen = Screen::ImageList;
        app.handle_image_list_action(AppAction::Add).await;
        fill_add_dialog(&mut app, &["nginx"]);
        app.handle_add_dialog_action(AppAction::Select).await;
        assert!(app.add_dialog.is_some());
        assert!(app.is_add_dialog_submitting());
        assert!(app.pending_image_pull.is_some());
        app.drain_image_pull().await;
        assert!(app.add_dialog.is_none());
        assert!(!app.is_add_dialog_submitting());
        match &app.popup_message {
            Some(PopupMessage::Info(msg)) => assert!(msg.contains("pulled 1 image(s)")),
            other => panic!("expected info popup, got {other:?}"),
        }
    }

    #[tokio::test]
    async fn test_add_image_dialog_validates_empty_input() {
        let mut app = build_app(
            MockContainerRepository::new(),
            MockVolumeRepository::new(),
            MockImageRepository::new(),
            MockStackRepository::new(),
            MockNetworkRepository::new(),
        );
        app.screen = Screen::ImageList;
        app.handle_image_list_action(AppAction::Add).await;
        app.handle_add_dialog_action(AppAction::Select).await;
        assert!(app.add_dialog.is_some());
        match &app.popup_message {
            Some(PopupMessage::Error(msg)) => assert!(msg.contains("enter an image")),
            other => panic!("expected error popup, got {other:?}"),
        }
        assert!(app.pending_image_pull.is_none());
    }

    #[tokio::test]
    async fn test_add_dialog_container_tab_navigation_between_fields() {
        let mut app = build_app(
            MockContainerRepository::new(),
            MockVolumeRepository::new(),
            MockImageRepository::new(),
            MockStackRepository::new(),
            MockNetworkRepository::new(),
        );
        app.screen = Screen::ContainerList;
        app.handle_container_list_action(AppAction::Add).await;
        assert!(app.handle_add_dialog_key(crossterm::event::KeyCode::Char('w')));
        assert!(app.handle_add_dialog_key(crossterm::event::KeyCode::Tab));
        assert!(app.handle_add_dialog_key(crossterm::event::KeyCode::Char('x')));
        assert_eq!(
            app.add_dialog.as_ref().unwrap().state.values(),
            vec!["w", "x", ""]
        );
    }

    #[tokio::test]
    async fn test_add_dialog_key_input_and_cancel() {
        let mut app = build_app(
            MockContainerRepository::new(),
            MockVolumeRepository::new(),
            MockImageRepository::new(),
            MockStackRepository::new(),
            MockNetworkRepository::new(),
        );
        app.screen = Screen::ImageList;
        app.handle_image_list_action(AppAction::Add).await;
        assert!(app.handle_add_dialog_key(crossterm::event::KeyCode::Char('n')));
        assert!(app.handle_add_dialog_key(crossterm::event::KeyCode::Char('g')));
        assert!(app.handle_add_dialog_key(crossterm::event::KeyCode::Backspace));
        assert_eq!(app.add_dialog.as_ref().unwrap().state.values(), vec!["n"]);
        assert!(!app.handle_add_dialog_key(crossterm::event::KeyCode::Enter));
        app.handle_add_dialog_action(AppAction::Back).await;
        assert!(app.add_dialog.is_none());
    }

    fn fill_add_dialog(app: &mut App, values: &[&str]) {
        for (index, value) in values.iter().enumerate() {
            while app.add_dialog.as_ref().unwrap().state.focused_index() < index {
                app.add_dialog.as_mut().unwrap().state.focus_next();
            }
            for c in value.chars() {
                app.add_dialog
                    .as_mut()
                    .unwrap()
                    .state
                    .focused_mut()
                    .push_char(c);
            }
        }
    }
}
