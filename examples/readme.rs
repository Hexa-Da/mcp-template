//! Les extraits du README, assemblés pour que `cargo test` les compile. Cet exemple n'est jamais
//! lancé : il garde seulement le README honnête quand l'API publique change. Quand un extrait
//! du README change, il change ici aussi, à l'identique.

use mcp_template::{Toolbox, mcp::McpConnection};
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
struct Reference { reference: String }

#[tool_router]
impl MesOutils {
    #[tool(description = "Lit le statut d'un ticket à partir de sa référence")]
    async fn ticket_status(&self, Parameters(query): Parameters<Reference>
) -> Result<String, String> {
        if !query.reference.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
            return Err("référence invalide".to_string());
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

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // --- 2. Servir ---
    use tokio::net::TcpListener;

    let outils = MesOutils::new(std::env::var("API_KEY")?);
    let jeton = mcp_template::mcp_server::new_token();
    let listener = TcpListener::bind(("127.0.0.1", 0)).await?; // essai local
    let url = format!("http://{}{}", listener.local_addr()?, mcp_template::mcp_server::MCP_PATH);
    // || + .clone() ; à chaque appel API rmcp : fabrique Fn() -> Handler
    // move ; la closure doit posséder outils, pas l’emprunter dans main
    tokio::spawn(mcp_template::mcp_server::serve(
        listener,
        move || { outils.clone() },
        jeton.clone(),
    ));

    // --- 3. Appeler l'outil ---
    let mut connection = McpConnection::connect(&url, &jeton).await?;
    let tools = Toolbox::discover(connection.peer().clone(), &["ticket_status"]).await?;

    let args = [("reference".to_string(), serde_json::json!("T-7"))].into_iter().collect();
    let reponse = tools.call_text("ticket_status", args).await?;
    println!("{}", reponse.text);

    connection.close().await?;
    Ok(())
}
