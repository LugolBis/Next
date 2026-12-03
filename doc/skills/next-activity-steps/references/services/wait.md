# `wait` — Wait

Service `wait` : fait une pause. Sert aussi d'exemple minimal d'extension (voir README).

## Caractéristiques

- **requiresForeground** : non
- **Produit une sortie** : non — laisser `outputVariable` à `null`

## Paramètres

| Paramètre | Type | Obligatoire | Défaut | Description |
|-----------|------|-------------|--------|-------------|
| `seconds` | DECIMAL | oui | — | Durée de la pause en secondes |

## Exemple

```json
{
  "id": "<uuid-v4>",
  "serviceId": "wait",
  "params": {
    "seconds": "<decimal>"
  },
  "outputVariable": null
}
```
