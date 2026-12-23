# Plan : Découper le God object `App` (app.rs + router.rs) en modules verticaux par feature

Date : 2026-12-22 — Branche : `vibe/docs-audit-app-refactor-4efc83`
Finding d'origine : audit global `docs/audit_global_2026-12-22.md`, finding 🟡 #4.

## Objectif

Réduire `src/04_presentation/tui/app.rs` (4727 lignes : ~1327 de code + ~3400 de tests) et `src/04_presentation/tui/router.rs` (1576 lignes, zéro test co-localisé) à des coquilles de composition (~300-400 lignes chacune), en distribuant les méthodes `impl App` dans les modules de feature existants. Refactor **à comportement strictement identique** : aucun changement de keybinding, d'UX, de visibilité publique ou de logique.

## État des lieux (mesuré sur le code)

**`app.rs` (code, lignes 1-1327)** contient :
- Types : `Screen`, `AddDialogKind`, `AddDialog`, `App` (~35 champs, lignes 79-130), `PendingImagePull`, `PendingFileOp`, `PendingFileOpKind`.
- Fonctions libres : `record_cleanup_error`, `finalize_run_result`, `format_bytes` (1312), `CwdGuard` (1332).
- `impl App` : `new`, `run`/`run_inner` (boucle d'événements), `render` (346 lignes, 299-645), `breadcrumb_segments`, 9 méthodes `load_*`/`refresh_*`, `toggle/pause/restart_container`, subscription stats (`refresh_container_stats_subscription`, `stop_container_stats_subscription`, drain), image pull (`drain_image_pull`, `finish_pending_container_create`, `take_pending_image_pull`), file ops (`drain_file_ops`, `drain_file_copy`, `take_pending_file_op`), exec (7 méthodes, 1151-1262), `apply_details_selection`.
- Module de tests lignes 1328-4727 : **83 tests** qui couvrent à la fois app.rs **et** router.rs.

**`router.rs` (1576 lignes, aucun `#[cfg(test)]`)** contient :
- `handle_action` : dispatch maître avec précédence des overlays (~140 lignes).
- 12 handlers par écran (`handle_main_menu_action`, `handle_container_list_action`, `handle_container_logs_action`, `handle_container_explorer_action`, `handle_details_action` — partagé par 4 écrans détails —, `handle_volume_list_action`, `handle_image_list_action`, `handle_image_details_action`, `handle_network_list_action`, `handle_network_details_action`, `handle_stack_list_action`, `handle_stack_containers_action`).
- `execute_confirm_action` (~224 lignes, 742-966).
- Gestion filter/clipboard input : `handle_filter_key`, `active_filter_mut`, `copy_input_value`, `handle_input_clipboard_key`.
- Add dialog : `handle_add_dialog_key`, `handle_add_dialog_action`, `confirm_add_dialog`, `start_image_pull`, `start_container_pull_then_create`, `start_image_pull_for_create`, `is_add_dialog_submitting`.
- Explorer : `start_explorer_listing`, `start_file_view`, `start_copy_to_host`.
- `current_help_text`, `has_modal_overlay`.

## Décisions d'architecture

- **D1 : Split vertical par feature via des blocs `impl App` distribués dans les modules existants** — Rust autorise les implémentations inhérentes dans plusieurs modules d'un même crate ; le précédent existe déjà (app.rs et router.rs sont tous deux des `impl App`). Chaque feature récupère son handler + ses méthodes `load_*` + ses tests dans son dossier existant (`container/`, `image/`, …). Alternative rejetée : extraction immédiate de composants avec déplacement de champs — diff trop large, contraire à la règle « diff minimal », et `App` porte de l'état transverse (overlays évalués avant les handlers d'écran) qui resterait de toute façon partagé.
- **D2 : Les tests suivent le code** — chaque méthode déplacée emmène ses tests dans le module cible, restaurant la règle de co-localisation (router.rs n'a aujourd'hui aucun test à lui). Les fixtures partagées du module de test d'app.rs (`make_container_dto`, `build_app`, `render_app`, …) sont extraites dans un module de support `#[cfg(test)]` réutilisable avant les déplacements.
- **D3 : Préservation stricte de l'API publique** — les suites IT de `tests/` consomment `App` via le crate public (`tests/common/mod.rs::build_app`) ; les méthodes appelées depuis l'externe doivent rester `pub`, les `pub(crate)` peuvent être ajustées librement. Vérifié par `cargo test` complet à chaque étape.
- **D4 : Réutiliser les modules existants plutôt que créer une hiérarchie parallèle** — exec → `exec.rs` (existe), confirmation → `confirm.rs` (existe), breadcrumb → `common/breadcrumb.rs` (existe), filter/input → `common/input.rs` + `common/filter.rs` (existent). Seuls nouveaux fichiers : `*/router.rs` et `*/app.rs` dans les dossiers de feature, et `common/stats.rs` pour la subscription stats partagée entre les écrans Containers et Stacks.
- **D5 : Étapes atomiques, repo compilable et tests verts à chaque étape** — ordre du moins couplé au plus couplé ; chaque étape fait l'objet d'un commit séparé pour faciliter la review et le revert.
- **D6 : La réduction des ~35 champs de `App` (extraction de groupes d'état type `OverlayState`, `PendingOps`) est une phase 2** — hors de cette livraison, à planifier séparément une fois le split vertical effectué.

## Étapes

1. **Fixtures de test partagées + utilitaires** — fichiers : `app.rs` (extraction des fixtures `make_*`, `build_app`, `render_app` dans un module `#[cfg(test)]` partagé, ex. `common/test_fixtures.rs`), `format_bytes` → `common/widgets.rs` (ou nouveau `common/format.rs`), `breadcrumb_segments` → `common/breadcrumb.rs`, méthodes exec (`selected_exec_target`, `open_exec_shell_dialog`, `handle_exec_shell_action`, `execute_pending_exec`, `run_exec_command`, `suspend_tui`, `resume_tui`, `CwdGuard`) → `exec.rs` en `impl App` — vérification : `cargo fmt && cargo clippy --all-targets -- -D warnings && cargo test`.
2. **Router vertical : batch container** — fichiers : `container/router.rs` (nouveau) reçoit `handle_container_list_action`, `handle_container_logs_action`, `handle_container_explorer_action`, `start_explorer_listing`, `start_file_view`, `start_copy_to_host` + leurs tests ; `router.rs` perd d'autant — vérification : `cargo test container` puis `cargo test` complet.
3. **Router vertical : batch image/volume/network/stack/menu** — fichiers : `image/router.rs`, `volume/router.rs`, `network/router.rs`, `stack/router.rs` (nouveaux), `common/menu.rs` pour `handle_main_menu_action` + tests associés — vérification : `cargo test` complet.
4. **Router transverse : confirm, filter/input, add dialog** — fichiers : `execute_confirm_action` → `confirm.rs` ; `handle_filter_key`, `active_filter_mut`, `copy_input_value`, `handle_input_clipboard_key` → `common/input.rs`/`common/filter.rs` ; handlers add dialog + `is_add_dialog_submitting` → `common/input.rs` ou nouveau `common/add_dialog.rs`. `handle_details_action` (partagé par 4 écrans) reste dans la coquille `router.rs` ou part dans `common/details.rs` — trancher à l'étape selon le volume. `router.rs` réduit à : `handle_action` (dispatch + précédence overlays), `current_help_text`, `has_modal_overlay` (~200 lignes) — vérification : `cargo test` complet + suites IT `tests/*_ui.rs`.
5. **Méthodes `load_*`/`actions` d'app.rs vers les features** — fichiers : `container/app.rs` (nouveau) reçoit `load_containers`, `load_container_details`, `load_container_logs*`, `toggle/pause/restart_container`, `set_container_list_loading`, `refresh_stack_containers`, drains file ops ; `image/app.rs` reçoit `load_images`, `drain_image_pull`, `finish_pending_container_create`, `take_pending_image_pull` ; `volume/app.rs`, `network/app.rs`, `stack/app.rs` reçoivent leurs `load_*` ; subscription stats → `common/stats.rs` (partagée Containers/Stacks) — vérification : `cargo test` complet.
6. **Affiner `render()`** — fichiers : `app.rs` (les 346 lignes du `match &self.screen` : extraire la logique inline de chaque branche vers les `view.rs` de feature — barre de recherche de logs, overlay sélection détails, progression pull image, rendu add dialog) ; `apply_details_selection` → module `common` dédié (sélection transverse aux écrans détails) — vérification : `cargo test` complet + suites IT de rendu (`tests/breadcrumb_ui.rs`, `tests/action_bar_ui.rs`, etc., qui assertent le buffer `TestBackend`).
7. **État cible** — `app.rs` ~300-400 lignes : enum `Screen`, struct `App`, `new()`, `run`/`run_inner`, dispatch `render` et `handle_action` minces. `router.rs` ~200 lignes : dispatch + overlays. Chaque feature possède son triade enrichie : `presenter.rs` / `view.rs` / `actions.rs` / `router.rs` / `app.rs` + tests co-localisés. Quality gate complet : `cargo fmt`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, `cargo build`.

## Risques et mitigations

- **Fixtures de test couplées** : les 83 tests d'app.rs partagent `make_*`/`build_app` ; un déplacement de test sans la fixture casse la compilation → étape 1 dédiée à l'extraction des fixtures avant tout déplacement de test, et déplacements par batch avec `cargo test` à chaque batch.
- **Visibilité publique cassée pour les IT** : les suites `tests/` appellent des méthodes `pub` d'`App` → D3 : inventaire des méthodes appelées depuis `tests/` avant l'étape 2, et vérification `cargo test --tests` systématique.
- **Conflits de merge avec le travail de feature en cours** → une PR par étape (ou deux), branche dédiée, stages petits et réversibles.
- **Dérive comportementale silencieuse** → D3 : zéro changement de logique, uniquement du déplacement de code ; les 83 tests unitaires + 62 IT existantes sont la filet de sécurité ; toute modification de logique détectée en review = rejet de l'étape.
- **Imports circulaires entre modules de feature** (ex. stack important container) → les modules importent `App` depuis `app.rs` et les DTO depuis `02_application`, jamais entre features ; le cas stack→container existe déjàvia les DTO et reste inchangé.

## Hors périmètre

- Tout changement de comportement, keybinding, UX ou texte d'aide.
- La réduction des champs de `App` (phase 2, D6).
- Les findings 🔴 de l'audit (socket Windows #1, imports domain dans les vues #2, `chrono` domain #3) — trackés séparément dans `docs/audit_global_2026-12-22.md`.
- Les findings 🟡 #5 à #9 (N+1 réseau, skip silencieux, errors aplaties, stats refresh, HOME Windows).
