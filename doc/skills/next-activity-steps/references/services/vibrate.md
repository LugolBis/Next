# `vibrate` — Vibrate

Service `vibrate`: makes the phone vibrate for the chosen number of seconds.

Output: the end timestamp, in epoch milliseconds.

## Caractéristiques

- **requiresForeground** : non
- **Permissions** : `android.permission.VIBRATE`
- **Produit une sortie** : oui — la stocker via `outputVariable`

## Paramètres

| Paramètre | Type | Obligatoire | Défaut | Description |
|-----------|------|-------------|--------|-------------|
| `seconds` | DECIMAL | non | `1` | Durée en secondes (décimales autorisées, ex. 0.5), 60 au maximum. |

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
