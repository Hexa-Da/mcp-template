# Recentrer mcp-template sur le serveur MCP

- **Date** : 2026-12-04
- **Branche** : `main`

## Contexte et objectif

Clarifier le trajet chat → Copilot → MCP → API EdiThor, puis décider du rôle du template face, à un éventuel service MCP Rust autonome, et aux objectifs perso (Rust, MCP, pont pro/perso, réemploi). Conclusion : recentrer ce repo sur un noyau plus petit (serveur MCP + client de test), sans chat web.

## Changements effectués

### Schémas et cadrage agent-edithor / Code Mode

- **Pourquoi** : cartographier le runtime actuel (iframe → `:8765` → Copilot → MCP `:8766` → API JWT) et ce que change l’exposition MCP ; Code Mode (Cloudflare) = couche agent/sandbox au-dessus du MCP, pas un remplaçant d'un MCP.
- **Lien avec le reste** : `AGENT_EDITHOR.md` reste l’annexe produit ; expo sous-réseau Orange et Code Mode hors scope immédiat ; piste préférée long terme = service MCP Rust autonome, sans mener l’expo réseau pour le moment.
- **Fichiers** :
  - `AGENT_EDITHOR.md`
  - `Schema.jpg`

### Ménage template : retrait chat web / features `ui` `web`

- **Pourquoi** : le chat et `Responder` tiraient le template vers un mini produit agent, alors que les objectifs du repo (formation Rust/MCP, réemploi multi-agents/APIs, pont GitHub) cible plutôt un socle serveur fondamental.
- **Lien avec le reste** : garder `mcp` + `Toolbox` pour le test bout-en-bout ; clients IDE/agents hors socle.
- **Fichiers** :
  - `src/lib.rs`, `Cargo.toml`, `README.md`, `examples/readme.rs`
  - `memoire/PROJET.md`, `memoire/CONVENTIONS.md`, `memoire/ARCHITECTURE.md`
  - suppression `src/ui.rs`, `src/web.rs`, `web/`
- **Commit** : `Retirer le chat web et recentrer le template sur le serveur MCP.`
