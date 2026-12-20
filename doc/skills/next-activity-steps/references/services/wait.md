# `wait` — Wait

Service `wait`: pauses. It also doubles as the smallest example of an extension (see the README).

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
