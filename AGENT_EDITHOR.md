# agent-edithor — produit dérivé de ce template

`agent-edithor` (`~/Documents/agent-edithor`) est le **premier produit** issu de `mcp-template`. Ce n’est plus un fork maintenu en sync : le squelette MCP + UI a servi de départ, puis le dépôt est devenu un binaire métier autonome (plus de dépendance Cargo vers ce crate).

Pin EdiThor actuel : `agent-edithor/VERSION` → **0.2.7** (branche d’intégration `feature/assistant-chat-embarque`).

## Rôle

Chat local en français pour les utilisateurs d’**EdiThor** (dépôt voisin `~/Documents/edithor`) :

- consulter les univers, télécharger un export JSON ;
- préparer puis enregistrer un brouillon FAQ (y compris reprise d’un `edito_id`), valider un brouillon, diffuser un univers vers Katalog — sans formulaire ;
- comparer l’état d’une offre entre deux environnements (lecture seule).

L’API EdiThor est appelée **au nom de la personne connectée** (JWT), pas avec une clé de service générique.

## Ce qui vient du template / ce qui a divergé

| Hérité de `mcp-template` | Spécifique `agent-edithor` |
| --- | --- |
| Serveur MCP loopback + bearer | Outils métier EdiThor (`lister_univers`, FAQ, export, comparaison…) |
| Client MCP HTTP streamable (`rmcp`) | Adaptateur **Copilot SDK** (agent réel) |
| UI web embarquée (`include_str!`, `markdown-it`) | Session cookie, multi-environnements, iframe EdiThor |
| Axum / Tokio / HTML-CSS-JS sans framework | Client HTTPS EdiThor, packaging Maven DIOD, tests Python bout-en-bout |

Volumétrie indicative : le template reste un socle générique (~800 lignes Rust) ; `agent-edithor` dépasse largement ce socle (métier + Copilot + session).

## Architecture runtime (dans un même processus)

```text
Navigateur (page chat)
    → serveur web Axum (loopback :8765)
        → session (cookie) + JWT EdiThor
        → agent Copilot
            → client MCP (bearer) → serveur MCP (loopback :8766)
                                      → appels HTTPS EdiThor

Client MCP local (Cursor, autre agent)
    → POST /session (JWT) → bearer ─→ même serveur MCP (loopback :8766)
```

- Le MCP est la cloison outils entre Copilot et l’API ; il n’est exposé qu’en **loopback**, à un client MCP de la même machine (voir [Proto MCP loopback](#proto-mcp-loopback)).
- Auth Copilot : uniquement `COPILOT_GITHUB_TOKEN` (pas de `copilot login` / `COPILOT_HOME`).
- Écritures : le modèle prépare puis enregistre lui-même, sans confirmation ; le contrat est vérifié avant l’envoi et le **reçu de l’outil** fait foi.

Same-process MCP ≈ rallonge vs un trait local ; la justification d’architecture du *serveur* MCP, c’est l’intention d’**exposer** les tools ou de **séparer** process. Détail cadrage : [`memoire/ARCHITECTURE.md`](memoire/ARCHITECTURE.md), session [`2026-12-02_2344`](memoire/session/2026-12-02_2344_agent-edithor-mcp-pertinence.md).

## Intégration dans EdiThor

EdiThor **ne réimplémente pas** le chat : il **télécharge, démarre et proxifie** le binaire.

### Packaging

1. Dans `agent-edithor` : `./make-dist.sh` puis `./publish-to-diod.sh`  
   → artefact Maven `com.orange.ccmd:agent-edithor:<version>:linux-x86_64@zip`  
   (version = `Cargo.toml` ; upload `myshop-deps-local-maven-stable`).
2. EdiThor pinne la version dans `agent-edithor/VERSION` (racine du dépôt hôte ; plus sous `tools/`).
3. `./agent-edithor/fetch-from-diod.sh` tire le zip du virtuel `myshop-deps-virt-maven-stable`  
   → binaire local `agent-edithor/agent-edithor` (dev) ou `/usr/bin/agent-edithor` (image Docker).

Republier la **même** version sur DIOD échoue souvent en 403 (pas de DELETE) : bump de version requis. Piège CI Docker : aucun joker `*` dans un placeholder `__…__` du `deployment/.Dockerfile.template` (sinon `invalid variable name` dans docker-kaniko).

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

### Cycle de vie du sidecar

- **Un** process partagé sur `:8765` (un `COPILOT_GITHUB_TOKEN`) ; conversations isolées par cookie `edithor_chat` (Uuid → `Chat`).
- EdiThor arrête le sidecar après **10 min** sans trafic `/assistant-app` (`ASSISTANT_IDLE_TIMEOUT` + `touchActivity` sur le proxy).
- Fil UI + `pending` en **mémoire** côté agent : `GET /api/session` les restitue après navigation SPA / rebuild d’iframe tant que le process vit.
- Cookie chat orphelin (idle / redémarrage) : tentative d’**auto-login hôte** via cookie `jwt` forwardé ; sinon `expired: true` + UI « session périmée » + Retry.
- Timer idle **local** dans le front chat (pas de poll) pour ne pas prolonger l’idle EdiThor.

### Connexion utilisateur

**Embarqué (chemin principal)** : EdiThor injecte `ASSISTANT_HOST_ENV` (= `platform` en minuscules) au spawn. Au premier `GET /api/session` sans `Chat`, l’agent lit le cookie `jwt` proxifié → `try_host_login` → principal connecté sans collage. L’env catalogue `local` (API `https://localhost:8084`, UI `https://localhost:8085`) n’apparaît **que** si `ASSISTANT_HOST_ENV=local` ; exclus de la liste de comparaison.

**Standalone / autre principal / comparaison** : choisir l’environnement (REC1, RECQPM…, QUALIF, STAGING), ouvrir EdiThor via le lien SSO, coller le cookie `jwt` de **cet** environnement.

- La session suit l’`exp` du JWT (aujourd’hui ~12 h). Changer d’environnement principal **réinitialise** la conversation.
- Comparaison **LOCAL↔REC** : le contrôle CUID est **sauté** si l’un des deux côtés est `local` (JWT local = faux compte Gate4).

### Variables utiles côté agent

| Variable | Rôle |
| --- | --- |
| `COPILOT_GITHUB_TOKEN` | Requis pour le runtime Copilot |
| `ASSISTANT_ENV_FILE` | Chemin du `.env` si le CWD n’est pas le checkout |
| `ASSISTANT_ALLOWED_ORIGINS` | Origins EdiThor supplémentaires (REC/prod) |
| `ASSISTANT_PORT` | Port d’écoute web (défaut `8765`) ; EdiThor proxifie en dur `8765` |
| `ASSISTANT_MCP_PORT` | Port d’écoute MCP (défaut `8766`), non proxifié par EdiThor ; s’il est déjà pris, le binaire ne démarre pas |
| `ASSISTANT_HOST_ENV` | Posé par EdiThor au spawn (`local`, `rec1`, …) ; catalogue + auto-login — pas une conf manuelle du binaire |

En local EdiThor : typiquement `COPILOT_GITHUB_TOKEN` dans `agent-edithor/.env`.

## Proto MCP loopback

**Objectif** (grilling 2026-12-03, accord partagé) : permettre à un cobaye **Cursor local** d’appeler les tools EdiThor via MCP **sans** split 2 binaires ni changement EdiThor — en exposant le serveur MCP déjà présent dans le monolithe (loopback), avec auth JWT utilisateur et une écriture FAQ côté agent.

Dans `agent-edithor` (mode d’emploi : son README, section « Brancher un client MCP local ») :

1. Port MCP fixe (`ASSISTANT_MCP_PORT`, défaut **8766**) — distinct du web `:8765` proxifié par EdiThor.
2. Handshake `POST /session` sur le listener MCP (`environment` + JWT dans le corps → `bearer`, sans cookie) ; le `/mcp` reste protégé par Bearer (un tool `connecter` ne peut pas précéder l’auth).
3. Écritures FAQ / univers dans la whitelist Copilot (formulaire IHM retiré le 2026-12-04) : `enregistrer_brouillon_faq` (brouillon, avec `edito_id` pour reprendre un `DRAFT` ou forker un `VALID`), `valider_edito_faq` (`DRAFT` → `VALID`), `publier_univers` (diffusion Katalog de **tout** l’univers — pas de route unitaire FAQ).

Limites du proto :

- Utiliser le binaire en **standalone** : EdiThor arrête son sidecar après 10 min sans trafic chat, et les sessions MCP (en mémoire) ne survivent pas à un redémarrage.
- Pour une session ouverte par `/session`, `comparer_etat_offre` répond « accès requis » et le fichier de `telecharger_export` n’est pas récupérable : accès de comparaison et téléchargement ne passent que par le chat.
- Pin DIOD / EdiThor : **0.2.7** (validation FAQ, diffusion d’univers, `edito_id`).

| Décision | Choix |
| --- | --- |
| Motif | Vision MCP-first ; iframe = familiarisation (PoC transitoire) |
| État cible long terme | MCP plutôt **côté plateforme EdiThor** ; Rust sidecar = pont / proto |
| Véhicule proto | **Monolithe** (1 process, chat + MCP) — **pas** de split 2 binaires |
| Auth | JWT **utilisateur** ; `POST /session` → bearer MCP |
| Réseau | **Loopback** seulement ; port fixe `ASSISTANT_MCP_PORT` |
| Clients | **Un** serveur MCP, deux clients (Copilot chat + Cursor) |
| Écriture | `preparer` / `enregistrer` / `valider_edito_faq` / `publier_univers` (chat = Cursor) ; formulaire IHM **retiré** (2026-12-04) |
| Hors scope | Split 2 binaires, MCP Kotlin, bind hors loopback, compte de service, proxy MCP via `/assistant-app` |

Si un jour on sépare process tools / chat : workspace Cargo à deux binaires suffit souvent ; le coût réel est JWT/session cross-process + orchestration hôte/DIOD, pas la réécriture des tools.

## Liens locaux

| Dépôt | Chemin |
| --- | --- |
| Template (ce repo) | `~/Documents/mcp-template` |
| Produit assistant | `~/Documents/agent-edithor` |
| Application hôte | `~/Documents/edithor` |

Pour le détail métier (FAQ, comparaison, contrats HTTP), voir `memoire/` dans `agent-edithor` et le README / `memoire/ARCHITECTURE.md` EdiThor (section assistant / DIOD).
