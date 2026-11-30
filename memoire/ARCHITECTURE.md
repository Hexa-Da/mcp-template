# mcp-template — Architecture détaillée

## Frontière générique / applicatif

Le crate `mcp-template` ne contient aucune connaissance d'une API métier. Tout ce qui est propre à une application vit dans l'application (le fork), jamais dans `src/` :

| Côté socle (`src/`, `web/`)                                          | Côté application (le fork, cf. README) |
| -------------------------------------------------------------------- | -------------------------------------- |
| Toolbox, client et serveur MCP (un jeton), serveur web, page de chat | Outils MCP (`rmcp`) et clé de l'API, agent (`web::Responder`) |

## Modules et features

Chaque module est derrière une feature Cargo (voir `Cargo.toml` et `src/lib.rs`) ; `default = []`. Dépendances entre features : `server` = `mcp` + `rmcp/server` ; `web` = `ui`.

| Module          | Feature  | Rôle |
| --------------- | -------- | ---- |
| `lib.rs`        | (base)   | `Toolbox` (découverte/sélection d'outils MCP, `call`, `call_text`, `names`, `tools`), `TextReply` (texte seul vers le modèle) |
| `mcp.rs`        | `mcp`    | Client MCP vers une URL loopback avec bearer ; la validation d'adresse (`loopback_url`) est interne au crate |
| `mcp_server.rs` | `server` | Serveur MCP ; `bind` impose le loopback ; un seul jeton (`new_token`, comparaison à temps constant) ; jeton vide = personne n'entre |
| `ui.rs`         | `ui`     | `ASSETS` : fichiers de `web/` embarqués (`include_str!`, rebuild pour voir un edit) + `CONTENT_SECURITY_POLICY` |
| `web.rs`        | `web`    | Compose `assets` + `chat_router` + `confine` + `serve` ; trait `Responder` ; gardes Host/Origin, CSP, limites |

Hors de `src/` : `tests/mcp_bout_en_bout.rs` (feature `server`) fait passer un appel par le vrai serveur, le vrai client et la `Toolbox` ; `examples/readme.rs` (features `web`, `server`) reprend les extraits du README, compilé par `cargo test`, jamais lancé. Leurs dépendances (`reqwest`, `schemars`, `rmcp` avec macros) sont des dev-dependencies.

## Flux d'un message (avec le web et un agent)

1. Le navigateur POST `{"message"}` sur `api/chat` (chemin relatif à la page).
2. Handler privé de `POST /api/chat` : validation (non vide, taille max) → un seul tour à la fois (`try_lock`, sinon 409) → `Responder::reply` avec délai.
3. L'agent appelle les outils MCP sélectionnés via la `Toolbox` ; le serveur MCP vérifie le jeton et exécute l'outil de l'application, qui appelle l'API avec sa clé.
4. Réponse `{"message"}` ou `{"error"}` avec statut non 2xx. Échec ou délai : erreur affichée, la reprise de la conversation est l'affaire de l'agent.

## Invariants de sécurité (ne pas régresser en fork)

- `mcp_server::bind`, `web::serve` et `McpConnection` n'utilisent que le loopback (le serveur MCP est le nôtre) ; le web refuse tout Host/Origin hors de son origine loopback. `mcp_server::serve` accepte n'importe quel listener : l'exposition réseau est alors à la charge de l'application.
- Le serveur MCP n'accepte que le jeton qu'on lui donne ; sans jeton valide, aucun outil ne s'exécute.
- L'outil appelé doit être dans la sélection ; seul le texte des résultats MCP va au modèle.
- Le socle ne valide pas les paramètres des outils et ne restreint pas ce que la clé de l'API permet : c'est l'outil qui le fait (cf. README, section outils).
- Aucun code en ligne dans la page (CSP `default-src 'self'`) ; Markdown rendu sans HTML brut ni images.

## Page de chat (`web/`)

Contrat unique avec le back : `POST ./api/chat` `{"message"}` → `{"message"}` ou `{"error"}`. Tout fichier ajouté dans `web/` doit être déclaré dans `ui::ASSETS` (sinon non servi) ; le test de `ui.rs` vérifie que chaque référence locale est servie.
