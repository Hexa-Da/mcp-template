# mcp-template — Conventions du projet

## Esprit : base de fork

- Usage prévu : **fork du dépôt** pour y ajouter outils et agent. Pas de mode « dépendance git » documenté ni à réintroduire sans demande explicite. (← [session](session/2026-11-30_1820_readme-cargo-ui.md))
- Rester générique : aucune logique, nom de ressource ou API d'une application cible dans `src/` ou `web/`. Tout besoin applicatif passe par un point d'extension existant (outils MCP, `web::Responder`) ; en créer un seulement si aucun ne convient.
- Peu d'hypothèses : ne pas réintroduire de notion d'appelant, de session, de login ou de fournisseur de modèle dans le socle sans demande explicite. Une limite se documente dans le README plutôt que de se corriger par un nouveau concept.
- MCP d'abord : le cœur (`Toolbox`, `mcp`, `server`) ne dépend ni de `web`/`ui` ni d'un modèle. Le web est une interface facultative ; l'agent passe par `web::Responder`, jamais par un nom de fournisseur dans `src/`.
- API publique petite et documentée (fork d'abord, presque comme une lib) : tout élément `pub` a une doc ; ce qui sert seulement au crate est `pub(crate)`. Pas de promesse de stabilité.
- Une brique = une feature Cargo, sans dépendance cachée vers une autre brique. Ajouter une dépendance ou une feature se justifie par un besoin de fork, pas par commodité. `default = []`.
- Préférer la suppression à l'ajout : un fork doit pouvoir retirer une brique sans casser les autres.

## Rust

- Édition 2024 ; `anyhow::Result` pour les erreurs applicatives ; pas de `unwrap` hors tests et exemples (un `expect` d'invariant local est toléré). Traits async en RPITIT natif (`fn … -> impl Future + Send`), pas de crate `async-trait`.
- Code gaté par `#[cfg(feature = "...")]` au niveau du module (déclaration dans `lib.rs`) ; les cibles `tests/` et `examples/` déclarent leurs features dans `Cargo.toml` (`required-features`).
- Doc de module `//!` en tête de fichier décrivant le contrat ; commentaires expliquant le pourquoi.
- Tests unitaires dans le fichier (`#[cfg(test)] mod tests`), sans réseau externe : faux `Responder`, serveurs dans le même processus ou sur loopback. Le chemin complet (serveur, client, `Toolbox`) a son test dans `tests/mcp_bout_en_bout.rs`. Nouvelle logique non triviale = un test.
- Les extraits de code du README sont repris à l'identique dans `examples/readme.rs`, compilé par `cargo test` et jamais lancé : modifier l'un, c'est modifier l'autre.

## Frontend (`web/`)

- HTML, CSS, JS modules ES purs : pas de framework, pas d'étape de build, pas de Node. Dépendances tierces uniquement vendored dans `web/vendor/` avec leur licence.
- Page chat volontairement minimale (outil local mono-utilisateur) : pas d'`role` / `aria-*` / gestion bfcache à réintroduire sans demande. (← [session](session/2026-11-30_1820_readme-cargo-ui.md))
- Aucun code ou style en ligne (`style=`, `onclick`, `<script>` inline) : imposé par la CSP et par un test.
- Contenu du modèle injecté via `markdown.render` uniquement ; contenu utilisateur via `textContent`.
- Chemins relatifs (`./api/chat`) pour que la page marche sous n'importe quel préfixe.
- Assets embarqués dans le binaire (`ui::ASSETS` / `include_str!`) : après edit de `web/`, rebuild Cargo pour le serveur Rust ; un serveur de fichiers statiques (`python -m http.server` dans `web/`) sert à chaud mais ne gère pas `POST /api/chat`. (← [session](session/2026-11-30_1820_readme-cargo-ui.md))

## Langue

- Français partout : README, textes affichés, messages d'erreur, doc `///` et `//!`, commentaires, noms de tests (en `snake_case` sans accents), `description` de `Cargo.toml`, `memoire/`. Seuls les identifiants (types, fonctions, champs, features) restent en anglais, parce que `rmcp` et Rust les dictent. Les identifiants d'exemple propres à un cas d'usage (README, tests) peuvent être français.

## Vérification

```sh
cargo test --features web,server
```

Sans feature, seul le test de `Toolbox` tourne : la couverture de bout en bout (serveur MCP, web, test d'intégration, exemple) demande `web,server`. Après un changement d'API publique, l'exemple doit encore compiler et le README rester identique à lui.

Compiler avec chaque combinaison de features touchée (`mcp`, `server`, `ui`, `web` seuls) : une feature ne doit pas dépendre d'une autre sans la déclarer dans `Cargo.toml`.
