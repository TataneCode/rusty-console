# Testing

How this project is tested: what runs where, and which user-facing scenario each suite covers.

## Commands

```bash
cargo test                              # everything (lib + integration)
cargo test --lib                         # unit tests only
cargo test --test stack_containers_ui   # one integration suite
cargo test <name>                       # one test by name
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

Minimum coverage: 70% (enforced by CI via `cargo llvm-cov`).

## Suites

### Unit tests (`src/…`, `#[cfg(test)]` modules)

One test module per source file, next to the code. `mockall` generates repository mocks (`MockContainerRepository`, …), `tokio::test` drives async code. UI logic is tested through presenters (state) and `TestBackend` renders (view), without a Docker daemon.

### Integration tests (`tests/`)

End-to-end-ish tests that build the real `App` with the real adapters wired exactly like `main.rs` (`tests/common/mod.rs::build_app`). The bollard client connects lazily, so rendering and pure action handling need **no Docker daemon**; the suites return early if the Docker client cannot be constructed.

| Suite | What it covers |
|---|---|
| `tests/stack_containers_ui.rs` | Homogeneity of the two container screens: Stacks > Containers has the same 7-column layout and the same container actions as Containers (logs, details, exec, start/stop, delete, pause, restart, prune, add, filter, sort, loading spinner); stack-level actions (Start All, Stop All, Remove All) live only on the stack list; filter shows the contextual help bar and narrows rows; `Esc` clears the filter; sort cycles A→Z → Z→A → default |
| `tests/action_bar_ui.rs` | Action bar content (reduced footer + `Space: All commands` hint) and key highlighting on list screens and the main menu |
| `tests/help_popup_ui.rs` | `Space` opens the keybindings popup with the full command list of the current screen; popup is modal and closes on `Esc`/`Space`; does not open over another modal; long lists scroll with `j`/`k` on short terminals; details screens list their own commands in the popup |
| `tests/breadcrumb_ui.rs` | Breadcrumb path on the main menu, container logs and container list screens |
| `tests/container_explorer_ui.rs` | File explorer screen: columns (name/size/modified/permissions), directory color, selection highlight, breadcrumb, `Space` help popup with explorer commands, `Esc` return, sort 3-state cycle, filter contextual help bar |
| `tests/add_dialog_ui.rs` | Add dialogs (`A` on Containers / Stacks > Containers / Images): dialog opens, typed values render in the fields, `Esc` closes it, a validation error keeps it open with an error popup |
| `tests/integration_docker.rs` | Real Docker daemon: pull images, create/start/stop/delete containers, inspect — skipped when no daemon is available |

## Scenario matrix (user-facing behavior)

| Scenario | Unit tests | Integration UI |
|---|---|---|
| Container list: filter / sort / selection bounds | `container/presenter.rs`, `common/list.rs` | — |
| Container list: start/stop, pause, restart, delete, prune, add | `confirm.rs` (execute_confirm_action), `container/router.rs` (list actions), `container/app.rs` (toggle/pause/restart) | — |
| Create container (`A`): dialog stays open with a spinner and blocks all other actions while the image pull + create + start is pending; closes and refreshes the current list on success; stays open with the entered values + error popup on pull/create failure (a start failure closes it with the error, since the container exists) | `common/add_dialog.rs` (add-dialog handlers, blocking guards, `is_add_dialog_submitting`), `image/app.rs` (`finish_pending_container_create`, `drain_image_pull`) | `add_dialog_ui.rs` |
| Add image (`A` on Images): dialog stays open with a spinner and the pull progress bar and blocks all other actions while the download is pending; closes and refreshes the image list on success; stays open with the entered value + error popup on pull failure | `common/add_dialog.rs` (add-dialog handlers, blocking guards, `is_add_dialog_submitting`), `image/app.rs` (`drain_image_pull`), `common/input.rs` (`InputDialogBusy` progress rendering) | `add_dialog_ui.rs` |
| Logs: navigation, search, export | `container/presenter.rs`, `container/view.rs`, `container/router.rs` (log search + export actions) | `breadcrumb_ui.rs` (breadcrumb) |
| File explorer (`b`): listing, navigation, parent, filter, sort, view file, copy to host, help popup | `container/explorer_presenter.rs`, `container/view.rs` (explorer + file view), `container/actions.rs`, `container/dto.rs`, `container/mapper.rs`, `container/service.rs`, `container/archive.rs` (extract), `infrastructure/docker/container/archive.rs` (parse), `common/keys.rs` (`b`/`c`/`v`/`h` context), `container/router.rs` (explorer handlers), `container/app.rs` (file-op drains) | `container_explorer_ui.rs` (8 tests) |
| Logs: selected line highlighted, `y` copies it to clipboard (popup feedback) | `container/view.rs` (highlight style), `common/keys.rs` (`y` context), `container/router.rs` (copy log line handler), `common/clipboard.rs` (`copy_to_clipboard`), `container/dto.rs` (`display_line`) | `logs_copy_ui.rs` |
| Details screens (container/volume/image/network): in-app mouse text selection (drag, highlighted), `y` / `Ctrl+Shift+C` copies only the selected text (network details fallback: j/k-selected container line), popup feedback, no-op without selection; text inputs (filter, log search, add dialog): `Ctrl+Shift+C/X/V` copy/cut/paste the focused field, plain letters stay typeable; `Ctrl+C` still quits everywhere | `common/keys.rs` (Copy/Cut/Paste, `Details` context), `common/clipboard.rs` (persistent `Clipboard` handle: `copy_text`/`read_text`), `common/input.rs` + `common/filter.rs` (`push_str`/`clear_value`), `event.rs` (mouse events), `common/details.rs` (selection state, mouse, highlight + text extraction), `common/clipboard.rs` (input clipboard handlers), `common/filter.rs` (filter input) | `clipboard_details_ui.rs` |
| Live CPU/memory stats streaming | `common/stats.rs` (`drain_container_stats`), `container/presenter.rs` | — |
| Stack list: drill-down, start/stop/remove all, filter, sort | `stack/presenter.rs`, `stack/router.rs`, `stack/app.rs` | `stack_containers_ui.rs` |
| Stack containers == container list features | `stack/presenter.rs`, `stack/view.rs`, `stack/router.rs`, `app.rs` (cross-feature homogeneity test) | `stack_containers_ui.rs` (7 tests) |
| Logs/details return to their origin screen | `container/router.rs`, `stack/router.rs` | `stack_containers_ui.rs` |
| Help popup: reduced footer, `Space` opens full keybinding list, modal, scrollable on short terminals, per-screen commands | `common/help_popup.rs` (`HelpPopupState` scroll), `common/keys.rs` (`Space` mapping), `common/resources.rs` (`list_footer_help`), `router.rs` (open/close/scroll via `handle_action`) | `help_popup_ui.rs` (6 tests) |
| Exec shell (dialog, inline suspend/resume in the same terminal) | `exec.rs` (dialog, handlers, suspend/resume, command building) | — |
| Image pull with progress bar, up-to-date skip | `common/add_dialog.rs` (pull start), `image/app.rs` (`drain_image_pull`), `image/router.rs` (`pull_selected_image`) | `integration_docker.rs` |
| Real daemon end-to-end (create, run, stop, remove) | — | `integration_docker.rs` |
| Global exit keys: `Esc` goes back / closes overlays on every screen, `Ctrl+C` quits from any screen or overlay, `q` is inert | `common/keys.rs` (`Ctrl+C`/`q` mappings), `router.rs` (quit from any screen + overlays), `app.rs` (render integration) | `container_explorer_ui.rs` (quit from explorer) |

## Conventions

Les conventions UT/IT (où placer un test, seuil de décision UT vs IT, anti-patterns) sont la source de vérité dans [rules/testing.md](../rules/testing.md) ; le skill opérationnel est `rust-testing`.

- New behavior gets a unit test in the module that owns it; new cross-layer behavior (screen × keys × state) gets a scenario in `tests/`.
- View tests render with `ratatui::backend::TestBackend` and assert on the flattened buffer text.
- Repository boundaries are mocked with `mockall`; expectations state exact call counts where the scenario depends on them (e.g. stats subscription refreshes).
- Doc references: user-facing keys live in [MANUAL.md](../MANUAL.md); the plan and scenario history for a feature lives in [docs/plans/](plans/).
