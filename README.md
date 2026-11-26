# mcp-template

Un template Rust pour mettre un serveur et un client MCP devant l’API de n’importe quelle application, avec une interface web facultative. Le socle est indépendant de l’API cible : il faut implémenter ses outils (des handlers `rmcp`).

## Démarrer

Le projet se fork : copiez le dépôt, puis ajoutez vos outils et votre agent. Il peut aussi s’utiliser en dépendance `git`. Les extraits ci-dessous demandent ces dépendances :

```toml
[dependencies]
mcp-template = { git = "https://github.com/Hexa-Da/mcp-template", features = ["server", "web"] }
anyhow = "1"
async-trait = "0.1"
reqwest = "0.13"
rmcp = { version = "3.11", features = ["server", "macros"] }
schemars = "1"
serde = { version = "1", features = ["derive"] }
serde_json = "1"
tokio = { version = "1", features = ["full"] }
```

## Utiliser le socle avec une API REST

Exemple suivi ici : une API REST expose `GET https://api.exemple.test/tickets/{référence}/status`, et l’on veut que notre agent réalise cette lecture grâce à un outil MCP.

Deux identités sont en jeu, et le socle n’en gère qu’une :

- le jeton MCP : ce que présente un client pour parler au serveur MCP. Le socle le fabrique (`mcp_server::new_token`) et le vérifie ;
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

Le faire à la main, sans modèle, permet de tester l’outil et son authentification. `Toolbox::discover(peer, &["nom_outil"])` ne garde que les outils choisis : même si le serveur en propose d’autres, ils ne peuvent plus être appelés via la boîte à outils. Un outil demandé mais absent fait échouer la découverte. `mcp::McpConnection` ouvre la connexion HTTP sur loopback avec le jeton ; tout autre transport `rmcp` convient aussi, puisque seul son `Peer` est utilisé.

```rust
use mcp_template::{Toolbox, mcp::McpConnection};

let mut connection = McpConnection::connect(&url, &jeton).await?;
let tools = Toolbox::discover(connection.peer().clone(), &["ticket_status"]).await?;

let args = [("reference".into(), serde_json::json!("T-7"))].into_iter().collect();
let reponse = tools.call_text("ticket_status", args).await?;   // texte seul, prêt pour un modèle
println!("{}", reponse.text);

connection.close().await?;
```

`call_text` ne renvoie que le texte du résultat et le drapeau d’erreur de l’outil : ressources, images et métadonnées ne vont jamais au modèle. `call` rend le résultat MCP complet pour un usage hors modèle.

## Ajouter l’interface web (facultatif)

Avec la feature `web` (qui inclut `ui`), la page de chat, l’endpoint `api/chat` et les protections d’une application locale (gardes Host/Origin, CSP, limite de taille, pas de cache) sont fournis. L’utilisateur pose « Où en est le ticket T-7 ? » dans un navigateur, et la page transmet le message à un `web::Responder` : c’est lui, et non le socle, qui décide quoi répondre (voir la section suivante).

La page est du HTML, du CSS et du JavaScript simples, sans étape de build ni Node.js. Elle envoie `{"message": "..."}` en POST à `api/chat` et attend `{"message": "..."}`, ou `{"error": "..."}` avec un statut non 2xx. Les réponses sont rendues en Markdown, sans HTML brut ni images.

Exemple minimal, avec un `Responder` provisoire qui se contente de répéter :

```rust
use std::sync::Arc;
use mcp_template::web::{self, Responder};
use async_trait::async_trait;

struct Echo; // à remplacer par l'agent

#[async_trait]
impl Responder for Echo {
    async fn reply(&self, prompt: &str) -> anyhow::Result<String> {
        Ok(format!("Vous avez dit : {prompt}"))
    }
}

let router = web::confine(web::assets().merge(web::chat_router(Arc::new(Echo))), 8765);
web::serve(router, 8765).await?; // puis http://127.0.0.1:8765/
```

Il n’y a pas de login : quiconque atteint `127.0.0.1:8765` avec le bon Host et le bon Origin parle à la même conversation. Un seul tour est en cours à la fois, avec un délai de 120 s.

`web::assets()` sert la page à la racine. Pour la servir sous un autre préfixe ou depuis un autre serveur HTTP, routez `ui::ASSETS` vous-même (avec `ui::CONTENT_SECURITY_POLICY`, aucun code en ligne) et gardez `web::chat_router` et `web::confine`.

## Brancher un agent

Un agent est un modèle qui sait appeler des outils. Le socle n’en impose aucun et n’en fournit aucun : n’importe quel modèle convient (API hébergée, serveur local, CLI), pourvu que vous écriviez le `Responder` qui le pilote. La boucle est toujours la même :

1. à la création du `Responder`, ouvrez une `McpConnection` avec le jeton et faites `Toolbox::discover(.., &["ticket_status"])` ;
2. décrivez au modèle les outils retenus : `Toolbox::tools()` donne leurs définitions (nom, description, schéma des paramètres) ;
3. dans `reply`, envoyez la conversation et ces définitions au modèle ;
4. s’il demande un appel d’outil, exécutez-le avec `tools.call_text(nom, arguments)` et renvoyez le texte au modèle, jusqu’à la réponse finale ;
5. retournez cette réponse en Markdown.

Schéma (`appeler_le_modele` et `Reponse` sont à écrire pour votre modèle) :

```rust
use mcp_template::{Toolbox, mcp::McpConnection, web::Responder};
use async_trait::async_trait;

struct MonAgent {
    _connection: McpConnection, // garde la connexion ouverte
    tools: Toolbox,
    historique: tokio::sync::Mutex<Vec<serde_json::Value>>, // la conversation
}

#[async_trait]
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

Sans modèle, la `Toolbox` s’utilise telle quelle (étape 3) : scripts, tâches planifiées, tests de l’outil. Le serveur parle MCP standard sur HTTP, donc un autre client MCP capable d’envoyer l’en-tête `Authorization: Bearer` peut aussi s’y connecter (non testé ici).

## Les briques

Chaque brique est une feature Cargo : une application ne compile que ce qu’elle utilise. Aucune ne connaît l’API de l’application.

| Feature | Contenu |
|---|---|
| (base) | `Toolbox` : sélection d’outils MCP et `call_text` (texte seul pour le modèle) |
| `mcp` | `mcp::McpConnection` : client MCP vers une URL de loopback, avec jeton bearer |
| `server` | `mcp_server` : serveur MCP, accessible aux seuls porteurs de son jeton |
| `ui` | `ui::ASSETS` : la page de chat (HTML, CSS, JS), à servir avec n’importe quel serveur HTTP |
| `web` | `web` (avec `ui`) : serveur du chat et trait `Responder` |

## Limites

- Un seul jeton MCP, donc un seul niveau d’accès : le socle ne distingue pas les appelants. Si l’API exige un jeton par utilisateur, il faut un serveur par utilisateur, ou votre propre contrôle devant `mcp_server::router` (c’est un `axum::Router`).
- La clé de l’API voit tout ce qu’elle voit : c’est à l’outil de limiter ce que l’agent peut en faire (valider les paramètres, restreindre l’accès). Le socle ne valide pas les paramètres de vos outils et ne limite pas ce que votre API autorise.
- L’outil appelé doit être dans la sélection de la `Toolbox` ; seul le texte des résultats MCP va au modèle.
- Le serveur MCP est supposé créé et hébergé par vous : `mcp_server::bind`, `web::serve` et `McpConnection` ne parlent que sur loopback, en HTTP simple. Pour joindre un serveur MCP distant, le client doit être étendu (HTTPS). `mcp_server::serve` accepte n’importe quel listener : exposer les outils au-delà de la machine (TLS, accès réseau) est alors à la charge de l’application. Les appels de l’agent à son modèle (HTTPS ou non) sont l’affaire du `Responder`, pas de `McpConnection`.
- L’interface web est pour un seul utilisateur local, sans login ; un message fait au plus 12 000 caractères.

## Vérifier

```sh
cargo test --features web,server
```

Cette commande lance les tests unitaires, le test de bout en bout (`tests/mcp_bout_en_bout.rs` : vrai serveur MCP, vrai client et `Toolbox` sur loopback, avec un outil factice) et compile `examples/readme.rs`, qui reprend les extraits de ce README sans être lancé. Quand un extrait du README change, `examples/readme.rs` change à l’identique.
