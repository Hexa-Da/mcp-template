//! La page web qui rend les outils MCP faciles à utiliser, sous forme de chat : HTML, CSS et
//! JavaScript simples, sans étape de build ni code en ligne.
//!
//! L'application sert ces fichiers depuis n'importe quel serveur HTTP, sous n'importe quel
//! préfixe. La page envoie `{"message": "..."}` en POST à `api/chat` (relatif à la page) et
//! attend `{"message": "..."}`, ou `{"error": "..."}` avec un statut non 2xx. La page n'a pas de
//! login : l'authentification, s'il y en a une, reste à l'application.

/// Un fichier de la page, tel qu'il est servi.
pub struct Asset {
    /// Chemin relatif à la page, sans barre oblique initiale. La page elle-même est `""`.
    pub path: &'static str,
    /// Valeur de l'en-tête `Content-Type`.
    pub content_type: &'static str,
    /// Contenu du fichier, embarqué dans le binaire.
    pub body: &'static str,
}

const JS: &str = "text/javascript; charset=utf-8";

/// Tous les fichiers de la page. `ASSETS[0]` est la page HTML elle-même (chemin `""`) ; les
/// autres sont les fichiers qu'elle référence, relatifs à elle. Un fichier ajouté dans `web/`
/// doit être listé ici pour être servi.
pub const ASSETS: [Asset; 6] = [
    Asset {
        path: "",
        content_type: "text/html; charset=utf-8",
        body: include_str!("../web/index.html"),
    },
    Asset {
        path: "app.css",
        content_type: "text/css; charset=utf-8",
        body: include_str!("../web/app.css"),
    },
    Asset {
        path: "app.js",
        content_type: JS,
        body: include_str!("../web/app.js"),
    },
    Asset {
        path: "markdown.mjs",
        content_type: JS,
        body: include_str!("../web/markdown.mjs"),
    },
    Asset {
        path: "vendor/markdown-it.esm.min.mjs",
        content_type: JS,
        body: include_str!("../web/vendor/markdown-it.esm.min.mjs"),
    },
    Asset {
        path: "vendor/markdown-it.LICENSE.txt",
        content_type: "text/plain; charset=utf-8",
        body: include_str!("../web/vendor/markdown-it.LICENSE.txt"),
    },
];

/// La politique sous laquelle la page fonctionne : fichiers de la même origine seulement, rien
/// en ligne.
pub const CONTENT_SECURITY_POLICY: &str = "default-src 'self'; object-src 'none'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_page_n_a_rien_en_ligne_et_chaque_reference_locale_est_servie() {
        let page = ASSETS[0].body;
        assert!(!page.contains("style=") && !page.contains("onclick") && !page.contains("<script>"));
        for reference in ["./app.css", "./app.js"] {
            assert!(page.contains(reference));
            assert!(ASSETS.iter().any(|a| a.path == &reference[2..]));
        }
        assert!(ASSETS[2].body.contains("./markdown.mjs") && ASSETS[3].body.contains("./vendor/"));
        assert!(!ASSETS[3].body.contains("html: true"));
    }
}
