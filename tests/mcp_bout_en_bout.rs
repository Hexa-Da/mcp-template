//! Le chemin complet, sur loopback et sans réseau externe : un vrai serveur MCP avec ses outils
//! (factices), un vrai client, et la `Toolbox` qui sélectionne ce que l'agent peut appeler.

use mcp_template::{Toolbox, mcp::McpConnection, mcp_server};
use rmcp::{
    ServerHandler,
    handler::server::{router::tool::ToolRouter, wrapper::Parameters},
    model::JsonObject,
    tool, tool_handler, tool_router,
};
use schemars::JsonSchema;
use serde::Deserialize;

#[derive(Clone)]
struct OutilsFactices {
    tool_router: ToolRouter<Self>,
}

impl OutilsFactices {
    fn new() -> Self {
        Self { tool_router: Self::tool_router() }
    }
}

#[derive(Deserialize, JsonSchema)]
struct Reference {
    /// Référence du ticket.
    reference: String,
}

#[tool_router]
impl OutilsFactices {
    #[tool(description = "Lit le statut d'un ticket à partir de sa référence")]
    async fn ticket_status(&self, Parameters(query): Parameters<Reference>) -> Result<String, String> {
        if query.reference == "T-7" {
            Ok("ouvert".into())
        } else {
            Err("ticket inconnu".into())
        }
    }

    #[tool(description = "Compte les tickets")]
    async fn ticket_count(&self) -> Result<String, String> {
        Ok("42".into())
    }
}

#[tool_handler(router = self.tool_router)]
impl ServerHandler for OutilsFactices {}

/// Démarre un serveur et renvoie son URL et son jeton.
async fn demarrer() -> (String, String) {
    let jeton = mcp_server::new_token();
    let (listener, url) = mcp_server::bind().await.unwrap();
    tokio::spawn(mcp_server::serve(listener, OutilsFactices::new, jeton.clone()));
    (url, jeton)
}

fn reference(valeur: &str) -> JsonObject {
    serde_json::json!({"reference": valeur}).as_object().unwrap().clone()
}

#[tokio::test]
async fn le_bon_jeton_appelle_l_outil_choisi() {
    let (url, jeton) = demarrer().await;
    let mut connexion = McpConnection::connect(&url, &jeton).await.unwrap();
    let outils = Toolbox::discover(connexion.peer().clone(), &["ticket_status"]).await.unwrap();

    let reponse = outils.call_text("ticket_status", reference("T-7")).await.unwrap();
    assert_eq!((reponse.text.as_str(), reponse.is_error), ("ouvert", false));

    // Le refus de l'outil arrive comme un résultat, avec son drapeau d'erreur.
    let refus = outils.call_text("ticket_status", reference("T-8")).await.unwrap();
    assert_eq!((refus.text.as_str(), refus.is_error), ("ticket inconnu", true));

    connexion.close().await.unwrap();
}

#[tokio::test]
async fn un_mauvais_jeton_est_refuse() {
    let (url, _) = demarrer().await;
    assert!(McpConnection::connect(&url, "autre").await.is_err());
    assert!(McpConnection::connect(&url, "").await.is_err());
}

#[tokio::test]
async fn seuls_les_outils_choisis_sont_appelables_et_decrits() {
    let (url, jeton) = demarrer().await;
    let mut connexion = McpConnection::connect(&url, &jeton).await.unwrap();
    let outils = Toolbox::discover(connexion.peer().clone(), &["ticket_status"]).await.unwrap();

    assert_eq!(outils.names().collect::<Vec<_>>(), ["ticket_status"]);
    let definis: Vec<String> = outils.tools().map(|outil| outil.name.to_string()).collect();
    assert_eq!(definis, ["ticket_status"]);
    // Le serveur offre `ticket_count`, mais la sélection l'écarte : aucune requête ne part.
    assert!(outils.call("ticket_count", JsonObject::new()).await.is_err());

    connexion.close().await.unwrap();
}

#[tokio::test]
async fn la_decouverte_echoue_sur_une_selection_invalide() {
    let (url, jeton) = demarrer().await;
    let mut connexion = McpConnection::connect(&url, &jeton).await.unwrap();
    let peer = || connexion.peer().clone();

    assert!(Toolbox::discover(peer(), &[]).await.is_err());
    assert!(Toolbox::discover(peer(), &["inconnu"]).await.is_err());
    assert!(Toolbox::discover(peer(), &["ticket_status", "ticket_status"]).await.is_err());
    assert!(Toolbox::discover(peer(), &["ticket status"]).await.is_err());

    connexion.close().await.unwrap();
}
