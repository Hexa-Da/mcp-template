# agent-edithor — produit dérivé de ce template

`agent-edithor` (`~/Documents/agent-edithor`) est le **premier produit** issu de `mcp-template`. Ce n’est plus un fork maintenu en sync : le squelette MCP + UI a servi de départ, puis le dépôt est devenu un binaire métier autonome (plus de dépendance Cargo vers ce crate).

## Rôle

Chat local en français pour les utilisateurs d’**EdiThor** (dépôt voisin `~/Documents/edithor`) :

- consulter les univers, télécharger un export JSON ;
- préparer un brouillon FAQ (formulaire) ; **seul l’enregistrement du formulaire écrit** dans EdiThor ;
- comparer l’état d’une offre entre deux environnements (lecture seule).

L’API EdiThor est appelée **au nom de la personne connectée** (JWT), pas avec une clé de service générique.

## Ce qui vient du template / ce qui a divergé

| Hérité de `mcp-template` | Spécifique `agent-edithor` |
| --- | --- |
| Serveur MCP loopback + bearer | Outils métier EdiThor (`lister_univers`, FAQ, export, comparaison…) |
| Client MCP HTTP streamable (`rmcp`) | Adaptateur **Copilot SDK** (agent réel) |
| UI web embarquée (`include_str!`, `markdown-it`) | Session cookie, multi-environnements, formulaires, iframe EdiThor |
| Axum / Tokio / HTML-CSS-JS sans framework | Client HTTPS EdiThor, packaging Maven DIOD, tests Python bout-en-bout |

Volumétrie indicative : le template reste un socle générique (~800 lignes Rust) ; `agent-edithor` dépasse largement ce socle (métier + Copilot + session).

## Architecture runtime (dans un même processus)

```text
Navigateur (page chat)
    → serveur web Axum (loopback :8765)
        → session (cookie) + JWT EdiThor
        → agent Copilot
            → client MCP (bearer) → serveur MCP privé (loopback)
                                      → appels HTTPS EdiThor
```

- Le MCP n’est **pas** un produit exposé dehors : c’est la cloison outils entre Copilot et l’API.
- Auth Copilot : uniquement `COPILOT_GITHUB_TOKEN` (pas de `copilot login` / `COPILOT_HOME`).
- Écritures : le modèle prépare ; le **reçu d’enregistrement** du formulaire fait foi.

## Intégration dans EdiThor

EdiThor **ne réimplémente pas** le chat : il **télécharge, démarre et proxifie** le binaire.

### Packaging

1. Dans `agent-edithor` : `./make-dist.sh` puis `./publish-to-diod.sh`  
   → artefact Maven `com.orange.ccmd:agent-edithor:<version>:linux-x86_64@zip`  
   (version = `Cargo.toml` ; upload `myshop-deps-local-maven-stable`).
2. EdiThor pinne la version dans `tools/agent-edithor/VERSION`.
3. `./tools/agent-edithor/fetch-from-diod.sh` tire le zip du virtuel `myshop-deps-virt-maven-stable`  
   → binaire local `tools/agent-edithor/agent-edithor` (dev) ou `/usr/bin/agent-edithor` (image Docker).

Republier la **même** version sur DIOD échoue souvent en 403 (pas de DELETE) : bump de version requis.

### Embarquement UI

```text
EdiThor /assistant
  → iframe /assistant-app
    → reverse-proxy → 127.0.0.1:8765  (port hardcodé côté EdiThor)
```

- Démarrage **à la demande** : `POST /api/assistant/ensure` (pas de service s6 dédié).
- CSP / Origin : le chat accepte l’origine EdiThor locale `https://localhost:8085` (iframe same-origin via proxy) ; `ASSISTANT_ALLOWED_ORIGINS` pour les hosts REC/prod.
- URLs API du front **relatives** au répertoire de la page (éviter `/api/…` absolu sous `/assistant-app`).
- En dev Vue CLI : déclarer le proxy `/assistant-app` **avant** `/api`, sinon les appels chat partent vers le backend Kotlin.

### Connexion utilisateur

Dans le chat : choisir l’environnement principal (REC1, RECQPM…, QUALIF, STAGING), ouvrir EdiThor via le lien SSO, coller le cookie `jwt` de **cet** environnement. La session suit l’`exp` du JWT (aujourd’hui ~12 h). Changer d’environnement principal **réinitialise** la conversation.

### Variables utiles côté agent

| Variable | Rôle |
| --- | --- |
| `COPILOT_GITHUB_TOKEN` | Requis pour le runtime Copilot |
| `ASSISTANT_ENV_FILE` | Chemin du `.env` si le CWD n’est pas le checkout |
| `ASSISTANT_ALLOWED_ORIGINS` | Origins EdiThor supplémentaires (REC/prod) |
| `ASSISTANT_PORT` | Port d’écoute (défaut `8765`) ; EdiThor proxifie en dur `8765` |

En local EdiThor : typiquement `COPILOT_GITHUB_TOKEN` dans `tools/agent-edithor/.env`.

## Liens locaux

| Dépôt | Chemin |
| --- | --- |
| Template (ce repo) | `~/Documents/mcp-template` |
| Produit assistant | `~/Documents/agent-edithor` |
| Application hôte | `~/Documents/edithor` |

Pour le détail métier (FAQ, comparaison, contrats HTTP), voir `memoire/` dans `agent-edithor` et le README EdiThor (section assistant / DIOD).
