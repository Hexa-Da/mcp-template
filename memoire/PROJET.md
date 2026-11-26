# mcp-template — Contexte projet pour agent IA

## But du projet

Template Rust **MCP d'abord**, à **forker** (presque comme une lib : API publique petite et documentée, sans promesse de stabilité) pour mettre un serveur et un client MCP devant l'API de n'importe quelle application, avec une page de chat facultative pour utiliser les outils, et une explication simple pour y brancher un agent. Le projet vise le minimum d'hypothèses : un fork ajoute ses outils, pas des concepts.

- **cœur MCP** : `Toolbox` (sélection d'outils), client `mcp`, serveur `mcp_server` en loopback derrière un seul jeton bearer ;
- **interface web** (`ui`, `web`) : page de chat minimale (HTML/CSS/JS purs, sans framework ni build) et son serveur, pour un seul utilisateur local, sans login ;
- **agent** : aucun n'est fourni. Le README explique la boucle à écrire derrière `web::Responder`.

L'application fournit ses outils (qui appellent son API avec la clé de service qu'elle détient) et son agent. Le socle ne connaît jamais l'API de l'application. Le serveur MCP est créé et hébergé par l'application elle-même : le client reste donc en loopback, en HTTP simple.

## Stack technique

| Couche          | Technologie |
| --------------- | ----------- |
| Backend         | Rust édition 2024 ; `axum` 0.8, `tokio`, `rmcp` 3.11 (client + serveur MCP, streamable HTTP) |
| Base de données | Aucune |
| Frontend        | `web/` : HTML, CSS, JS (modules ES) sans framework ni build ; seule dépendance embarquée : `markdown-it` (vendored) |
| Tests           | `cargo test --features web,server` : tests unitaires en ligne, test de bout en bout `tests/mcp_bout_en_bout.rs` (loopback, outil factice), compilation de `examples/readme.rs` |
| Build           | `cargo` ; features Cargo par brique, aucune par défaut ; assets web compilés dans le binaire via `include_str!` |

## Concepts métier essentiels

- **Toolbox** : sélection explicite d'outils d'un serveur MCP ; seuls ces outils sont appelables et exposés au modèle (`names()`, `tools()` pour les décrire au modèle).
- **Brique (feature Cargo)** : `mcp`, `server`, `ui`, `web`. Chaque application ne compile que ce qu'elle utilise.
- **Deux identités distinctes** : le jeton MCP (client vers serveur MCP, géré par le socle : `mcp_server::new_token`) et la clé de l'API (serveur MCP vers API, tenue par les outils, jamais vue du socle). Un seul jeton MCP : pas de notion d'appelant ni de session dans le socle.
- **Responder** : trait `web::Responder` (`reply(&self, prompt)`), l'agent derrière le chat ; il garde lui-même sa conversation et ses appels à son modèle.
- **Point d'extension applicatif** : outils `rmcp` et `Responder`. Le README est le guide d'usage ; `examples/readme.rs` en est la copie compilée, jamais lancée.
