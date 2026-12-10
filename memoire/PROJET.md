# mcp-template — Contexte projet pour agent IA

## But du projet

Template Rust **MCP d'abord**, à **forker** (presque comme une lib : API publique petite et documentée, sans promesse de stabilité) pour un **serveur MCP** devant l'API de n'importe quelle application — localement ou exposé. Le projet vise le minimum d'hypothèses : un fork ajoute ses outils, pas des concepts. Aucun agent ni chat n'est fourni. (← [session](session/2026-12-10_1540_serveur-mcp-exposable.md), [noyau](session/2026-12-04_2058_noyau-mcp-serveur.md))

- **cœur MCP** : `Toolbox` (sélection d'outils), client `mcp` (tests loopback), serveur `mcp_server` en mode réseau natif (`serve` + `TcpListener`, local ou exposé) derrière un seul jeton bearer ; `bind` = raccourci loopback ;
- **clients** : IDE, autre agent, ou le client de test du crate ; le socle n'impose aucun modèle.

L'application fournit ses outils (qui appellent son API avec la clé qu'elle détient). Le socle ne connaît jamais l'API de l'application. Le serveur est hébergé par l'application ; TLS / reverse proxy hors socle si exposition Internet.

## Stack technique

| Couche          | Technologie |
| --------------- | ----------- |
| Backend         | Rust édition 2024 ; `axum` 0.8, `tokio`, `rmcp` 3.11 (client + serveur MCP, streamable HTTP) |
| Base de données | Aucune |
| Frontend        | Aucun |
| Tests           | `cargo test --features server` : tests unitaires en ligne, test de bout en bout `tests/mcp_bout_en_bout.rs` (loopback, outil factice), compilation de `examples/readme.rs` |
| Build           | `cargo` ; features Cargo `mcp` et `server`, aucune par défaut |

## Concepts métier essentiels

- **Toolbox** : sélection explicite d'outils d'un serveur MCP ; seuls ces outils sont appelables et exposés au modèle (`names()`, `tools()` pour les décrire au modèle).
- **Brique (feature Cargo)** : `mcp`, `server`. Chaque application ne compile que ce qu'elle utilise.
- **Deux identités distinctes** : le jeton MCP (client vers serveur MCP, géré par le socle : `mcp_server::new_token`) et la clé de l'API (serveur MCP vers API, tenue par les outils, jamais vue du socle). Un seul jeton MCP : pas de notion d'appelant ni de session dans le socle.
- **Point d'extension applicatif** : outils `rmcp`. Le README est le guide d'usage ; `examples/readme.rs` en est la copie compilée, jamais lancée.
