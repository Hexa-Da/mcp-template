# mcp-template

Un template Rust pour mettre un serveur et un client MCP devant l’API de n’importe quelle application, avec une interface web facultative. Le socle est indépendant de l’API cible : il faut implémenter ses outils (des handlers `rmcp`).

## Utiliser le socle avec une API REST

Exemple suivi ici : une API REST expose `GET https://api.exemple.test/tickets/{référence}/status`

On veut que notre agent réalise cette lecture grâce à un outil MCP : ainsi le modèle ne voit que le nom, la description et le schéma de l’outil, pas l’URL ni la clé API. Seuls les outils déclarés existent ; l’outil valide les paramètres et appelle l’API avec votre clé. Sans cette surface bornée, l’agent n’aurait aucun moyen fiable et contrôlé d’agir sur l’API.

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

## Ajouter l’interface web (facultatif)

Avec la feature `web` (qui inclut `ui`), la page de chat, l’endpoint `api/chat` et les protections d’une application locale (gardes Host/Origin, CSP, limite de taille, pas de cache) sont fournis. L’utilisateur pose « Où en est le ticket T-7 ? » dans un navigateur, et la page transmet le message à un `web::Responder` : c’est lui, et non le socle, qui décide quoi répondre.

La page est du HTML/CSS/JS simples, sans étape de build et de Framework particulier. Elle envoie `{"message": "..."}` en POST à `api/chat` et attend `{"message": "..."}`, ou `{"error": "..."}` avec un statut non 2xx. Les réponses sont rendues en Markdown, sans HTML brut ni images.

Exemple minimal, avec un `Responder` provisoire qui se contente de répéter :

```rust
use std::sync::Arc;
use mcp_template::web::{self, Responder};

struct Echo; // à remplacer par l'agent

impl Responder for Echo {
    async fn reply(&self, prompt: &str) -> anyhow::Result<String> {
        Ok(format!("Vous avez dit : {prompt}"))
    }
}

let router = web::confine(web::assets().merge(web::chat_router(Arc::new(Echo))), 8765);
web::serve(router, 8765).await?; // puis http://127.0.0.1:8765/
```

Un seul tour est en cours à la fois, avec un délai de 120 s.

## Brancher un agent

Un agent est un modèle qui sait appeler des outils. Le socle n’en impose aucun et n’en fournit aucun : n’importe quel modèle convient (API hébergée, serveur local, CLI), pourvu que vous écriviez le `Responder` adapté. La boucle est toujours la même :

1. à la création du `Responder`, ouvrez une `McpConnection` avec le jeton et faites `Toolbox::discover(.., &["ticket_status"])` pour séléctionner les outils que propose votre MCP ;
2. décrivez au modèle les outils retenus : `Toolbox::tools()` donne leurs définitions ;
3. dans `reply`, envoyez la conversation et ces définitions au modèle ;
4. s’il demande un appel d’outil, exécutez-le avec `tools.call_text(nom, arguments)` et renvoyez le texte au modèle ;
5. retournez cette réponse en Markdown.

Schéma (`appeler_le_modele` et `Reponse` sont à écrire pour votre modèle) :

```rust
use mcp_template::{Toolbox, mcp::McpConnection, web::Responder};

struct MonAgent {
    _connection: McpConnection, // garde la connexion ouverte
    tools: Toolbox,
    historique: tokio::sync::Mutex<Vec<serde_json::Value>>, // la conversation
}

impl Responder for MonAgent {
    async fn reply(&self, prompt: &str) -> anyhow::Result<String> {
        let mut historique = self.historique.lock().await;
        historique.push(serde_json::json!({"role": "user", "content": prompt}));
        let definitions: Vec<_> = self.tools.tools().collect();
        loop {
            match appeler_le_modele(&historique, &definitions).await? {
                Reponse::Texte(texte) => return Ok(texte),
                Reponse::AppelOutil { nom, arguments } => {
                    let resultat = self.tools.call_text(&nom, arguments).await?;
                    historique.push(serde_json::json!({"role": "tool", "content": resultat.text}));
                }
            }
        }
    }
}
```

`call_text` garantit que seuls les outils choisis sont appelables et que seul leur texte revient au modèle. Les descriptions et les résultats des outils sélectionnés sont destinés au modèle : ne mettez dans un outil que ce que le modèle peut voir.

## Les briques

Chaque brique est une feature Cargo : une application ne compile que ce qu’elle utilise. Aucune ne connaît l’API de l’application.

| Feature  | Module          | Contenu                                                                        |
| -------- | --------------- | ------------------------------------------------------------------------------ |
| (base)   | `lib.rs`        | `Toolbox` : sélection des outils MCP + `call_text` (texte seul vers le modèle) |
| `mcp`    | `mcp.rs`        | `mcp::McpConnection` : client MCP vers une URL de loopback + bearer            |
| `server` | `mcp_server.rs` | serveur MCP, accessible via jeton                                              |
| `ui`     | `ui.rs`         | la page de chat (HTML, CSS, JS)                                                |
| `web`    | `web.rs`        | serveur du chat et trait `Responder`                                           |

## Vérifier

```sh
cargo test --features web,server
```

Cette commande lance les tests unitaires, le test de bout en bout (`tests/mcp_bout_en_bout.rs` : vrai serveur MCP, vrai client et `Toolbox` sur loopback, avec un outil factice) et compile `examples/readme.rs`, qui reprend les extraits de ce README.
