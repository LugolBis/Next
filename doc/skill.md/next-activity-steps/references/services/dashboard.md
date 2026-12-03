# `dashboard` — DashBoard

Service `dashboard` : évalue un DashBoard enregistré (via l'API BI) et renvoie son **résumé texte**
en output (ex. « Temps de réaction: Mesures 12, Moyenne 842 ms, … »), réutilisable par exemple par un
service `speaker` (`$SUMMARY`). L'affichage graphique est l'écran « Previous » de l'application.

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
