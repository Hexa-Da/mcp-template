Imagine une **boîte à outils** et une **porte avec un mot de passe**.

```text
                    LE MÊME PROGRAMME (main)
        ┌─────────────────────────────────────────────┐
        │                                             │
        │   1. On fabrique la boîte à outils          │
        │      MesOutils  (marteau = ticket_status)    │
        │                                             │
        │   2. On invente UN mot de passe             │
        │      jeton  (le même pour tout le monde)    │
        │                                             │
        │   3. On réserve une porte locale            │
        │      bind() → adresse http://127.0.0.1:…/mcp│
        │                                             │
        └─────────────────────────────────────────────┘
                              │
              ┌───────────────┴───────────────┐
              ▼                               ▼
     CÔTÉ SERVEUR                      CÔTÉ CLIENT
     (tokio::spawn)                    (la suite de main)
     ┌──────────────────┐              ┌──────────────────┐
     │  serve(…)        │              │  McpConnection   │
     │                  │              │  + Toolbox       │
     │  • garde le      │   même       │                  │
     │    jeton (clone) │◄─ mot de ───►│  • envoie le     │
     │  • à chaque      │   passe      │    jeton         │
     │    session :     │              │  • demande       │
     │    clone outils  │              │    ticket_status │
     │    = 1 handler   │              │                  │
     └────────┬─────────┘              └────────┬─────────┘
              │                                 │
              │         « Toc toc,              │
              │           mot de passe ? »      │
              │◄────────────────────────────────┤
              │         « OK, voici             │
              │           le statut »           │
              ├────────────────────────────────►│
              ▼
        handler (MesOutils)
              │
              ▼
        outil ticket_status
              │
              ▼
        API tickets (avec la clé API)
```

### En encore plus simple

| Image | Dans le code |
|--------|----------------|
| La maison | le serveur `serve` |
| Le mot de passe de la porte | `jeton` (1 seul, cloné des 2 côtés) |
| La boîte à outils dans la maison | `MesOutils` |
| Une copie de la boîte pour un visiteur | `move \|\| outils.clone()` (handler / session) |
| Toi qui frappes à la porte | le client `McpConnection` + `Toolbox` |
| « Passe-moi le marteau » | `call_text("ticket_status", …)` |

`tokio::spawn` = « laisse la maison ouverte **en arrière-plan** pendant que toi (le client) tu vas frapper à la porte ».