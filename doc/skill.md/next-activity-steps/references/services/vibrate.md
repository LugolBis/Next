# `vibrate` — Vibrate

Fait vibrer le smartphone pendant le nombre de secondes choisi.

## Caractéristiques

- **requiresForeground** : non
- **Produit une sortie** : oui — la stocker via `outputVariable`

## Paramètres

| Paramètre | Type | Obligatoire | Défaut | Description |
|-----------|------|-------------|--------|-------------|
| `seconds` | DECIMAL | non | `1` | Durée en secondes (decimales authorisées, e.g. 0.5) max 60. |

## Exemple

```json
{
  "id": "<uuid-v4>",
  "serviceId": "vibrate",
  "params": {
    "seconds": "1"
  },
  "outputVariable": "<VIBRATE_OUTPUT>"
}
```
