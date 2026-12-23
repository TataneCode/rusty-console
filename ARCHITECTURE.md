# Architecture

rusty-console follows **Domain-Driven Design (DDD)** with a clean, strictly inward dependency graph:

```
04_presentation  →  02_application  →  01_domain  ←  03_infrastructure
```

No outer layer may be imported by an inner one. The `domain` layer remains the business core, but it currently uses a small number of external crates for timestamps and typed errors (`chrono` and `thiserror`).

## Layer-first structure

The codebase uses a **numbered, layer-first** layout to make the architecture easier to read:

```text
src/
  01_domain/
  02_application/
  03_infrastructure/
  04_presentation/
```

Rust module names remain valid identifiers (`domain`, `application`, `infrastructure`, `presentation`) and are mapped onto these numbered directories with `#[path = "..."]`.

The numbered layer modules are the primary navigation and import surface. The dependency rules for the target structure are:

1. `01_domain` contains business concepts and invariants only.
2. `02_application` orchestrates use cases and defines ports/DTOs.
3. `03_infrastructure` contains Docker/Bollard and adapter code.
4. `04_presentation` owns TUI rendering, presenters, actions, and app flow.
5. Dependencies always point inward; outer layers may depend on inner ones, never the reverse.

The shared Docker client wrapper lives under `03_infrastructure/docker/client.rs`, and the layer error types live under:

- `01_domain/error.rs`
- `02_application/error.rs`
- `03_infrastructure/error.rs`

## Folder layout

The primary structure is layer-first, with business modules inside each layer:

```text
src/
  01_domain/
    container/
    image/
    volume/
    stack/
  02_application/
    container/
    image/
    volume/
    stack/
  03_infrastructure/
    docker/
      client.rs
      container/
      image/
      volume/
      stack/
  04_presentation/
    tui/
      container/
      image/
      volume/
      stack/
```

At the root, `shared.rs` remains as the small shared value module used across layers.

## Layers

### `01_domain/*`

The core of the application. Contains the business logic and domain concepts. It is isolated from application, infrastructure, and presentation code, but it currently depends on a small number of external crates for timestamps and typed errors.

- **Entities** — `Container`, `Volume`, `Image`, `Network`, `Stack`. Each entity encapsulates its own business rules (e.g. `Container::can_be_started()`, `Network::can_be_deleted()`).
- **Value Objects** — `ContainerId`, `PortMapping`, `NetworkInfo`, `MountInfo`, `VolumeId`, `ImageId`, `NetworkId`, `NetworkScope`. Immutable, identity-free wrappers.
- **Domain state** — `ContainerState` enum (`Running`, `Paused`, `Exited`, `Dead`, …) with derived predicates used to drive UI affordances.
- **Errors** — `01_domain/error.rs`, re-wrapped at each outer layer.

### `02_application/*`

Orchestration layer. Defines the contracts the rest of the system depends on and provides use-case implementations.

- **Repository traits** — `ContainerRepository`, `VolumeRepository`, `ImageRepository`, `StackRepository`, `NetworkRepository` (in each feature's `traits.rs`). These are the inversion-of-control boundaries: the application layer calls them; the infrastructure layer implements them.
- **Services** — `ContainerService`, `VolumeService`, `ImageService`, `StackService`, `NetworkService`. Thin use-case coordinators that call a repository and return DTOs.
- **DTOs** — `ContainerDto`, `VolumeDto`, `ImageDto`, `ContainerLogsDto`, `StackDto`, `StackContainerDto`, `NetworkDto`, `NetworkContainerDto`. Plain data structs crossing the application→UI boundary.
- **Mappers** — `ContainerMapper`, etc. Convert domain entities into DTOs.

### `03_infrastructure/*`

Adapts the Docker daemon API to the application's repository traits using [bollard](https://crates.io/crates/bollard).

- **Adapters** — `ContainerAdapter`, `VolumeAdapter`, `ImageAdapter`, `NetworkAdapter`. Each implements the corresponding repository trait. Log streaming uses `futures_util::StreamExt` to consume bollard's async stream. The network adapter enriches each listed network with an `inspect_network` call to fill IPAM and connected-container data.
- **Mappers** — `ContainerInfraMapper`, etc. Convert raw bollard API types into domain entities.
- **`docker/client.rs`** — `DockerClient`, a thin newtype wrapper around `bollard::Docker`, shared via `Arc<T>` across all adapters.

### `04_presentation/tui/*`

Presentation layer built on [ratatui](https://crates.io/crates/ratatui).

- **`tui/app`** — `App` struct owns a `Screen` state-machine enum and runs the main event loop. Since ADR-004 it is a slim composition root: overlay states (`confirm_dialog`, `popup_message`, exec shell picker) are evaluated before any screen-specific handler, and `render()`/`handle_action()` only dispatch to per-feature methods.
- **Screens** — `MainMenu`, `ContainerList`, `ContainerLogs`, `ContainerDetails`, `VolumeList`, `ImageList`, `ImageDetails`, `NetworkList`, `NetworkDetails`, `StackList`, `StackContainers`.
- **Per-feature modules** (e.g. `04_presentation/tui/container/`):
  - `presenter.rs` — holds display state (selected item, scroll offset, loaded data)
  - `view.rs` — pure ratatui widget composition functions
  - `actions.rs` — async wrappers around application services
  - `router.rs` — per-screen action handlers, as `impl App` blocks (ADR-004)
  - `app.rs` — use-case coordination (`load_*`, async drains, `render_*_screen` methods), as `impl App` blocks (ADR-004)

  Feature-level `app.rs`/`router.rs` are distinct from the composition shell `tui/app.rs`/`tui/router.rs`; imports always use full paths (e.g. `crate::presentation::tui::container::app` vs `crate::presentation::tui::app`).
- **`tui/router.rs`** — slim dispatch shell: `handle_action` (overlay precedence + screen dispatch), `current_help_text`, `has_modal_overlay` (ADR-004).
- **`tui/common/`** — shared widgets, colour theme, and `keys.rs` which maps raw `KeyEvent`s to `AppAction` variants. Also hosts cross-feature `impl App` behavior: `stats.rs` (live stats subscription), `details.rs` (details-screen selection), `overlays.rs` (modal overlays), `add_dialog.rs` (add dialog + pull/create workflow), `filter.rs`/`clipboard.rs` (input handling), `menu.rs` (main menu handler), `breadcrumb.rs` (breadcrumb segments), `format.rs` (`format_bytes`), and `test_fixtures.rs` (shared `App` test fixtures, `#[cfg(test)]` only). The `Theme::section_block` helper centralizes the homogeneous section design (rounded full borders, white borders, horizontal padding) used by the breadcrumb bar, every content block, and the action bar.

## Data flow

```
Docker daemon
    │
    ▼  bollard async API
Infrastructure Mapper  →  Domain Entity
                               │
                               ▼  Application Mapper
                             DTO
                               │
                               ▼  Presenter
                          Display state  →  View (ratatui widgets)
```

## Dependency injection

`main.rs` manually wires every layer at startup:

```
DockerClient
  ├──► Arc<ContainerAdapter>  →  ContainerService  →  ContainerActions
  ├──► Arc<VolumeAdapter>     →  VolumeService     →  VolumeActions
  ├──► Arc<ImageAdapter>      →  ImageService      →  ImageActions
  ├──► Arc<StackAdapter>      →  StackService      →  StackActions
  └──► Arc<NetworkAdapter>    →  NetworkService    →  NetworkActions
                                                         │
                                                         ▼
                                                       App::new(…)
```

## Loading spinner for async operations

The application provides visual feedback during long-running async operations (container start/stop/delete, image pull, volume prune, etc.) through a loading spinner:

- **Spinner widget**: ASCII animation (`|/-\`) with 200ms frame duration
- **Display**: replaces help text in the bottom bar with `Loading... <spinner>` during operations
- **Behaviour**:
  - Automatically shown when async operations start
  - Cleared when operations complete or fail
  - Special handling for exec shell: loading cleared before spawning the external process
  - Image pull streams layer progress (`progressDetail.current/total` from the Docker image creation API via Bollard) and renders a `docker pull`-style progress bar with downloaded/total bytes and percentage; the spinner only shows before the first progress event
  - Image pull is triggered from the **image details screen** only (`P` key) and targets exactly the image being viewed; pull events are drained before each frame draw so the screen refreshes as soon as the download completes
  - Registry credentials are resolved from `~/.docker/config.json` (`auths` entries) in the infrastructure layer — same behavior as the Docker CLI, no in-app login; `credsStore`/`credHelpers` are left to the daemon
  - Before pulling, the local `RepoDigests` are compared with the registry digest (`/distribution/.../json`); images already up to date are skipped and reported as such
  - Dangling images (`<none>` repository) are refused with an explicit error before any network call
- **Implementation**: `ui/common/spinner.rs`, integrated in all presenters and views

---

## Architecture decision log

This log records significant structural decisions and refactorings. Each entry is dated and append-only; new entries are added at the bottom.

### ADR-001 — Layer-first numbered layout (2026-04-26)

**Status**: accepted

**Context**: the original codebase used a feature-first layout (`src/container/`, `src/image/`, …), which made the DDD layer boundaries hard to see and navigate.

**Decision**: move to a numbered, layer-first structure (`src/01_domain/` … `src/04_presentation/`) as the primary import surface, keeping valid Rust module names via `#[path = "..."]` remapping.

**Consequences**:

1. Added the numbered layer directories and made them the primary import surface.
2. Moved the shared Docker client to `src/03_infrastructure/docker/client.rs`.
3. Moved layered error definitions to:
   - `src/01_domain/error.rs`
   - `src/02_application/error.rs`
   - `src/03_infrastructure/error.rs`
4. Decoupled the `stack` feature from `container` internals by introducing stack-local models and DTOs.
5. Moved the business slice implementations into the numbered layers:
   - domain code under `01_domain/*`
   - application code under `02_application/*`
   - Docker/infrastructure code under `03_infrastructure/docker/*`
   - TUI code under `04_presentation/tui/*`
6. Deleted the old source trees:
   - `src/container/`
   - `src/image/`
   - `src/volume/`
   - `src/stack/`
   - `src/tui/`

**Rationale**: dependencies point strictly inward and the four DDD layers are visible at a glance in the directory listing; feature modules now live inside their layer.

### ADR-002 — Shared list state via `ListCore<TItem>` composition (2026-10-22)

**Status**: accepted

**Context**: the five list presenters (container, image, network, volume, stack) duplicated the same list state (`items`, `selection`, `filter`, `sort_order`, `loading`, `error`) and the same 13 methods (navigation, filter, sort, loading, error), and the five `render_*_list` views duplicated the same table skeleton (split areas, filter-aware title, help bar with loading/filter/normal states). The duplication had already drifted: `NetworkPresenter` lacked the `error` field, and `StackPresenter::set_loading` contained an empty `if !loading {}` branch.

**Decision**: factor the shared list state into a generic `ListCore<TItem>` struct in `04_presentation/tui/common/list.rs`, embedded by composition in each presenter and exposed via `Deref`/`DerefMut` so existing call sites (`presenter.selection`, `presenter.filter`, `presenter.navigate_up()`, …) and tests keep working unchanged; the filter predicate and sort key are injected as `fn` pointers at construction. Factor the list view skeleton into a generic `render_list()` in `04_presentation/tui/common/list_view.rs`, parameterized by a `ListViewSpec` (title, headers, widths, help texts) and a row closure. A trait-based alternative (required accessors + default methods) was rejected: traits carry no state, so it would add more boilerplate than it removes, and it is not the Rust idiom for shared state.

**Consequences**:

1. New modules `common/list.rs` (`ListCore<TItem>`, 15 unit tests) and `common/list_view.rs` (`render_list`, `ListViewSpec`, `ListRenderInput`, `ListHelpBar`, 3 render tests).
2. All five presenters embed `ListCore<T>` and delegate through `Deref`/`DerefMut`; their domain-specific state stays in the presenter (container: logs/log-search/live stats; network: container sub-selection; stack: stack containers sub-list; image: pull progress).
3. The five `render_*_list` functions are now thin wrappers declaring only their `ListViewSpec` and row closure; the image list keeps its pull-progress bar overlay as a specific case.
4. The `filter_*` free functions are kept as thin wrappers for backward compatibility (still exported from each presenter module).
5. Uniformization side effects (documented, no visible behavior change): `NetworkPresenter` gains the `error` field via `ListCore`; the dead `if !loading {}` branch in `StackPresenter::set_loading` is removed.
6. Generic parameter naming convention adopted in the same pass: `TItem` for list item types, `'frame`/`'text`/`'items` for the display lifetimes (see `docs/refactoring/generic_parameter_naming_2026-10-22.md`).

**Rationale**: composition is the Rust idiom for shared state (a trait cannot own fields); `Deref` keeps the presenter API stable, minimizing regression risk — all 498 tests pass without modification of test logic. The generic naming convention mirrors the project's C#/.NET heritage (port of FancyContainerConsole).

### ADR-003 — Stack containers sub-list promoted to `ListCore<StackContainerDto>` (2026-10-26)

**Status**: accepted

**Context**: `StackPresenter` kept its drill-down container list as a bare `Vec<StackContainerDto>` plus a hand-managed `TableSelection`, rendered by a hand-rolled table + help bar. As a result, the Stacks > Containers screen lacked filter, sort, contextual filter help and the shared loading spinner, and its columns drifted from the Containers screen (no CPU/Memory), while it carried stack-level actions (Stop All / Start All / Remove All) that belong to the stack list.

**Decision**: embed a second `ListCore<StackContainerDto>` in `StackPresenter` (filter predicate on name/image, sort key on name) and render the screen through the shared `render_list()`/`ListViewSpec` with the same 7-column layout as the container list; the stack list keeps its own `ListCore<StackDto>`. The existing container stats subscription is extended to the active containers of the displayed stack, and `StackContainerDto` gains the pause/unpause/restart capabilities plus `runtime_stats` (`StackContainerState` mirrors `ContainerState`'s capability methods). Logs and details opened from the drill-down return to it via `logs_return_screen`/`details_return_screen` on `App`. Stack-level actions move to the stack list (`D` Remove All added there).

**Consequences**:

1. The two container screens share columns, chrome (filter-aware title, contextual help, spinner) and the full per-container action set (logs, details, exec, start/stop, pause, restart, delete, prune, add, filter, sort, live CPU/memory).
2. Filter, sort and selection on the stack containers screen survive refreshes (`ListCore::set_items` re-clamps selection).
3. `StackContainerState` (`01_domain/stack/state.rs`) gains `is_active`, `can_be_paused`, `can_be_unpaused`, `can_be_restarted`; `StackContainerDto` gains the matching `can_*` flags and `runtime_stats`.
4. `App` gains `logs_return_screen`/`details_return_screen` so `ContainerLogs`/`ContainerDetails` return to their origin screen.
5. Stack-level actions (`S`, `Ctrl+S`, `D`) are removed from the drill-down screen and `D` Remove All is added to the stack list with the existing confirmation dialog.

**Rationale**: extends ADR-002 to presenter sub-lists instead of duplicating list state a second time. Keeping the drill-down as a plain `Vec` would have re-created the exact drift ADR-002 eliminated (the two container screens diverging in columns, filter, sort and chrome). Composition keeps the presenter/view/actions triad and the inward dependency flow intact; the functional choices (which keys, which actions) are documented in `MANUAL.md` and the feature plan `docs/plans/stack_containers_homogeneity_2026-10-26.md`.

### ADR-004 — God object `App` split into per-feature `impl App` modules (2026-12-23)

**Status**: accepted

**Context**: `tui/app.rs` (4727 lines) and `tui/router.rs` (1576 lines, zero co-located tests) concentrated the whole presentation layer: the `Screen` state machine, six presenters, five action wrappers, async subscriptions, dialogs, per-screen handlers, `load_*`/drain methods and the full `render()` match. The app.rs/router.rs split was horizontal (two `impl App` blocks), not vertical by feature, and router.rs had no co-located tests. Every new feature made the file larger and riskier (audit finding, `docs/audit_global_2026-12-22.md`).

**Decision**: distribute `impl App` blocks into per-feature modules — `router.rs` (per-screen action handlers) and `app.rs` (use-case coordination: `load_*`, drains, `render_*_screen`) inside each feature directory, plus cross-feature behavior in `tui/common/` (`stats.rs`, `details.rs`, `overlays.rs`, `add_dialog.rs`, `filter.rs`, `clipboard.rs`, `menu.rs`, `breadcrumb.rs`, `format.rs`). `tui/app.rs` keeps only the composition root (`Screen`, `App`, `new`, event loop, dispatch) and `tui/router.rs` only the dispatch shell. Rust allows inherent impls in several modules of the same crate, so no field moves were needed; visibilities were widened to `pub(crate)` only where cross-module calls required it. Tests follow their methods into the owning module; shared fixtures live in `common/test_fixtures.rs` (`#[cfg(test)]`); render-integration and cross-feature tests stay in `app.rs`.

**Consequences**:

1. `app.rs`: 4727 → 1055 lines (335 of code); `router.rs`: 1576 → 158 lines.
2. Each feature owns its handler + coordination + render methods + their tests; `router.rs` gains co-located tests for the first time.
3. Behavior strictly unchanged: 685 tests pass before and after, verified by exhaustive byte-level comparison of moved code and tests against `main`.
4. `rules/presentation.md`, `CONTEXT.md` and this document updated to describe the new structure.

**Rationale**: the numbered layer-first layout (ADR-001) made layers visible; this ADR makes features visible inside the presentation layer, the same way ADR-002/003 made list state shared instead of duplicated. Composition via distributed `impl App` blocks was preferred over moving fields into sub-structs (phase 2, still open) because it keeps the diff mechanical, reviewable and revertible stage by stage. Plan: `docs/plans/app_god_object_2026-12-22.md`; PR: #53.
