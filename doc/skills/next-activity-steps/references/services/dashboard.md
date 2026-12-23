# `dashboard` — DashBoard

Service `dashboard`: evaluates a saved dashboard (through the BI API) and returns its **text
summary** as output (e.g. "Temps de réaction: Mesures 12, Moyenne 842 ms, …"), reusable by a
`speaker` step (`$SUMMARY`). The graphical rendering is the app's "Previous" screen.

## Caractéristiques

- **requiresForeground** : non
- **Produit une sortie** : oui — la stocker via `outputVariable`

## Paramètres

| Paramètre | Type | Obligatoire | Défaut | Description |
|-----------|------|-------------|--------|-------------|
| `dashboard` | STRING | oui | — | Nom (ou identifiant) du DashBoard à évaluer |

## Exemple

```json
{
  "id": "<uuid-v4>",
  "serviceId": "dashboard",
  "params": {
    "dashboard": "<dashboard>"
  },
  "outputVariable": "<DASHBOARD_OUTPUT>"
}
```
