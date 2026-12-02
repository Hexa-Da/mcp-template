# mcp-template — Catalogue des annexes

- **[`CONVENTIONS.md`](CONVENTIONS.md)**
  - Triggers : implémentation non triviale transverse ; aucune annexe spécialisée ne couvre la convention ; ajout d'une feature
  - Exclusions : question, audit ou correction triviale
  - Dépendances : `ARCHITECTURE.md` pour les frontières de modules
- **[`ARCHITECTURE.md`](ARCHITECTURE.md)**
  - Triggers : interaction multi-modules, nouvelle frontière, nouvelle feature Cargo, besoin de distinguer générique et applicatif, invariants de sécurité ; pertinence MCP vs trait local ; split serveur/tools vs agent
  - Exclusions : cible et pattern déjà identifiés
  - Dépendances : `CONVENTIONS.md` pour les règles de code
- **[`AGENT_EDITHOR.md`](../AGENT_EDITHOR.md)** (racine du repo)
  - Triggers : produit `agent-edithor`, intégration EdiThor / fat JAR / DIOD, iframe proxy, session JWT Copilot
  - Exclusions : travail purement interne au socle `src/` sans lien produit
  - Dépendances : `ARCHITECTURE.md` (frontière socle / applicatif, justification MCP)
