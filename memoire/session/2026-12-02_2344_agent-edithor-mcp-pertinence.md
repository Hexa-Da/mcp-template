# Cadrage agent-edithor : MCP et intégration fat JAR

- **Date** : 2026-12-02
- **Branche** : `main`

## Contexte et objectif

Cadrer la pertinence du MCP et du packaging Rust face à EdiThor (CMS boutique.orange.fr), sans implémentation : le produit `agent-edithor` est déjà avancé ; `AGENT_EDITHOR.md` fixe l’état réel par rapport aux hypothèses de discussion.

## Changements effectués

### Décisions d’architecture (discussion seule)

- **Pourquoi** : clarifier si le bus MCP client+serveur dans le même process se justifie face à un trait Rust `list_tools` / `call_tool`, et comment un binaire Rust s’intègre à un fat JAR Maven.
- **Lien avec le reste** : le template reste le socle générique ; `agent-edithor` est un produit dérivé autonome ; EdiThor n’embarque pas le Rust ; zip Maven DIOD, spawn `ensure`, reverse-proxy iframe vers `127.0.0.1:8765`.
- **Fichiers** :
  - `AGENT_EDITHOR.md`
  - `memoire/ARCHITECTURE.md`
  - `memoire/ANNEXE.md`

### Synthèse des conclusions retenues

- **Pourquoi** : figer les verdicts pour les sessions suivantes (swap LLM, éventuelle exposition MCP, split binaire).
- **Lien avec le reste** : contrôle des outils + indépendance Copilot = frontière d’outils (trait ou MCP) ; MCP n’est nécessaire que s’il y a intention d’exposer le serveur (pour d'autre agent) ; sans ça, same-process MCP ≈ rallonge inutile vs trait local ; garder MCP déjà payé reste raisonnable, le justifier par un besoin métier actuel serait faux.
- **Fichiers** :
  - `memoire/ARCHITECTURE.md`

### Découpage si exposition MCP un jour

- **Pourquoi** : éviter de coller chat + Copilot + client MCP dans le fat JAR Java, et éviter trois repos Git par réflexe.
- **Lien avec le reste** : trois rôles (hôte EdiThor ; serveur MCP + tools ; chat + adaptateur LLM en client) ; découpe légère = workspace Cargo à deux binaires + EdiThor inchangé comme orchestrateur spawn/proxy ; le coût réel du split runtime est JWT/session cross-process et `ensure`/ports/DIOD, pas la réécriture des tools.
- **Fichiers** :
  - `memoire/ARCHITECTURE.md`
