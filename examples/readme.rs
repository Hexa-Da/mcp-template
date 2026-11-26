//! Les extraits du README, assemblés pour que `cargo test` les compile. Cet exemple n'est jamais
//! lancé : il garde seulement le README honnête quand l'API publique change. Quand un extrait
//! du README change, il change ici aussi, à l'identique.

// `MonAgent` n'est qu'un schéma : il est compilé, mais jamais construit.
#![allow(dead_code)]

use std::sync::Arc;

use async_trait::async_trait;
use mcp_template::{
    Toolbox,
    mcp::McpConnection,
    web::{self, Responder},
};
use rmcp::{
    ServerHandler,
    handler::server::{router::tool::ToolRouter, wrapper::Parameters},
    tool, tool_handler, tool_router,
};
use schemars::JsonSchema;
use serde::Deserialize;

// --- 1. Déclarer les outils ---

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

// --- Interface web : un Responder provisoire ---

struct Echo; // à remplacer par l'agent

#[async_trait]
impl Responder for Echo {
    async fn reply(&self, prompt: &str) -> anyhow::Result<String> {
        Ok(format!("Vous avez dit : {prompt}"))
    }
}

// --- Brancher un agent : le modèle (`appeler_le_modele` et `Reponse`) est propre à chaque fournisseur ---

enum Reponse {
    Texte(String),
    AppelOutil { nom: String, arguments: rmcp::model::JsonObject },
}

async fn appeler_le_modele(
    _historique: &[serde_json::Value],
    _definitions: &[&rmcp::model::Tool],
) -> anyhow::Result<Reponse> {
    Ok(Reponse::Texte("à écrire pour votre modèle".into()))
}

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

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // --- 2. Servir ---
    let outils = MesOutils::new(std::env::var("API_KEY")?);
    let jeton = mcp_template::mcp_server::new_token();
    let (listener, url) = mcp_template::mcp_server::bind().await?;
    tokio::spawn(mcp_template::mcp_server::serve(
        listener,
        move || outils.clone(),
        jeton.clone(),
    ));

    // --- 3. Appeler l'outil ---
    let mut connection = McpConnection::connect(&url, &jeton).await?;
    let tools = Toolbox::discover(connection.peer().clone(), &["ticket_status"]).await?;

    let args = [("reference".into(), serde_json::json!("T-7"))].into_iter().collect();
    let reponse = tools.call_text("ticket_status", args).await?;   // texte seul, prêt pour un modèle
    println!("{}", reponse.text);

    connection.close().await?;

    // --- Ajouter l'interface web ---
    let router = web::confine(web::assets().merge(web::chat_router(Arc::new(Echo))), 8765);
    web::serve(router, 8765).await?; // puis http://127.0.0.1:8765/
    Ok(())
}
