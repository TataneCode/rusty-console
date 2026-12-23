pub mod action_bar;
pub mod add_dialog;
pub mod breadcrumb;
pub mod clipboard;
pub mod details;
pub mod filter;
pub mod format;
pub mod help_popup;
pub mod input;
pub mod keys;
pub mod list;
pub mod list_view;
pub mod menu;
pub mod overlays;
pub mod progress_bar;
pub mod resources;
pub mod sort;
pub mod spinner;
pub mod stats;
pub mod theme;
pub mod widgets;

#[cfg(test)]
pub(crate) mod test_fixtures;

pub use action_bar::{action_bar_line, render_action_bar, render_loading_bar};
pub use breadcrumb::{breadcrumb_text, render_breadcrumb, BREADCRUMB_BAR_HEIGHT};
pub use clipboard::{copy_text, read_text};
pub use filter::FilterState;
pub(crate) use format::format_bytes;
pub use help_popup::{help_popup_lines, render_help_popup, HelpPopupState};
pub use input::{render_input_dialog, InputDialogBusy};
pub use input::{InputDialogState, InputField, TextInputState};
pub use keys::{map_key_to_action, map_key_to_action_for_context, AppAction, KeyContext};
pub use list::ListCore;
pub use list_view::{render_list, ListHelpBar, ListRenderInput, ListViewSpec};
pub use menu::render_main_menu;
pub use progress_bar::{format_pull_bytes, pull_progress_bar_text, render_pull_progress_bar};
pub use resources::{filter_input_help, filter_prompt_title, list_footer_help};
pub use sort::{apply_name_sort, SortOrder};
pub use spinner::Spinner;
pub use theme::Theme;
pub use widgets::{
    centered_rect, dim_background, render_confirm_dialog, render_expanded_log_line,
    render_popup_message, render_selection_dialog, render_table, split_app_area,
    split_content_area, split_menu_area, truncate_text, PopupMessage, TableSelection,
};
