# Révision README / Cargo et UI web

- **Date** : 2026-11-30
- **Branche** : `main`

## Contexte et objectif

Clarifier le positionnement du template (fork seul, plus de dépendance git), alléger `Cargo.toml` / README, puis simplifier la page de chat (`web/`) jusqu’à un CSS/JS minimal aligné sur l’API Rust.

## Changements effectués

### README : fork seul, textes et API alignés

- **Pourquoi** : le mode « dépendance git » n’est plus une cible ; le README doit coller au code (features, modules, jeton vs clé API, rôle des outils MCP).
- **Lien avec le reste** : `examples/readme.rs` reste le miroir compilé des extraits ; `memoire/` a été resynchronisé sur l’API web réelle (`POST /api/chat` privé, composition `assets` / `chat_router` / `confine` / `serve`).
- **Fichiers** :
  - `README.md`
  - `examples/readme.rs`
  - `memoire/ARCHITECTURE.md`
  - `memoire/CONVENTIONS.md`
- **Commits** :
  - `revision README.md`
  - `Update README.md to clarify feature descriptions and module contents`
  - `Aligner memoire/ sur l’API web réelle et le README actuel.`

### Cargo : async natif et deps de test réduites

- **Pourquoi** : `async-trait` inutile avec RPITIT ; `reqwest` / `tokio` en double dans les dev-deps ; `[workspace]` superflu.
- **Lien avec le reste** : `web::Responder` en RPITIT ; README / exemple sans `async_trait` ; lockfile allégé.
- **Fichiers** :
  - `Cargo.toml`
  - `Cargo.lock`
  - `README.md`
  - `examples/readme.rs`
  - `src/web.rs`
  - `memoire/CONVENTIONS.md`
- **Commit** : `Élaguer Cargo.toml : async natif, deps de dev redondantes.`

### UI web : page chat minimale

- **Pourquoi** : HTML/CSS/JS trop chargés pour un outil local mono-utilisateur ; retirer ARIA/roles, simplifier erreurs/`fetch`, style léger sans surcharge, pas de gestion bfcache/reload.
- **Lien avec le reste** : contrat `POST ./api/chat` inchangé ; assets toujours via `ui::ASSETS` / `include_str!` (rebuild Cargo pour le serveur Rust ; `python -m http.server` sert les fichiers à chaud).
- **Fichiers** :
  - `web/index.html`
  - `web/app.css`
  - `web/app.js`
- **Commit** : `revision UI`
