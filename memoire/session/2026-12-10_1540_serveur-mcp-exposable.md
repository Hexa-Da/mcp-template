# Serveur MCP exposable

- **Date** : 2026-12-10
- **Branche** : `main`

## Contexte et objectif

Recadrer le template comme serveur MCP pouvant être exposé (Internet derrière reverse proxy) sans grossir le socle u template : un seul modèle `TcpListener` → `serve`, tests locaux conservés via loopback / `McpConnection`.

## Changements effectués

### Mode réseau documenté et API légère

- **Pourquoi** : le README présentait surtout `bind` loopback ; l’exposition existait déjà via `serve` mais restait secondaire.
- **Lien avec le reste** : même contrat pour essai local (`127.0.0.1`) et exposition (`0.0.0.0`) ; `mcp` reste le client de test.
- **Fichiers** :
  - `README.md`
  - `examples/readme.rs`
  - `src/mcp_server.rs` (`MCP_PATH` public)
  - `src/mcp.rs`
  - `src/lib.rs`
  - `Cargo.toml` (commentaires features)
  - `memoire/ARCHITECTURE.md`
  - `memoire/PROJET.md`
- **Commit** : `docs: recadrer le serveur MCP en mode réseau natif exposable`
