pub const FILTER_CURSOR: &str = "▏";
pub const TRUNCATION_MARKER: &str = "...";

pub const APP_TITLE: &str = "Rusty - docker manager";
pub const BREADCRUMB_SEPARATOR: &str = " > ";
pub const BREADCRUMB_LOGS_LABEL: &str = "logs";
pub const BREADCRUMB_DETAILS_LABEL: &str = "details";
pub const BREADCRUMB_CONTAINERS_LABEL: &str = "containers";
pub const BREADCRUMB_FILES_LABEL: &str = "files";
pub const MAIN_MENU_BLOCK_TITLE: &str = " Menu ";
pub const MAIN_MENU_HELP: &str =
    " j/k: Navigate | Enter: Select | Ctrl+C: Quit | Space: All commands ";
pub const MAIN_MENU_HIGHLIGHT_SYMBOL: &str = "> ";
pub const MAIN_MENU_ITEMS: [&str; 6] = [
    "  Containers",
    "  Volumes",
    "  Images",
    "  Stacks",
    "  Networks",
    "  Quit",
];

pub const CONFIRM_TITLE: &str = " Confirm ";
pub const ERROR_TITLE: &str = " Error ";
pub const INFO_TITLE: &str = " Info ";
pub const HELP_POPUP_TITLE: &str = " Keybindings ";
pub const HELP_POPUP_CLOSE_HELP: &str = " j/k: Scroll | Esc/Space: Close ";
pub const CONFIRM_YES_LABEL: &str = "  [Yes]";
pub const CONFIRM_NO_LABEL: &str = "  [No]";
pub const CONFIRM_YES_BUTTON_WIDTH: u16 = 7;
pub const CONFIRM_NO_BUTTON_WIDTH: u16 = 6;
pub const CONFIRM_BUTTON_SPACING: u16 = 9;

pub const CONTAINER_TITLE: &str = "Containers";
pub const CONTAINER_HEADERS: [&str; 7] =
    ["Name", "Image", "State", "CPU", "Memory", "Status", "Ports"];
pub const CONTAINER_LIST_HELP: &str =
    " Ctrl+C: Quit | /: Filter | o: Sort | j/k: Navigate | l: Logs | e: Exec | s: Start/Stop | d: Delete | Enter: Details | b: Browse | r: Refresh | p: Pause | R: Restart | X: Prune | A: Add";
pub const CONTAINER_DETAILS_TITLE: &str = " Container Details ";
pub const CONTAINER_DETAILS_HELP: &str = " Esc: Back | y: Copy selection | Space: All commands ";
pub const CONTAINER_LOGS_HELP: &str =
    " Esc: Back | j/k: Line | PgUp/PgDn: Page | Enter: Expand | /: Search | n/N: Match | y: Copy | E: Export | Space: All commands ";
pub const EXPANDED_LOG_LINE_TITLE: &str = " Expanded log line ";
pub const CONTAINER_DETAILS_ENV_VARS_LABEL: &str = "Environment Variables";
pub const CONTAINER_DETAILS_NETWORK_IO_LABEL: &str = "Network I/O";

pub const CONTAINER_EXPLORER_HEADERS: [&str; 4] = ["Name", "Size", "Modified", "Permissions"];
pub const CONTAINER_EXPLORER_HELP: &str =
    " Esc: Back | Enter: Open | h: Up | j/k: Navigate | /: Search | o: Sort | c: Copy | v: View | r: Refresh | Space: All commands ";
pub const FILE_VIEW_TITLE: &str = " File content ";
pub const FILE_VIEW_CLOSE_HELP: &str = " j/k: Scroll | Esc: Close ";
pub fn container_explorer_title(container_name: &str, path: &str) -> String {
    format!(" Files: {container_name} {path} ")
}

pub fn file_copy_success_message(path: &str) -> String {
    format!("Copied to {path}")
}

pub fn file_copy_error_message(error: &str) -> String {
    format!("Copy failed: {error}")
}

pub fn file_view_binary_message(size: u64) -> String {
    format!(
        "Binary file, {}",
        crate::domain::shared::ByteSize::new(size as i64).human_readable()
    )
}

pub fn file_view_truncated_message(total_size: u64) -> String {
    format!(
        "... truncated, {} total",
        crate::domain::shared::ByteSize::new(total_size as i64).human_readable()
    )
}
pub const EXEC_SHELL_DIALOG_TITLE: &str = " Exec Shell ";
pub const EXEC_SHELL_DIALOG_HELP: &str = " j/k: Navigate | Enter: Select | Esc: Cancel ";
pub const INPUT_EMPTY: &str = " ";
pub const INPUT_DIALOG_WIDTH_PERCENT: u16 = 60;
pub const ADD_IMAGE_DIALOG_TITLE: &str = " Download Image ";
pub const ADD_IMAGE_DIALOG_HELP: &str = " Enter: Download | Tab: Next | Esc: Cancel ";
pub const ADD_IMAGE_PULLING_HELP: &str = "Downloading image, please wait...";
pub const ADD_IMAGE_FIELD_LABEL: &str = "Image (<name>:<version>, latest if empty)";
pub const ADD_CONTAINER_DIALOG_TITLE: &str = " Create Container ";
pub const ADD_CONTAINER_DIALOG_HELP: &str = " Enter: Create | Tab: Next | Esc: Cancel ";
pub const ADD_CONTAINER_NAME_LABEL: &str = "Name";
pub const ADD_CONTAINER_IMAGE_LABEL: &str = "Image (<name>:<version>, latest if empty)";
pub const ADD_CONTAINER_PORTS_LABEL: &str = "Ports (<host>:<internal>;...)";
pub const ADD_CONTAINER_CREATING_HELP: &str = "Creating container, please wait...";

pub const VOLUME_TITLE: &str = "Volumes";
pub const VOLUME_HEADERS: [&str; 5] = ["Name", "Driver", "Size", "In Use", "Created"];
pub const VOLUME_LIST_HELP: &str =
    " Ctrl+C: Quit | /: Filter | o: Sort | j/k: Navigate | Enter: Details | d: Delete | r: Refresh | X: Prune | Esc: Back ";
pub const VOLUME_DETAILS_TITLE: &str = " Volume Details ";
pub const VOLUME_DETAILS_HELP: &str = " Esc: Back | y: Copy selection | Space: All commands ";

pub const NETWORK_TITLE: &str = "Networks";
pub const NETWORK_HEADERS: [&str; 5] = ["Name", "Driver", "Scope", "Subnet", "Containers"];
pub const NETWORK_LIST_HELP: &str =
    " Ctrl+C: Quit | /: Filter | o: Sort | j/k: Navigate | Enter: Details | d: Delete | r: Refresh | X: Prune | Esc: Back ";
pub const NETWORK_DETAILS_TITLE: &str = " Network Details ";
pub const NETWORK_DETAILS_HELP: &str =
    " Esc: Back | j/k: Select container | d: Disconnect | r: Refresh | y: Copy selection | Space: All commands ";

pub const IMAGE_TITLE: &str = "Images";
pub const IMAGE_HEADERS: [&str; 6] = ["Repository", "Tag", "ID", "Size", "In Use", "Created"];
pub const IMAGE_LIST_HELP: &str =
    " Ctrl+C: Quit | /: Filter | o: Sort | j/k: Navigate | d: Delete | Enter: Details | r: Refresh | X: Prune | A: Add | Esc: Back ";
pub const IMAGE_DETAILS_TITLE: &str = " Image Details ";
pub const IMAGE_DETAILS_HELP: &str =
    " Esc: Back | P: Pull Image | r: Refresh | y: Copy selection | Space: All commands ";

pub const STACK_TITLE: &str = "Stacks";
pub const STACK_HEADERS: [&str; 3] = ["Stack", "Containers", "Running"];
pub const STACK_LIST_HELP: &str =
    " Ctrl+C: Quit | /: Filter | o: Sort | j/k: Navigate | Enter: Drill-down | s: Start All | S: Stop All | D: Remove All | r: Refresh | Esc: Back ";
pub const STACK_CONTAINERS_HELP: &str =
    " Ctrl+C: Quit | /: Filter | o: Sort | j/k: Navigate | l: Logs | e: Exec | s: Start/Stop | d: Delete | Enter: Details | b: Browse | r: Refresh | p: Pause | R: Restart | X: Prune | A: Add";

pub const LABEL_ID: &str = "ID:";
pub const LABEL_NAME: &str = "Name:";
pub const LABEL_DRIVER: &str = "Driver:";
pub const LABEL_IMAGE: &str = "Image:";
pub const LABEL_MOUNTPOINT: &str = "Mountpoint:";
pub const LABEL_STATE: &str = "State:";
pub const LABEL_STATUS: &str = "Status:";
pub const LABEL_CREATED: &str = "Created:";
pub const LABEL_PORTS: &str = "Ports:";
pub const LABEL_NETWORKS: &str = "Networks:";
pub const LABEL_REPOSITORY: &str = "Repository:";
pub const LABEL_TAG: &str = "Tag:";
pub const LABEL_FULL_NAME: &str = "Full Name:";
pub const LABEL_SIZE: &str = "Size:";
pub const LABEL_IN_USE: &str = "In Use:";
pub const LABEL_LINKED_CONTAINERS: &str = "Linked Containers:";
pub const LABEL_SCOPE: &str = "Scope:";
pub const LABEL_INTERNAL: &str = "Internal:";
pub const LABEL_ATTACHABLE: &str = "Attachable:";
pub const LABEL_SUBNET: &str = "Subnet:";
pub const LABEL_GATEWAY: &str = "Gateway:";
pub const LABEL_CONTAINERS: &str = "Containers:";
pub const LABEL_DANGLING: &str = "Dangling:";
pub const VALUE_YES: &str = "Yes";
pub const VALUE_NO: &str = "No";

pub const DELETE_CONTAINER_MESSAGE: &str = "Delete this container?";
pub const FORCE_DELETE_CONTAINER_MESSAGE: &str = "Force delete this container?";
pub const DELETE_VOLUME_MESSAGE: &str = "Delete this volume?";
pub const DELETE_NETWORK_MESSAGE: &str = "Delete this network?";
pub const PRUNE_NETWORKS_MESSAGE: &str = "Prune all unused networks?";
pub const DISCONNECT_CONTAINER_MESSAGE: &str = "Disconnect this container from the network?";
pub const DELETE_IMAGE_MESSAGE: &str = "Delete this image?";
pub const FORCE_DELETE_IMAGE_MESSAGE: &str = "Force delete this image?";
pub const PRUNE_CONTAINERS_MESSAGE: &str = "Prune all stopped containers?";
pub const PRUNE_VOLUMES_MESSAGE: &str = "Prune all unused volumes?";
pub const PRUNE_IMAGES_MESSAGE: &str = "Prune all dangling images?";
pub const REMOVE_ALL_STACK_CONTAINERS_MESSAGE: &str =
    "Remove ALL containers in this stack? (force)";

pub const CONTAINER_NOT_FOUND_MESSAGE: &str = "Container not found";
pub const VOLUME_IN_USE_DELETE_MESSAGE: &str = "Cannot delete volume: it is in use";
pub const NETWORK_BUILTIN_DELETE_MESSAGE: &str = "Cannot delete network: it is predefined";
pub const NETWORK_IN_USE_DELETE_MESSAGE: &str = "Cannot delete network: containers are connected";

pub fn filter_prompt_title(base_title: &str, active_filter: Option<&str>) -> String {
    match active_filter {
        Some(filter) => format!(" {base_title} [/: {filter}{FILTER_CURSOR}] "),
        None => format!(" {base_title} "),
    }
}

/// Reduced footer shown on list screens: only the fundamental commands stay
/// visible; the full list opens in the help popup with the Space key.
pub fn list_footer_help(enter_label: &str) -> String {
    format!(
        " j/k: Navigate | Enter: {enter_label} | /: Filter | r: Refresh | Ctrl+C: Quit | Space: All commands "
    )
}

/// Contextual action-bar text while the name filter input is active:
/// only typing, navigation, Enter (open the selected item) and Esc (clear)
/// remain available — every letter-key action is disabled.
pub fn filter_input_help(enter_label: &str) -> String {
    format!(" Type: Filter | j/k: Navigate | Enter: {enter_label} | Esc: Clear ")
}

pub fn logs_title(container_name: &str) -> String {
    format!(" Logs: {container_name} ")
}

pub fn logs_search_title(
    container_name: &str,
    active_search: Option<&str>,
    counter: Option<(usize, usize)>,
) -> String {
    match (active_search, counter) {
        (Some(term), Some((current, total))) => {
            format!(" Logs: {container_name} [/{term} {current}/{total}] ")
        }
        (Some(term), None) => format!(" Logs: {container_name} [/{term}] "),
        _ => logs_title(container_name),
    }
}

pub const LOG_SEARCH_PROMPT: &str = " /";

pub fn logs_export_success_message(file_name: &str) -> String {
    format!("Logs exported to {file_name}")
}

pub fn logs_export_error_message(error: &str) -> String {
    format!("Log export failed: {error}")
}

pub fn logs_copy_success_message() -> String {
    "Log line copied to clipboard".to_string()
}

pub fn logs_copy_error_message(error: &str) -> String {
    format!("Clipboard copy failed: {error}")
}

pub fn clipboard_copy_success_message() -> String {
    "Copied to clipboard".to_string()
}

pub fn clipboard_copy_error_message(error: &str) -> String {
    format!("Clipboard copy failed: {error}")
}

pub fn clipboard_paste_error_message(error: &str) -> String {
    format!("Clipboard paste failed: {error}")
}

pub fn stack_containers_title(stack_name: &str) -> String {
    format!("Stack: {stack_name}")
}

pub fn prune_result_message(resource_name: &str, deleted_count: u32, freed: &str) -> String {
    format!("Pruned {deleted_count} {resource_name}(s), freed {freed}")
}

pub fn prune_networks_result_message(deleted_count: u32) -> String {
    format!("Pruned {deleted_count} network(s)")
}

pub fn image_pull_result_message(pulled: &[String], up_to_date: &[String]) -> String {
    let mut parts: Vec<String> = Vec::new();
    if !pulled.is_empty() {
        parts.push(format!("pulled {} image(s)", pulled.len()));
    }
    if !up_to_date.is_empty() {
        parts.push(format!("{} already up to date", up_to_date.len()));
    }
    if parts.is_empty() {
        return "No images to pull".to_string();
    }
    format!("Image pull complete: {}", parts.join(", "))
}

pub fn image_pull_dangling_message() -> String {
    "Cannot pull a dangling image: it has no repository to pull from".to_string()
}
pub fn add_image_missing_message() -> String {
    "Please enter an image to download".to_string()
}
pub fn add_container_missing_fields_message() -> String {
    "Container name and image are required".to_string()
}
pub fn container_created_message(name: &str) -> String {
    format!("Container {name} created and started")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::presentation::tui::common::resources;

    #[test]
    fn test_filter_prompt_title_without_filter() {
        assert_eq!(filter_prompt_title("Images", None), " Images ");
    }

    #[test]
    fn test_filter_prompt_title_with_filter() {
        assert_eq!(
            filter_prompt_title("Volumes", Some("data")),
            format!(" Volumes [/: data{FILTER_CURSOR}] ")
        );
    }

    #[test]
    fn test_list_footer_help_shows_only_fundamental_commands() {
        let footer = list_footer_help("Details");
        assert!(footer.contains("j/k: Navigate"));
        assert!(footer.contains("Enter: Details"));
        assert!(footer.contains("/: Filter"));
        assert!(footer.contains("r: Refresh"));
        assert!(footer.contains("Ctrl+C: Quit"));
        assert!(footer.contains("Space: All commands"));
        assert!(!footer.contains("Sort"));
        assert!(!footer.contains("Delete"));
        assert!(!footer.contains("Logs"));

        let stack_footer = list_footer_help("Drill-down");
        assert!(stack_footer.contains("Enter: Drill-down"));
    }

    #[test]
    fn test_details_helps_fit_a_120_col_action_bar() {
        // The action bar block has borders + horizontal padding: at most
        // 120 - 4 = 116 chars are visible in a 120-col terminal.
        for help in [
            CONTAINER_DETAILS_HELP,
            VOLUME_DETAILS_HELP,
            NETWORK_DETAILS_HELP,
            IMAGE_DETAILS_HELP,
        ] {
            assert!(
                help.chars().count() <= 116,
                "help too long for a 120-col action bar ({} chars): {help}",
                help.chars().count()
            );
        }
    }

    #[test]
    fn test_details_and_logs_helps_carry_space_hint() {
        for help in [
            MAIN_MENU_HELP,
            CONTAINER_DETAILS_HELP,
            CONTAINER_LOGS_HELP,
            VOLUME_DETAILS_HELP,
            NETWORK_DETAILS_HELP,
            IMAGE_DETAILS_HELP,
        ] {
            assert!(
                help.contains("Space: All commands"),
                "missing hint in {help}"
            );
        }
    }

    #[test]
    fn test_filter_input_help_lists_only_input_navigation_enter_and_esc() {
        let help = filter_input_help("Details");
        assert!(help.contains("Type: Filter"));
        assert!(help.contains("j/k: Navigate"));
        assert!(help.contains("Enter: Details"));
        assert!(help.contains("Esc: Clear"));
        assert!(!help.contains("Quit"));
        assert!(!help.contains("Delete"));
        assert!(!help.contains("Sort"));
        assert!(!help.contains("Refresh"));

        let stack_help = filter_input_help("Drill-down");
        assert!(stack_help.contains("Enter: Drill-down"));
    }

    #[test]
    fn test_logs_title_formats_name() {
        assert_eq!(logs_title("web"), " Logs: web ");
    }

    #[test]
    fn test_stack_containers_title_formats_name() {
        assert_eq!(stack_containers_title("compose-app"), "Stack: compose-app");
        assert_eq!(
            filter_prompt_title(&stack_containers_title("compose-app"), None),
            " Stack: compose-app "
        );
    }

    #[test]
    fn test_prune_result_message_formats_result() {
        assert_eq!(
            prune_result_message("image", 3, "5.0 MB"),
            "Pruned 3 image(s), freed 5.0 MB"
        );
    }

    #[test]
    fn test_prune_networks_result_message_omits_freed_space() {
        assert_eq!(prune_networks_result_message(2), "Pruned 2 network(s)");
    }

    #[test]
    fn test_container_explorer_title_formats_name_and_path() {
        assert_eq!(container_explorer_title("web", "/etc"), " Files: web /etc ");
    }

    #[test]
    fn test_clipboard_messages_format_error() {
        assert_eq!(clipboard_copy_success_message(), "Copied to clipboard");
        assert_eq!(
            clipboard_copy_error_message("boom"),
            "Clipboard copy failed: boom"
        );
        assert_eq!(
            clipboard_paste_error_message("boom"),
            "Clipboard paste failed: boom"
        );
    }

    #[test]
    fn test_file_copy_messages_format_path_and_error() {
        assert_eq!(
            file_copy_success_message("./app.conf"),
            "Copied to ./app.conf"
        );
        assert_eq!(file_copy_error_message("boom"), "Copy failed: boom");
    }

    #[test]
    fn test_file_view_binary_and_truncated_messages() {
        assert_eq!(file_view_binary_message(2048), "Binary file, 2.00 KB");
        assert_eq!(
            file_view_truncated_message(5_242_880),
            "... truncated, 5.00 MB total"
        );
        assert_eq!(file_view_binary_message(4), "Binary file, 4 B");
    }

    #[test]
    fn test_list_help_bars_bind_enter_for_details() {
        for help in [
            resources::CONTAINER_LIST_HELP,
            resources::VOLUME_LIST_HELP,
            resources::IMAGE_LIST_HELP,
            resources::NETWORK_LIST_HELP,
        ] {
            assert!(help.contains("Enter: Details"), "missing in {help}");
            assert!(!help.contains("c: Details"), "stale in {help}");
        }
    }
}
