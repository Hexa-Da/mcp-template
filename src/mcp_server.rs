//! Un serveur MCP derrière un jeton bearer, prêt à rester en loopback ou à être exposé.
//!
//! [`bind`] réserve un port **loopback** (défaut sûr pour le dev et les tests). [`serve`] et
//! [`router`] acceptent n'importe quel `TcpListener` : l'exposition réseau, le TLS et le
//! filtrage IP sont à la charge de l'application (reverse proxy, etc.). L'application apporte
//! ses outils (`rmcp`) et l'unique jeton que les clients doivent présenter. La clé vers l'API
//! métier reste dans les outils : ce serveur ne connaît pas l'API.

use std::{io, net::Ipv4Addr, sync::Arc};

use axum::{
    Router,
    extract::{Request, State},
    http::StatusCode,
    middleware::{self, Next},
    response::{IntoResponse, Response},
};
use rmcp::{
    ServerHandler,
    transport::{
        StreamableHttpServerConfig, StreamableHttpService,
        streamable_http_server::session::local::LocalSessionManager,
    },
};
use tokio::net::TcpListener;
use uuid::Uuid;

/// Chemin de l'endpoint MCP sur le routeur (`/mcp`). Utile pour construire une URL publique
/// devant un reverse proxy.
pub const MCP_PATH: &str = "/mcp";

/// Un jeton aléatoire à donner à [`serve`] et à chaque client du serveur. À refaire à chaque
/// démarrage : rien n'exige qu'il survive au processus. Un seul secret partagé : serrure
/// d'accès, pas une identité par utilisateur.
pub fn new_token() -> String {
    Uuid::new_v4().to_string()
}

/// Un port **loopback** libre, et l'URL HTTP locale de l'endpoint MCP (`…/mcp`).
///
/// Pour écouter hors de la machine, créez votre `TcpListener` et passez-le à [`serve`].
pub async fn bind() -> io::Result<(TcpListener, String)> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
    let url = format!("http://{}{MCP_PATH}", listener.local_addr()?);
    Ok((listener, url))
}

/// L'endpoint MCP (`/mcp`, HTTP streamable) derrière le contrôle du jeton, sous forme de routeur
/// axum. `handler` construit un handler d'outils par session MCP. Un `token` vide ne laisse
/// entrer personne.
pub fn router<H>(handler: impl Fn() -> H + Send + Sync + 'static, token: impl Into<String>) -> Router
where
    H: ServerHandler,
{
    let service = StreamableHttpService::new(
        move || Ok(handler()),
        LocalSessionManager::default().into(),
        StreamableHttpServerConfig::default()
            .with_legacy_session_mode(false)
            .with_json_response(true),
    );
    let token: Arc<str> = Arc::from(token.into());
    Router::new()
        .nest_service(MCP_PATH, service)
        .layer(middleware::from_fn_with_state(token, authorize))
}

/// Sert [`router`] sur `listener` jusqu'à une erreur. À lancer comme tâche de fond.
///
/// Un listener issu de [`bind`] reste sur le loopback. Tout autre listener expose les outils
/// au-delà de cette machine : la sécurité du transport et l'accès réseau reviennent alors à
/// l'application.
pub async fn serve<H>(
    listener: TcpListener,
    handler: impl Fn() -> H + Send + Sync + 'static,
    token: impl Into<String>,
) -> io::Result<()>
where
    H: ServerHandler,
{
    axum::serve(listener, router(handler, token)).await
}

/// Rejette la requête avec `401` sauf si elle porte `Authorization: Bearer <jeton>`.
async fn authorize(State(token): State<Arc<str>>, req: Request, next: Next) -> Response {
    let presented = req
        .headers()
        .get("authorization")
        .and_then(|h| h.to_str().ok())
        .and_then(|h| h.strip_prefix("Bearer "));
    if !presented.is_some_and(|presented| same(presented, &token)) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    next.run(req).await
}

/// Compare sans s'arrêter au premier octet différent, pour que le temps pris ne dise pas quelle
/// part d'un essai était juste.
fn same(presented: &str, token: &str) -> bool {
    !token.is_empty()
        && presented.len() == token.len()
        && presented
            .bytes()
            .zip(token.bytes())
            .fold(0, |diff, (a, b)| diff | (a ^ b))
            == 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{body::Body, http::header};
    use rmcp::ServerHandler;
    use tower::ServiceExt;

    struct NoTools;
    impl ServerHandler for NoTools {}

    async fn post(token: &str, authorization: Option<&str>) -> StatusCode {
        let mut request = Request::post(MCP_PATH)
            .header(header::CONTENT_TYPE, "application/json")
            .header(header::ACCEPT, "application/json, text/event-stream")
            .header(header::HOST, "127.0.0.1");
        if let Some(value) = authorization {
            request = request.header(header::AUTHORIZATION, value);
        }
        let initialize = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26","capabilities":{},"clientInfo":{"name":"t","version":"0"}}}"#;
        router(|| NoTools, token)
            .oneshot(request.body(Body::from(initialize)).unwrap())
            .await
            .unwrap()
            .status()
    }

    #[tokio::test]
    async fn seul_le_bon_jeton_atteint_les_outils() {
        assert_eq!(post("valid-token", None).await, StatusCode::UNAUTHORIZED);
        assert_eq!(post("valid-token", Some("Bearer other")).await, StatusCode::UNAUTHORIZED);
        assert_eq!(post("valid-token", Some("Bearer valid-token-and-more")).await, StatusCode::UNAUTHORIZED);
        assert_eq!(post("valid-token", Some("Basic valid-token")).await, StatusCode::UNAUTHORIZED);
        assert_eq!(post("valid-token", Some("Bearer valid-token")).await, StatusCode::OK);
    }

    #[tokio::test]
    async fn un_jeton_vide_ne_laisse_entrer_personne() {
        assert_eq!(post("", Some("Bearer ")).await, StatusCode::UNAUTHORIZED);
    }

    #[test]
    fn les_jetons_sont_neufs() {
        assert_ne!(new_token(), new_token());
        assert!(!new_token().is_empty());
    }

    #[tokio::test]
    async fn le_listener_est_uniquement_loopback() {
        let (listener, url) = bind().await.unwrap();
        assert!(listener.local_addr().unwrap().ip().is_loopback());
        assert!(crate::mcp::loopback_url(&url).is_ok());
    }
}
