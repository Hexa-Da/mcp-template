//! Un template MCP à placer devant l'API de n'importe quelle application.
//!
//! Le cœur est MCP : `mcp_server` sert les outils de l'application à qui détient son jeton
//! bearer, `mcp` se connecte à un tel serveur, et [`Toolbox`] sélectionne les outils qu'un
//! consommateur peut appeler. Le crate ne connaît jamais l'API de l'application : c'est
//! l'application qui implémente les outils.
//!
//! Par-dessus, `web` et `ui` offrent une page de chat facultative pour utiliser ces outils, pour
//! un seul utilisateur local ; le modèle derrière la page est le choix de l'application. Chacun
//! est une feature Cargo.

use std::{
    collections::{BTreeMap, BTreeSet},
    io,
};

use anyhow::{Context, Result, ensure};
use rmcp::{
    Peer, RoleClient,
    model::{CallToolRequestParams, CallToolResult, ContentBlock, JsonObject, Tool},
};

#[cfg(feature = "mcp")]
pub mod mcp;
#[cfg(feature = "server")]
pub mod mcp_server;
#[cfg(feature = "ui")]
pub mod ui;
#[cfg(feature = "web")]
pub mod web;

/// Ce que reçoit le modèle d'un outil : le texte métier seul, plus le drapeau d'erreur de
/// l'application.
#[derive(Debug, PartialEq, Eq)]
pub struct TextReply {
    /// Les blocs de texte du résultat MCP, joints par des retours à la ligne.
    pub text: String,
    /// Le drapeau d'échec de l'outil (`isError`) : l'appel a abouti, c'est l'application qui a
    /// refusé.
    pub is_error: bool,
}

impl TextReply {
    /// Les ressources, images et métadonnées ne sont jamais transmises au modèle. Un résultat
    /// sans aucun texte se rabat sur son contenu structuré, que l'outil a lui-même produit pour
    /// l'appelant.
    pub fn from_result(result: CallToolResult) -> io::Result<Self> {
        let mut texts = result
            .content
            .into_iter()
            .map(|block| match block {
                ContentBlock::Text(t) => Ok(t.text),
                _ => Err(io::Error::other("contenu MCP non textuel")),
            })
            .collect::<io::Result<Vec<_>>>()?;
        if texts.is_empty()
            && let Some(data) = &result.structured_content
        {
            texts.push(data.to_string());
        }
        Ok(Self {
            text: texts.join("\n"),
            is_error: result.is_error == Some(true),
        })
    }
}

/// Une sélection d'outils d'une connexion MCP vivante. Le transport reste à l'application.
pub struct Toolbox {
    peer: Peer<RoleClient>,
    tools: BTreeMap<String, Tool>,
}

impl Toolbox {
    /// Liste les outils du serveur et garde exactement ceux nommés dans `allowed`.
    ///
    /// Échoue quand `allowed` est vide, répète un nom ou en contient un invalide, ou quand le
    /// serveur n'offre pas l'un des outils demandés. Les outils que le serveur offre en plus de
    /// `allowed` sont écartés : rien de ce qui est bâti sur cette `Toolbox` ne peut les appeler.
    pub async fn discover(peer: Peer<RoleClient>, allowed: &[&str]) -> Result<Self> {
        ensure!(!allowed.is_empty(), "sélectionnez au moins un outil MCP");
        let wanted: BTreeSet<_> = allowed.iter().copied().collect();
        ensure!(
            wanted.len() == allowed.len(),
            "nom en double dans la sélection d'outils"
        );
        for name in &wanted {
            ensure!(
                (1..=64).contains(&name.len())
                    && name
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-')),
                "nom d'outil invalide : {name}"
            );
        }

        let mut tools = BTreeMap::new();
        for tool in peer
            .list_all_tools()
            .await
            .context("découverte des outils MCP")?
        {
            if wanted.contains(tool.name.as_ref()) {
                let name = tool.name.to_string();
                ensure!(!tools.contains_key(&name), "outil MCP ambigu : {name}");
                tools.insert(name, tool);
            }
        }
        for name in wanted {
            ensure!(tools.contains_key(name), "outil MCP absent : {name}");
        }
        Ok(Self { peer, tools })
    }

    /// Les noms des outils retenus, triés.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.tools.keys().map(String::as_str)
    }

    /// Les définitions des outils retenus (nom, description, schéma des paramètres), triées par
    /// nom : c'est ce qu'il faut décrire au modèle pour qu'il sache les appeler.
    pub fn tools(&self) -> impl Iterator<Item = &Tool> {
        self.tools.values()
    }

    /// Conserve le résultat MCP, contenu structuré et erreurs applicatives compris. Un outil hors
    /// de la sélection est refusé ici, sans aucune requête au serveur.
    pub async fn call(&self, name: &str, arguments: JsonObject) -> Result<CallToolResult> {
        ensure!(self.tools.contains_key(name), "outil non sélectionné : {name}");
        let request = CallToolRequestParams::new(name.to_owned()).with_arguments(arguments);
        self.peer
            .call_tool(request)
            .await
            .context("appel de l'outil MCP")
    }

    /// Le même appel, restreint à ce qui peut être remis à un modèle.
    pub async fn call_text(&self, name: &str, arguments: JsonObject) -> Result<TextReply> {
        Ok(TextReply::from_result(self.call(name, arguments).await?)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_reponse_d_un_outil_ne_transmet_que_le_texte_metier_et_le_statut_d_erreur() {
        let mut result = CallToolResult::error(vec![
            ContentBlock::text("échec"),
            ContentBlock::text("détail"),
        ]);
        result.structured_content = Some(serde_json::json!({"private": "internal"}));
        let reply = TextReply::from_result(result).unwrap();
        assert!(reply.is_error);
        assert_eq!(reply.text, "échec\ndétail");

        let mixed = CallToolResult::success(vec![
            ContentBlock::text("texte"),
            ContentBlock::image("data", "image/png"),
        ]);
        assert!(TextReply::from_result(mixed).is_err());

        let mut structured_only = CallToolResult::success(vec![]);
        structured_only.structured_content = Some(serde_json::json!({"n": 2}));
        assert_eq!(TextReply::from_result(structured_only).unwrap().text, "{\"n\":2}");
    }
}
