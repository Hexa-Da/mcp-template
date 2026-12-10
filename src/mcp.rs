//! Une connexion cliente de **test** à un serveur MCP local, authentifiée par un jeton bearer.
//!
//! Limité au **loopback** en HTTP simple : ce n'est pas un client pour un serveur exposé sur
//! Internet. Un IDE ou un autre agent se branche alors directement sur l'URL publique avec le
//! bearer.

use std::net::IpAddr;

use anyhow::{Context, Result, anyhow, ensure};
use reqwest::{Client, Url, redirect::Policy};
use rmcp::{
    Peer, RoleClient, ServiceExt,
    service::RunningService,
    transport::{
        StreamableHttpClientTransport, streamable_http_client::StreamableHttpClientTransportConfig,
    },
};

/// Seulement du HTTP simple vers une adresse loopback, sans identifiants, requête ni fragment.
pub(crate) fn loopback_url(value: &str) -> Result<Url> {
    let url = Url::parse(value).map_err(|_| anyhow!("URL HTTP locale invalide"))?;
    let host = url.host_str().unwrap_or_default().trim_matches(['[', ']']);
    ensure!(
        url.scheme() == "http"
            && (host == "localhost" || host.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback()))
            && url.username().is_empty()
            && url.password().is_none()
            && url.query().is_none()
            && url.fragment().is_none(),
        "une URL HTTP loopback sans identifiants ni paramètres est requise"
    );
    Ok(url)
}

fn valid_bearer(token: &str) -> bool {
    !token.is_empty()
        && token
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-._~+/=".contains(&b))
}

/// Une session MCP ouverte. L'application la possède et la ferme.
pub struct McpConnection(RunningService<RoleClient, ()>);

impl McpConnection {
    /// Se connecte à l'endpoint MCP de `url` (HTTP simple sur le loopback) et envoie `bearer`
    /// avec chaque requête. Ni proxy ni redirection. Les erreurs ne répètent jamais les détails
    /// du transport, qui pourraient contenir le jeton.
    pub async fn connect(url: &str, bearer: &str) -> Result<Self> {
        let url = loopback_url(url)?;
        ensure!(valid_bearer(bearer), "autorisation MCP invalide");
        let http = Client::builder()
            .no_proxy()
            .redirect(Policy::none())
            .build()?;
        let transport = StreamableHttpClientTransport::with_client(
            http,
            StreamableHttpClientTransportConfig::with_uri(url.as_str())
                .auth_header(bearer)
                .reinit_on_expired_session(false),
        );
        let service = ()
            .serve(transport)
            .await
            .map_err(|_| anyhow!("connexion au serveur MCP impossible"))?;
        Ok(Self(service))
    }

    /// À passer, cloné, à [`crate::Toolbox::discover`].
    pub fn peer(&self) -> &Peer<RoleClient> {
        self.0.peer()
    }

    /// Termine la session MCP. À appeler avant d'abandonner la connexion.
    pub async fn close(&mut self) -> Result<()> {
        self.0
            .close()
            .await
            .context("fermeture de la connexion MCP impossible")?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn les_urls_sont_limitees_au_http_local() {
        assert!(loopback_url("http://[::1]:8080/v1").is_ok());
        assert!(loopback_url("http://localhost:8080/mcp").is_ok());
        assert!(loopback_url("http://127.0.0.1@outside.example/v1").is_err());
        assert!(loopback_url("https://127.0.0.1/v1").is_err());
        assert!(loopback_url("http://127.0.0.1/v1?token=x").is_err());
    }

    #[test]
    fn un_jeton_ne_peut_pas_glisser_de_syntaxe_d_en_tete() {
        assert!(valid_bearer("3f2a-9c.b_~+/="));
        assert!(!valid_bearer(""));
        assert!(!valid_bearer("a b"));
        assert!(!valid_bearer("a\r\nHost: x"));
    }
}
