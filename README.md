# mcp-template

Un template Rust pour mettre un **serveur MCP** (et un client de test) devant l’API de n’importe quelle application. Le socle est indépendant de l’API cible : le fork doit implémenter ses outils (des handlers `rmcp`).

## Utiliser le socle avec une API REST

Exemple suivi ici : une API REST expose `GET https://api.exemple.test/tickets/{référence}/status`

On veut exposer cette lecture comme outil MCP : le modèle ne voit que le nom, la description et le schéma de l’outil, pas l’URL ni la clé API. Seuls les outils déclarés existent ; l’outil valide les paramètres et appelle l’API avec vos credentials.

Deux identités sont en jeu, et le socle n’en gère qu’une :

- le jeton MCP : ce que présente un client pour parler au serveur MCP. Le socle le fabrique (`mcp_server::new_token`)
- la clé de l’API : ce que le serveur MCP présente à l’API. Elle reste dans vos outils, que le socle ne voit pas.

### 1. Déclarer les outils

Un outil est une méthode d’un handler `rmcp` : son nom, sa description et son schéma de paramètres sont ce que voit le consommateur, et son corps appelle l’API. Ce qui n’est pas déclaré ici n’existe pas côté MCP.

```rust
use rmcp::{
    ServerHandler,
    handler::server::{router::tool::ToolRouter, wrapper::Parameters},
    tool, tool_handler, tool_router,
};
use schemars::JsonSchema;
use serde::Deserialize;

#[derive(Clone)]
struct MesOutils {
    http: reqwest::Client,
    cle_api: String, // l'identité du serveur MCP auprès de l'API
    tool_router: ToolRouter<Self>,
}

impl MesOutils {
    fn new(cle_api: String) -> Self {
        Self { http: reqwest::Client::new(), cle_api, tool_router: Self::tool_router() }
    }
}

#[derive(Deserialize, JsonSchema)]
struct Reference {
    /// Référence du ticket, par exemple `T-7`.
    reference: String,
}

#[tool_router]
impl MesOutils {
    #[tool(description = "Lit le statut d'un ticket à partir de sa référence")]
    async fn ticket_status(
        &self,
        Parameters(query): Parameters<Reference>,
    ) -> Result<String, String> {
        // Un paramètre venu d'un modèle est une entrée non fiable : on le valide avant l'API.
        if !query.reference.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
            return Err("référence invalide".into());
        }
        self.http
            .get(format!("https://api.exemple.test/tickets/{}/status", query.reference))
            .bearer_auth(&self.cle_api)
            .send().await.map_err(|e| e.to_string())?
            .text().await.map_err(|e| e.to_string())
    }
}

#[tool_handler(router = self.tool_router)]
impl ServerHandler for MesOutils {}
```

### 2. Servir

`mcp_server::bind` réserve un port libre sur le loopback et donne l’URL de l’endpoint MCP. `serve` tourne en tâche de fond, et ne répond qu’aux requêtes qui portent le jeton : les autres reçoivent `401` et aucun outil ne s’exécute.

```rust
let outils = MesOutils::new(std::env::var("API_KEY")?);
let jeton = mcp_template::mcp_server::new_token();
let (listener, url) = mcp_template::mcp_server::bind().await?;
tokio::spawn(mcp_template::mcp_server::serve(
    listener,
    move || outils.clone(),
    jeton.clone(),
));
```

### 3. Appeler l’outil

`Toolbox::discover(peer, &["nom_outil"])` ne garde que les outils choisis : même si le serveur en propose d’autres, ils ne peuvent plus être appelés via la boîte à outils. Un outil demandé mais absent fait échouer la découverte. `mcp::McpConnection` ouvre la connexion HTTP sur loopback avec le jeton.

```rust
use mcp_template::{Toolbox, mcp::McpConnection};

let mut connection = McpConnection::connect(&url, &jeton).await?;
let tools = Toolbox::discover(connection.peer().clone(), &["ticket_status"]).await?;

let args = [("reference".into(), serde_json::json!("T-7"))].into_iter().collect();
let reponse = tools.call_text("ticket_status", args).await?;   // texte seul, prêt pour un modèle
println!("{}", reponse.text);

connection.close().await?;
```

Le client de ce crate sert surtout aux tests. Un autre client MCP (Cursor, etc.) se branche sur la même URL avec le bearer.

## Les briques

Chaque brique est une feature Cargo : une application ne compile que ce qu’elle utilise. Aucune ne connaît l’API de l’application.

| Feature  | Module          | Contenu                                                                        |
| -------- | --------------- | ------------------------------------------------------------------------------ |
| (base)   | `lib.rs`        | `Toolbox` : sélection des outils MCP + `call_text` (texte seul vers le modèle) |
| `mcp`    | `mcp.rs`        | `mcp::McpConnection` : client MCP vers une URL de loopback + bearer            |
| `server` | `mcp_server.rs` | serveur MCP, accessible via jeton                                              |

## Vérifier

```sh
cargo test --features server
```

Cette commande lance les tests unitaires, le test de bout en bout (`tests/mcp_bout_en_bout.rs` : vrai serveur MCP, vrai client et `Toolbox` sur loopback, avec un outil factice) et compile `examples/readme.rs`, qui reprend les extraits de ce README.
