//! L'interface web facultative pour utiliser les outils MCP d'une application, pour un seul
//! utilisateur local : la page de [`crate::ui`], un endpoint de chat, et les protections dont
//! une application web loopback a besoin (contrôle de Host et d'Origin, CSP, limite de taille,
//! pas de cache). Le modèle derrière le chat est le choix de l'application, par [`Responder`].
//!
//! Il n'y a pas de login : quiconque atteint `127.0.0.1:port` avec le bon Host et le bon Origin
//! parle à la même conversation. Placez votre propre authentification devant pour tout autre
//! usage.

use std::{net::Ipv4Addr, sync::Arc, time::Duration};

use anyhow::Context;
use async_trait::async_trait;
use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Request, State},
    http::{HeaderValue, StatusCode, header},
    middleware::{self, Next},
    response::IntoResponse,
    routing::{get, post},
};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::{net::TcpListener, sync::Mutex};

use crate::ui;

const MAX_MESSAGE: usize = 12_000;
const MAX_BODY: usize = 32 * 1024;
const TURN_TIMEOUT: Duration = Duration::from_secs(120);

const BUSY: &str = "Une demande est déjà en cours.";
const FORBIDDEN_ORIGIN: &str = "Origine non autorisée.";
const BAD_MESSAGE: &str = "Message vide ou trop long.";
const TURN_FAILED: &str = "Vérifiez l’accès au fournisseur du modèle et le réseau.";
const TURN_TIMED_OUT: &str = "Le délai de réponse est dépassé";

/// Ce dont l'endpoint de chat a besoin du côté du modèle. À implémenter pour mettre n'importe
/// quel modèle ou agent derrière la page : ce crate n'appelle jamais de modèle lui-même.
#[async_trait]
pub trait Responder: Send + Sync + 'static {
    /// Répond à un message de l'utilisateur en Markdown. La valeur garde elle-même la
    /// conversation (derrière une mutabilité intérieure), puisque la page n'en a qu'une.
    /// L'endpoint de chat exécute un seul tour à la fois. Une erreur, ou le délai du tour,
    /// montre une erreur à l'utilisateur et rien d'autre : écarter une conversation cassée est
    /// l'affaire de l'implémentation.
    async fn reply(&self, prompt: &str) -> anyhow::Result<String>;
}

/// Une réponse d'erreur : un statut non 2xx et `{"error": "..."}`, la forme qu'attend la page.
type Failure = (StatusCode, Json<Value>);

fn fail(code: StatusCode, text: &str) -> Failure {
    (code, Json(json!({"error": text})))
}

struct Web<R> {
    responder: Arc<R>,
    turn: Arc<Mutex<()>>,
}

impl<R> Clone for Web<R> {
    fn clone(&self) -> Self {
        Self {
            responder: self.responder.clone(),
            turn: self.turn.clone(),
        }
    }
}

/// La page et ses fichiers, à la racine du serveur. Pour servir la page sous un autre préfixe
/// ou depuis un autre serveur, routez [`ui::ASSETS`] vous-même et ne gardez que [`chat_router`]
/// et [`confine`].
pub fn assets() -> Router {
    let mut router = Router::new();
    for asset in &ui::ASSETS {
        let route = format!("/{}", asset.path);
        let (content_type, body) = (asset.content_type, asset.body);
        router = router.route(
            &route,
            get(move || async move { ([(header::CONTENT_TYPE, content_type)], body) }),
        );
    }
    router
}

/// `POST /api/chat`, auquel répond `responder`.
pub fn chat_router<R: Responder>(responder: Arc<R>) -> Router {
    Router::new().route("/api/chat", post(send::<R>)).with_state(Web {
        responder,
        turn: Arc::new(Mutex::new(())),
    })
}

/// Confine un routeur à sa propre origine loopback : les autres Host et Origin sont refusés, et
/// chaque réponse reçoit la CSP de la page et les en-têtes no-store. À appliquer en dernier, sur
/// le routeur fusionné.
pub fn confine(router: Router, port: u16) -> Router {
    let hosts = [format!("localhost:{port}"), format!("127.0.0.1:{port}")];
    router
        .layer(DefaultBodyLimit::max(MAX_BODY))
        .layer(middleware::from_fn(move |req: Request, next: Next| {
            let hosts = hosts.clone();
            async move {
                let host = req
                    .headers()
                    .get(header::HOST)
                    .and_then(|h| h.to_str().ok())
                    .unwrap_or("");
                let origin_matches = req
                    .headers()
                    .get(header::ORIGIN)
                    .is_none_or(|o| o.to_str().ok() == Some(&format!("http://{host}")));
                if !hosts.iter().any(|allowed| allowed == host) || !origin_matches {
                    return fail(StatusCode::FORBIDDEN, FORBIDDEN_ORIGIN).into_response();
                }
                let mut response = next.run(req).await;
                let headers = response.headers_mut();
                headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
                headers.insert(
                    header::X_CONTENT_TYPE_OPTIONS,
                    HeaderValue::from_static("nosniff"),
                );
                headers.insert(
                    header::CONTENT_SECURITY_POLICY,
                    HeaderValue::from_static(ui::CONTENT_SECURITY_POLICY),
                );
                response
            }
        }))
}

/// Sert sur `127.0.0.1:port`.
pub async fn serve(router: Router, port: u16) -> anyhow::Result<()> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port))
        .await
        .with_context(|| format!("écoute impossible sur 127.0.0.1:{port}"))?;
    axum::serve(listener, router).await?;
    Ok(())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Message {
    message: String,
}

async fn send<R: Responder>(
    State(web): State<Web<R>>,
    Json(data): Json<Message>,
) -> Result<Json<Value>, Failure> {
    let text = data.message.trim();
    if text.is_empty() || text.len() > MAX_MESSAGE {
        return Err(fail(StatusCode::BAD_REQUEST, BAD_MESSAGE));
    }
    // Un seul tour à la fois : un second message pendant que le modèle travaille reçoit un conflit.
    let _turn = web
        .turn
        .try_lock()
        .map_err(|_| fail(StatusCode::CONFLICT, BUSY))?;
    match tokio::time::timeout(TURN_TIMEOUT, web.responder.reply(text)).await {
        Ok(Ok(message)) => Ok(Json(json!({"message": message}))),
        failed => {
            let cause = match failed {
                Ok(Err(error)) => error.to_string(),
                _ => TURN_TIMED_OUT.into(),
            };
            Err(fail(
                StatusCode::BAD_GATEWAY,
                &format!("{cause}. {TURN_FAILED}"),
            ))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::HeaderMap;
    use tokio::sync::Notify;
    use tower::ServiceExt;

    const PORT: u16 = 8765;

    struct Echo {
        fail: bool,
    }

    #[async_trait]
    impl Responder for Echo {
        async fn reply(&self, prompt: &str) -> anyhow::Result<String> {
            if self.fail {
                anyhow::bail!("modèle indisponible");
            }
            Ok(format!("écho : {prompt}"))
        }
    }

    /// Un modèle qui reste occupé jusqu'à ce que le test le laisse répondre.
    struct Slow {
        started: Notify,
        release: Notify,
    }

    #[async_trait]
    impl Responder for Slow {
        async fn reply(&self, _: &str) -> anyhow::Result<String> {
            self.started.notify_one();
            self.release.notified().await;
            Ok("terminé".into())
        }
    }

    fn router(responder: Arc<impl Responder>) -> Router {
        confine(assets().merge(chat_router(responder)), PORT)
    }

    async fn call(
        router: &Router,
        mut request: axum::http::request::Builder,
        body: Option<Value>,
    ) -> (StatusCode, HeaderMap, Value) {
        if !request.headers_ref().unwrap().contains_key(header::HOST) {
            request = request.header(header::HOST, format!("127.0.0.1:{PORT}"));
        }
        let request = match body {
            Some(body) => request
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(body.to_string())),
            None => request.body(Body::empty()),
        }
        .unwrap();
        let response = router.clone().oneshot(request).await.unwrap();
        let (parts, body) = response.into_parts();
        let bytes = axum::body::to_bytes(body, usize::MAX).await.unwrap();
        let json = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
        (parts.status, parts.headers, json)
    }

    fn chat(text: &str) -> Option<Value> {
        Some(json!({"message": text}))
    }

    #[tokio::test]
    async fn seule_l_origine_locale_obtient_la_page_et_elle_est_servie_avec_une_politique_stricte() {
        let router = router(Arc::new(Echo { fail: false }));
        let (status, headers, _) = call(&router, Request::get("/"), None).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(headers[header::CONTENT_SECURITY_POLICY], ui::CONTENT_SECURITY_POLICY);
        assert_eq!(headers[header::CACHE_CONTROL], "no-store");
        let (status, headers, _) = call(&router, Request::get("/app.js"), None).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(headers[header::CONTENT_TYPE], "text/javascript; charset=utf-8");

        for request in [
            Request::get("/").header(header::HOST, "evil.example"),
            Request::get("/").header(header::HOST, "127.0.0.1:9999"),
            Request::get("/").header(header::ORIGIN, "http://evil.example"),
        ] {
            assert_eq!(call(&router, request, None).await.0, StatusCode::FORBIDDEN);
        }
        let same = Request::get("/").header(header::ORIGIN, format!("http://127.0.0.1:{PORT}"));
        assert_eq!(call(&router, same, None).await.0, StatusCode::OK);
    }

    #[tokio::test]
    async fn un_tour_de_chat_renvoie_la_reponse_et_refuse_les_messages_invalides() {
        let router = router(Arc::new(Echo { fail: false }));
        let post = || Request::post("/api/chat");
        let (status, _, body) = call(&router, post(), chat("  bonjour  ")).await;
        assert_eq!((status, body), (StatusCode::OK, json!({"message": "écho : bonjour"})));

        for bad in [chat("   "), chat(&"x".repeat(MAX_MESSAGE + 1)), Some(json!({"message":"a","extra":1}))] {
            let (status, _, _) = call(&router, post(), bad).await;
            assert!(status == StatusCode::BAD_REQUEST || status == StatusCode::UNPROCESSABLE_ENTITY);
        }
    }

    #[tokio::test]
    async fn un_second_message_pendant_un_tour_est_refuse() {
        let slow = Arc::new(Slow { started: Notify::new(), release: Notify::new() });
        let router = router(slow.clone());
        let first = tokio::spawn({
            let router = router.clone();
            async move { call(&router, Request::post("/api/chat"), chat("un")).await }
        });
        slow.started.notified().await;

        let (status, _, body) = call(&router, Request::post("/api/chat"), chat("deux")).await;
        assert_eq!((status, body["error"].as_str()), (StatusCode::CONFLICT, Some(BUSY)));

        slow.release.notify_one();
        assert_eq!(first.await.unwrap().0, StatusCode::OK);
    }

    #[tokio::test]
    async fn un_tour_en_echec_montre_une_erreur() {
        let router = router(Arc::new(Echo { fail: true }));
        let (status, _, body) = call(&router, Request::post("/api/chat"), chat("x")).await;
        assert_eq!(status, StatusCode::BAD_GATEWAY);
        assert!(body["error"].as_str().unwrap().starts_with("modèle indisponible."));
    }
}
