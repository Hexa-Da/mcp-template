# mcp-template — Architecture détaillée

## Frontière générique / applicatif

Le crate `mcp-template` ne contient aucune connaissance d'une API métier. Tout ce qui est propre à une application vit dans l'application (le fork), jamais dans `src/` :

| Côté socle (`src/`) | Côté application (le fork, cf. README) |
| ------------------- | -------------------------------------- |
| Toolbox, client et serveur MCP (un jeton) | Outils MCP (`rmcp`) et clé de l'API ; clients agents hors socle |

Le chat web (`ui`/`web`/`Responder`) a été retiré du template : le socle enseigne le serveur MCP réutilisable, pas un mini produit agent. (← [session](session/2026-12-04_2058_noyau-mcp-serveur.md))

## Quand le serveur MCP se justifie (fork / produit)

Indépendance LLM + contrôle des outils = une **frontière d’outils** (`Toolbox` / trait `list_tools`+`call_tool`), pas automatiquement un bus HTTP MCP. (← [session](session/2026-12-02_2344_agent-edithor-mcp-pertinence.md))

- **Same-process** (agent + client MCP + serveur MCP dans un seul binaire, serveur non exposé) : MCP n’apporte guère plus qu’un trait local ; le gain réel est héritage du template + option future.
- **Justification d’architecture du serveur MCP** : intention réelle d’**exposer** les tools à un autre client (IDE, autre agent) ou de **séparer** process tools / process agent.
- **Intégration dans une appli hôte (fat JAR, etc.)** : livrer un **artefact natif** (zip versionné), spawn/proxy par l’hôte ; ne pas fusionner le runtime LLM dans le classpath Java. Détail produit : [`AGENT_EDITHOR.md`](../AGENT_EDITHOR.md).
- **Exposer n’impose pas de séparer** : pour un client MCP de la même machine, le monolithe suffit — port fixe en loopback, et ouverture de session par une route HTTP hors de la route MCP protégée (un tool ne peut pas précéder l’authentification).
- **Si les process doivent être distincts** : séparer les *rôles* (serveur MCP+tools vs chat+adaptateur LLM en *client* vs hôte) ; un workspace à deux binaires suffit souvent — pas trois repos Git par défaut. Le coût du split runtime est auth/JWT cross-process et orchestration hôte, pas la réécriture des tools.

## Produit dérivé de référence

`agent-edithor` est le premier produit issu de ce template (dépôt autonome, plus de dépendance Cargo vers ce crate). Voir [`AGENT_EDITHOR.md`](../AGENT_EDITHOR.md). (← [session](session/2026-12-02_2344_agent-edithor-mcp-pertinence.md))

## Modules et features

Chaque module est derrière une feature Cargo (voir `Cargo.toml` et `src/lib.rs`) ; `default = []`. Dépendance : `server` = `mcp` + `rmcp/server`.

| Module          | Feature  | Rôle |
| --------------- | -------- | ---- |
| `lib.rs`        | (base)   | `Toolbox` (découverte/sélection d'outils MCP, `call`, `call_text`, `names`, `tools`), `TextReply` (texte seul vers le modèle) |
| `mcp.rs`        | `mcp`    | Client MCP de **test** vers une URL loopback avec bearer ; la validation d'adresse (`loopback_url`) est interne au crate |
| `mcp_server.rs` | `server` | Serveur MCP réseau natif ; `serve`/`router` + tout `TcpListener` ; `MCP_PATH` ; `bind` = raccourci loopback ; un seul jeton (`new_token`, temps constant) ; jeton vide = personne n'entre |

Hors de `src/` : `tests/mcp_bout_en_bout.rs` (feature `server`) fait passer un appel par le vrai serveur, le vrai client et la `Toolbox` ; `examples/readme.rs` (feature `server`) reprend les extraits du README, compilé par `cargo test`, jamais lancé. Leurs dépendances (`reqwest`, `schemars`, `rmcp` avec macros) sont des dev-dependencies.

## Flux d'un appel d'outil

1. Un client MCP (externe ou `McpConnection`) présente le bearer et appelle un outil.
2. Le serveur MCP vérifie le jeton et exécute le handler de l'application, qui appelle l'API avec sa clé.
3. Via `Toolbox`, seuls les outils sélectionnés sont appelables ; `call_text` ne remonte au modèle que le texte métier.

## Invariants de sécurité (ne pas régresser en fork)

- `mcp_server::bind` et `McpConnection` restent **loopback** (défaut sûr / client de test). L'exposition = `TcpListener` applicatif + `serve`/`router` ; TLS, reverse proxy et filtrage IP hors socle. (← [session](session/2026-12-10_1540_serveur-mcp-exposable.md))
- Le serveur MCP n'accepte que le jeton qu'on lui donne (serrure partagée, pas d'identité par appelant) ; sans jeton valide, aucun outil ne s'exécute.
- L'outil appelé doit être dans la sélection ; seul le texte des résultats MCP va au modèle.
- Le socle ne valide pas les paramètres des outils et ne restreint pas ce que la clé de l'API permet : c'est l'outil qui le fait (cf. README, section outils).
