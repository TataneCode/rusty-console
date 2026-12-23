# Audit global : rusty-console

Date : 2026-12-22 — Branche : `vibe/docs-audit-app-refactor-4efc83` — Périmètre : projet entier (lecture seule)

Méthode : lecture de `AGENTS.md`, `CONTEXT.md`, `ARCHITECTURE.md`, `rules/`, `Cargo.toml`, inspection du code (`grep` imports inter-couches, `unwrap`/`expect` hors tests, structure de `app.rs`/`router.rs`), exécution de `cargo test` (696 tests verts). `cargo clippy` n'a pas pu tourner (composant non installé dans le sandbox d'audit).

## Synthèse

Le projet est **sain et bien outillé** : vraie architecture DDD 4 couches avec flux inward respecté (aucun import inverse détecté), 696 tests verts (634 lib + 62 IT), `unwrap`/`expect` quasi absents hors tests (5 occurrences), ADRs tenus à jour, releases automatisées. Les problèmes ne sont pas dans le code de base mais dans **trois écarts entre les règles écrites et le code réel**, un **God object `App`** qui concentre tout le risque de dérive, et un **positionnement fonctionnel** qui accuse des manques face aux outils établis (lazydocker, Portainer, ctop, dive).

## Findings

| # | Sévérité | Localisation | Finding | Suggestion |
|---|---|---|---|---|
| 1 | 🔴 | `src/03_infrastructure/docker/client.rs:4,25` + `src/04_presentation/tui/exec.rs` | **Socket Docker en dur `unix:///var/run/docker.sock`** alors qu'un build Windows est shippé (`.github/workflows/release.yml:23`, `wix/main.wxs`). `connect_with_socket_defaults()` ignore `DOCKER_HOST`, les contexts Docker, le rootless (`/run/user/1000/docker.sock`) et le npipe Windows. L'exec shell out `docker --host unix:///var/run/docker.sock` ne peut fonctionner ni sur Windows ni en rootless. `cli_host()` retourne `&'static str` — le type lui-même encode le hardcoding. | Détecter le host au démarrage (variable `DOCKER_HOST`, puis defaults plateforme via `connect_with_local_defaults()`), passer une `String` configurée, et soit corriger soit retirer le build Windows de la release tant que ce n'est pas supporté. |
| 2 | 🔴 | `src/04_presentation/tui/container/view.rs:2`, `src/04_presentation/tui/stack/view.rs:2` | **Violation de `rules/presentation.md`** (« Importer `01_domain` directement » interdit) : les vues importent `ContainerState`, `FileKind`, `StackContainerState` depuis le domain. L'UI voit donc des types domain et pas uniquement des DTO — un renommage domain casse la présentation. | Porter ces enums dans les DTO (ou des enums de présentation dédiés) et mapper dans `02_application/*/mapper.rs`. |
| 3 | 🔴 | `src/01_domain/*/entity.rs` (4 fichiers) vs `rules/domain.md` règle 1 | **`chrono` dans le domain** alors que la règle écrit « zéro crate externe — pas de dépendance, même pas `serde` ou `chrono` ». `ARCHITECTURE.md` et `TECHNOLOGIES.md` documentent l'écart comme accepté, mais `rules/domain.md` — présenté comme source de vérité — dit le contraire. | Trancher : soit assouplir la règle 1 (recommandé : timestamps = data inerte, acceptable) et aligner `rules/domain.md`, soit remplacer `DateTime<Utc>` par un timestamp `i64` en domain et convertir en application. |
| 4 | 🟡 | `src/04_presentation/tui/app.rs:79-130` + `router.rs` (1576 lignes, **zéro test co-localisé**) | **God object `App`** : ~35 champs cumulant state machine d'écrans, 6 presenters, 5 actions, subscriptions async (stats, pull, file ops), dialogs, sélection souris. Le split app.rs/router.rs est horizontal (deux `impl App`) pas vertical par feature. Les tests de `router.rs` vivent dans `app.rs` (lignes 1328→4727, ~3400 lignes, 83 tests) — entorse à la règle de co-localisation. | Découper verticalement : un module par écran qui possède son handler + ses tests, `App` réduit à la composition racine. Voir le plan dédié : `docs/plans/app_god_object_2026-12-22.md`. |
| 5 | 🟡 | `src/03_infrastructure/docker/network/adapter.rs:67` | **N+1 API** : chaque `list_networks` appelle `inspect_network` par réseau pour enrichir IPAM/conteneurs. Lent dès qu'un hôte a beaucoup de réseaux, et refait à chaque refresh. | Charger la liste légère, et n'inspecter que le réseau dont on ouvre le détail (lazy loading) — l'écran détail existe déjà. |
| 6 | 🟡 | `src/03_infrastructure/docker/container/mapper.rs:102,236` (règle documentée `rules/infrastructure.md` #3) | **Skip silencieux des réponses Docker malformées** (`filter_map`) : un conteneur malformé disparaît de l'UI sans trace. Choix défendable mais sans observabilité — et le projet n'a **aucun crate de log/tracing**. | Ajouter `tracing` + un log au moment du skip ; un fichier de log minimal changerait tout pour le debugging d'une TUI. |
| 7 | 🟡 | `src/04_presentation/tui/app.rs:960` (et similaires) | **Chaîne d'erreurs typée défaite au dernier mile** : `PopupMessage::Error(error.to_string())` aplatit `DomainError → AppError → InfraError` en `String`. Tout le soin des couches précédentes est perdu à l'affichage. | Garder une variante typée dans `PopupMessage` (au minimum `AppError`) et formater au rendu. |
| 8 | 🟡 | `src/04_presentation/tui/app.rs:917-968` | **Stats : tear-down/re-subscribe à chaque refresh** (`stop` puis `subscribe_stats` recrée le stream). Churn de connexions sur le daemon, stats qui clignotent à la navigation. | Conserver la subscription et ne la réconcilier que quand l'ensemble des IDs actifs change. |
| 9 | 🟡 | `src/03_infrastructure/docker/image/pull.rs:64` | **Auth registry via `std::env::var_os("HOME")`** : sur Windows `HOME` est souvent absent → pull avec credentials cassé (rappelle le finding #1 : le support Windows est de façade). | Utiliser `dirs::home_dir()` ou `USERPROFILE` en fallback. |
| 10 | 🟢 | `rules/quality.md:8` (« 297+ »), `CONTEXT.md:78` (« ~518 »), `ARCHITECTURE.md:214` (« 498 »), `rules/infrastructure.md` (« Bollard 0.18 » alors que `Cargo.toml` = 0.21) | **Dérive documentaire chiffrée** : le compte réel est 696 tests. Les sources de vérité se contredisent entre elles. | Automatiser le compte dans la CI ou dater ces mentions ; corriger la référence Bollard. |
| 11 | 🟢 | `src/04_presentation/tui/app.rs:1312-1345` | `format_bytes` et `CwdGuard` (utilitaires) noyés au milieu du God file. | Déplacer dans `common/` (traité par le plan de refactoring, étape 1). |
| 12 | 🟢 | `Cargo.toml` | `anyhow` ne sert que 2 lignes dans `main.rs`. Toléré par les règles (« réservé au bord de main »), mais remplaçable par le type d'erreur typé + `ExitCode`. | À trancher lors d'un prochain passage ; pas urgent. |

- 🔴 bloquant (viole les règles, bug, trou de test sur logique métier)
- 🟡 important (dette, pattern contourné, lisibilité)
- 🟢 mineur (style, nommage, doc)

## Bonnes pratiques observées

- **Architecture réellement tenue** : zéro import inverse détecté entre couches ; `anyhow` confiné à `main.rs` ; seule l'infrastructure connaît `bollard`.
- **ADR-002/003 (`ListCore<TItem>`)** : exemple de refactor piloté par la dette réelle (drift constaté entre presenters), avec composition plutôt que trait — le bon idiome Rust, documenté et mesuré.
- **Qualité** : 696 tests, CI stricte (`fmt`, `clippy -D warnings`, MSRV), releases 100 % automatisées avec notes générées.
- **UX soignée** : confirmations sur actions destructrices, dialogs bloquants pendant les opérations async, homogénéité des écrans (breadcrumb, action bar, help popup `Space`).
- **Documentation exceptional** pour un projet de cette taille : `CONTEXT.md` en map de navigation, matrice de scénarios de test, manuel utilisateur.

## Pistes d'amélioration vs outils existants

**Vs lazydocker** (comparaison TUI la plus directe) :
- **Aucun support multi-hôte / remote** : lazydocker honore `DOCKER_HOST` ; rusty-console est cloué au socket local (finding #1). Gap n°1.
- **Aucun fichier de configuration** : pas de keybindings remappables, thème, intervalle de refresh ou commandes custom (lazydocker a `config.yml`). Tout est en dur dans `keys.rs`/`resources.rs`.
- En faveur de rusty-console : explorateur de fichiers dans le conteneur, clipboard, drill-down stacks homogénéisé.

**Vs Portainer** (référence web) :
- Portainer gère **plusieurs endpoints, du RBAC, des registries, des templates, un éditeur Compose avec déploiement**. rusty-console détecte les stacks par label `com.docker.compose.project` mais ne sait **ni éditer ni déployer un Compose** — le « Stack » est un regroupement, pas un cycle de vie.
- **Création de conteneur limitée à 3 champs** vs le formulaire complet de Portainer ou les flags de `docker run`.

**Vs ctop** : ctop affiche les métriques temps réel de **tous** les conteneurs dans une vue unique triable. rusty-console ne subscribe qu'aux conteneurs actifs de l'écran courant, avec reconstruction du stream à chaque refresh (finding #8).

**Vs dive** : aucune analyse d'image (layers, taille par couche).

**Vs k9s** (référence TUI power-user, bien que Kubernetes) : palette de commandes, plugins, filtres persistants. Le popup `Space` existant est le prolongement naturel vers une command palette fuzzy.

**Vs docker CLI** : l'exec délègue au binaire `docker` externe (finding #1) — dépendance à un binaire tiers, limité à `sh`/`bash`. bollard expose `create_exec`/`start_exec` : une implémentation native supprimerait la dépendance et le hardcoding du host. Le revert `3743e59` suggère une exploration passée — ça vaut un ADR explicatif.

## Non vérifié / risque restant

- Le comportement réel sur Windows et en rootless (pas de daemon de test dans le sandbox d'audit) — le finding #1 est déduit du code, pas reproduit.
- `cargo clippy` non exécuté (composant absent) ; les 696 tests passent.
- Risque structurel principal : la dette du God object `App` rend chaque nouvelle feature plus coûteuse et plus risquée — chantier n°1, traité par `docs/plans/app_god_object_2026-12-22.md`.
