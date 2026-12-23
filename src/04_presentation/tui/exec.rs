use crate::presentation::tui::app::{App, Screen};
use crate::presentation::tui::common::{
    render_selection_dialog, resources, AppAction, PopupMessage,
};
use crossterm::{
    event::{DisableMouseCapture, EnableMouseCapture},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{backend::CrosstermBackend, widgets::ListState, Frame, Terminal};
use std::io;

pub const EXEC_SHELL_OPTIONS: [&str; 2] = ["sh", "bash"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecCommandConfig {
    docker_host: String,
}

impl ExecCommandConfig {
    pub fn new(docker_host: impl Into<String>) -> Self {
        ExecCommandConfig {
            docker_host: docker_host.into(),
        }
    }

    pub fn docker_host(&self) -> &str {
        &self.docker_host
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExecShell {
    Sh,
    Bash,
}

impl ExecShell {
    pub fn as_str(self) -> &'static str {
        match self {
            ExecShell::Sh => "sh",
            ExecShell::Bash => "bash",
        }
    }

    pub fn from_index(index: usize) -> Self {
        match index {
            1 => ExecShell::Bash,
            _ => ExecShell::Sh,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExecRefreshTarget {
    Containers,
    StackContainers,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingExec {
    pub container_id: String,
    pub shell: ExecShell,
    pub refresh_target: ExecRefreshTarget,
}

#[derive(Debug)]
pub enum ExecCommandResult {
    Status(std::process::ExitStatus),
    SpawnError(io::Error),
}

#[derive(Debug)]
pub struct ExecShellDialog {
    container_id: String,
    refresh_target: ExecRefreshTarget,
    state: ListState,
}

impl ExecShellDialog {
    pub fn new(container_id: String, refresh_target: ExecRefreshTarget) -> Self {
        let mut state = ListState::default();
        state.select(Some(0));
        ExecShellDialog {
            container_id,
            refresh_target,
            state,
        }
    }

    pub fn state_mut(&mut self) -> &mut ListState {
        &mut self.state
    }

    pub fn navigate_up(&mut self) {
        self.select_previous();
    }

    pub fn navigate_down(&mut self) {
        self.select_next();
    }

    pub fn build_request(&self) -> PendingExec {
        PendingExec {
            container_id: self.container_id.clone(),
            shell: ExecShell::from_index(self.state.selected().unwrap_or(0)),
            refresh_target: self.refresh_target,
        }
    }

    fn select_next(&mut self) {
        let selected = self.state.selected().unwrap_or(0);
        let next = if selected + 1 >= EXEC_SHELL_OPTIONS.len() {
            0
        } else {
            selected + 1
        };
        self.state.select(Some(next));
    }

    fn select_previous(&mut self) {
        let selected = self.state.selected().unwrap_or(0);
        let previous = if selected == 0 {
            EXEC_SHELL_OPTIONS.len() - 1
        } else {
            selected - 1
        };
        self.state.select(Some(previous));
    }
}

pub fn build_exec_command(
    config: &ExecCommandConfig,
    request: &PendingExec,
) -> std::process::Command {
    let mut command = std::process::Command::new("docker");
    command
        .args(["--host", config.docker_host()])
        .arg("exec")
        .arg("-it")
        .arg(request.container_id.as_str())
        .arg(request.shell.as_str());
    command
}

pub fn format_exec_error(error: &io::Error) -> String {
    match error.kind() {
        io::ErrorKind::NotFound => format!(
            "Docker CLI not found on PATH. Install the `docker` binary to use Exec. Raw error: {error}"
        ),
        io::ErrorKind::PermissionDenied => format!(
            "Docker CLI exists but is not executable. Check the `docker` binary permissions to use Exec. Raw error: {error}"
        ),
        _ => format!("Failed to start `docker exec`. Raw error: {error}"),
    }
}

pub fn finalize_exec_command_result(
    exec_result: io::Result<std::process::ExitStatus>,
    resume_result: io::Result<()>,
) -> io::Result<ExecCommandResult> {
    match (exec_result, resume_result) {
        (Ok(status), Ok(())) => Ok(ExecCommandResult::Status(status)),
        (Err(exec_err), Ok(())) => Ok(ExecCommandResult::SpawnError(exec_err)),
        (Ok(_), Err(resume_err)) => Err(resume_err),
        (Err(exec_err), Err(resume_err)) => Err(io::Error::new(
            resume_err.kind(),
            format!("{resume_err}; docker exec also failed: {exec_err}"),
        )),
    }
}

impl App {
    pub(crate) fn selected_exec_target(&self) -> Option<(String, ExecRefreshTarget)> {
        match self.screen {
            Screen::ContainerList => self
                .container_presenter
                .selected_container()
                .map(|container| (container.id.clone(), ExecRefreshTarget::Containers)),
            Screen::StackContainers => self
                .stack_presenter
                .selected_stack_container()
                .map(|container| (container.id.clone(), ExecRefreshTarget::StackContainers)),
            _ => None,
        }
    }

    pub(crate) fn open_exec_shell_dialog(&mut self) {
        if let Some((container_id, refresh_target)) = self.selected_exec_target() {
            self.exec_shell_dialog = Some(ExecShellDialog::new(container_id, refresh_target));
        }
    }

    pub(crate) fn handle_exec_shell_action(&mut self, action: AppAction) {
        let Some(dialog) = &mut self.exec_shell_dialog else {
            return;
        };

        match action {
            AppAction::NavigateUp => dialog.navigate_up(),
            AppAction::NavigateDown => dialog.navigate_down(),
            AppAction::Select => {
                let request = dialog.build_request();
                self.exec_shell_dialog = None;
                self.pending_exec = Some(request);
            }
            AppAction::Back => {
                self.exec_shell_dialog = None;
            }
            _ => {}
        }
    }

    pub(crate) async fn execute_pending_exec(
        &mut self,
        terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
        request: PendingExec,
    ) -> io::Result<()> {
        // Clear loading state before exec as per user requirement
        // Exec spawns external process, spinner would be misleading
        self.container_presenter.set_loading(false);
        self.stack_presenter.set_loading(false);

        let result = self.run_exec_command(terminal, &request)?;

        match request.refresh_target {
            ExecRefreshTarget::Containers => self.load_containers().await,
            ExecRefreshTarget::StackContainers => self.refresh_stack_containers().await,
        }

        match result {
            ExecCommandResult::Status(status) if status.success() => {}
            ExecCommandResult::Status(status) => {
                self.popup_message = Some(PopupMessage::Error(format!(
                    "`docker exec` exited with status {status}"
                )));
            }
            ExecCommandResult::SpawnError(e) => {
                self.popup_message = Some(PopupMessage::Error(format_exec_error(&e)));
            }
        }

        Ok(())
    }

    fn run_exec_command(
        &mut self,
        terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
        request: &PendingExec,
    ) -> io::Result<ExecCommandResult> {
        self.suspend_tui(terminal)?;
        let exec_result = build_exec_command(&self.exec_command_config, request).status();
        let resume_result = self.resume_tui(terminal);
        finalize_exec_command_result(exec_result, resume_result)
    }

    fn suspend_tui(
        &mut self,
        terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    ) -> io::Result<()> {
        disable_raw_mode()?;
        execute!(
            terminal.backend_mut(),
            LeaveAlternateScreen,
            DisableMouseCapture
        )?;
        terminal.show_cursor()
    }

    fn resume_tui(
        &mut self,
        terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    ) -> io::Result<()> {
        enable_raw_mode()?;
        execute!(
            terminal.backend_mut(),
            EnterAlternateScreen,
            EnableMouseCapture
        )?;
        terminal.hide_cursor()?;
        terminal.clear()
    }
}

impl App {
    pub(crate) fn render_exec_shell_dialog_overlay(&mut self, frame: &mut Frame) {
        if let Some(dialog) = &mut self.exec_shell_dialog {
            render_selection_dialog(
                frame,
                resources::EXEC_SHELL_DIALOG_TITLE,
                &EXEC_SHELL_OPTIONS,
                dialog.state_mut(),
                resources::EXEC_SHELL_DIALOG_HELP,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::presentation::tui::common::test_fixtures::*;
    use std::os::unix::process::ExitStatusExt;

    #[test]
    fn test_exec_shell_as_str() {
        assert_eq!(ExecShell::Sh.as_str(), "sh");
        assert_eq!(ExecShell::Bash.as_str(), "bash");
    }

    #[test]
    fn test_exec_shell_from_index() {
        assert_eq!(ExecShell::from_index(0), ExecShell::Sh);
        assert_eq!(ExecShell::from_index(1), ExecShell::Bash);
        assert_eq!(ExecShell::from_index(7), ExecShell::Sh);
    }

    #[test]
    fn test_exec_command_config_docker_host() {
        let config = ExecCommandConfig::new("unix:///var/run/docker.sock");
        assert_eq!(config.docker_host(), "unix:///var/run/docker.sock");
    }

    #[test]
    fn test_exec_shell_dialog_navigation() {
        let mut dialog = ExecShellDialog::new("abc123".to_string(), ExecRefreshTarget::Containers);
        dialog.navigate_down();
        dialog.navigate_down();
        let request = dialog.build_request();
        assert_eq!(request.shell, ExecShell::Sh);
        assert_eq!(request.container_id, "abc123");
        assert_eq!(request.refresh_target, ExecRefreshTarget::Containers);
    }

    #[test]
    fn test_build_exec_command_args() {
        let config = ExecCommandConfig::new("unix:///var/run/docker.sock");
        let request = PendingExec {
            container_id: "abc123".to_string(),
            shell: ExecShell::Bash,
            refresh_target: ExecRefreshTarget::Containers,
        };
        let command = build_exec_command(&config, &request);
        assert_eq!(
            format!("{command:?}"),
            "\"docker\" \"--host\" \"unix:///var/run/docker.sock\" \"exec\" \"-it\" \"abc123\" \"bash\""
        );
    }

    #[test]
    fn test_format_exec_error_not_found() {
        let error = io::Error::from(io::ErrorKind::NotFound);
        assert!(format_exec_error(&error).contains("not found on PATH"));
    }

    #[test]
    fn test_finalize_exec_command_result_spawn_error() {
        let error = io::Error::from(io::ErrorKind::NotFound);
        let result = finalize_exec_command_result(Err(error), Ok(()));
        assert!(matches!(result, Ok(ExecCommandResult::SpawnError(_))));
    }

    #[test]
    fn test_finalize_exec_command_result_prefers_resume_failure_when_both_fail() {
        let result = finalize_exec_command_result(
            Err(io::Error::new(io::ErrorKind::NotFound, "docker missing")),
            Err(io::Error::other("resume failed")),
        );

        assert!(result.is_err());
        assert_eq!(
            result.unwrap_err().to_string(),
            "resume failed; docker exec also failed: docker missing"
        );
    }

    #[test]
    fn test_finalize_exec_command_result_treats_resume_error_as_fatal() {
        let result = finalize_exec_command_result(
            Ok(std::process::ExitStatus::from_raw(0)),
            Err(io::Error::other("resume failed")),
        );

        assert!(result.is_err());
        assert_eq!(result.unwrap_err().to_string(), "resume failed");
    }

    #[test]
    fn test_finalize_exec_command_result_treats_spawn_error_as_non_fatal() {
        let result = finalize_exec_command_result(
            Err(io::Error::new(io::ErrorKind::NotFound, "missing")),
            Ok(()),
        )
        .unwrap();

        assert!(matches!(result, ExecCommandResult::SpawnError(_)));
    }

    #[test]
    fn test_build_exec_command_uses_configured_host_and_shell() {
        let config = ExecCommandConfig::new("unix:///var/run/docker.sock");
        let request = PendingExec {
            container_id: "abc123".to_string(),
            shell: ExecShell::Bash,
            refresh_target: ExecRefreshTarget::Containers,
        };
        let command = build_exec_command(&config, &request);
        let args = command
            .get_args()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect::<Vec<_>>();
        assert_eq!(command.get_program().to_string_lossy(), "docker");
        assert_eq!(
            args,
            vec![
                "--host",
                "unix:///var/run/docker.sock",
                "exec",
                "-it",
                "abc123",
                "bash",
            ]
        );
    }

    #[tokio::test]
    async fn test_handle_exec_shell_action_navigates_selects_and_cancels() {
        let mut app = empty_app();
        app.exec_shell_dialog = Some(ExecShellDialog::new(
            "abc123".to_string(),
            ExecRefreshTarget::Containers,
        ));

        app.handle_action(AppAction::NavigateDown).await;
        app.handle_action(AppAction::Select).await;

        assert!(app.exec_shell_dialog.is_none());
        assert_eq!(
            app.pending_exec,
            Some(PendingExec {
                container_id: "abc123".to_string(),
                shell: ExecShell::Bash,
                refresh_target: ExecRefreshTarget::Containers,
            })
        );

        app.exec_shell_dialog = Some(ExecShellDialog::new(
            "abc123".to_string(),
            ExecRefreshTarget::Containers,
        ));
        app.pending_exec = None;

        app.handle_action(AppAction::Back).await;
        assert!(app.exec_shell_dialog.is_none());
        assert!(app.pending_exec.is_none());
        assert!(!app.should_quit);
    }

    #[test]
    fn test_selected_exec_target_uses_current_screen_selection() {
        let mut app = empty_app();
        app.screen = Screen::ContainerList;
        app.container_presenter
            .set_containers(vec![make_container_dto()]);

        assert_eq!(
            app.selected_exec_target(),
            Some(("abc123".to_string(), ExecRefreshTarget::Containers))
        );

        app.screen = Screen::StackContainers;
        app.stack_presenter
            .set_stack_containers(vec![make_stack_container(false, true)]);

        assert_eq!(
            app.selected_exec_target(),
            Some(("stack-1".to_string(), ExecRefreshTarget::StackContainers))
        );
    }
}
