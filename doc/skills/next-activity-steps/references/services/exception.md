# `exception` — Exception

Service `exception`: fails on purpose with the given message.

Useful to exercise an activity's error handling (resuming, `retry`, logging...). The `text`
parameter is an ordinary string: the engine substitutes `$VARIABLE` before the call, exactly as for
every other service. Nothing to do here.

## Caractéristiques

- **requiresForeground** : non
- **Produit une sortie** : non — laisser `outputVariable` à `null`

## Paramètres

| Paramètre | Type | Obligatoire | Défaut | Description |
|-----------|------|-------------|--------|-------------|
| `text` | STRING | oui | — | Message d'erreur ; peut contenir $VARIABLE |

## Exemple

```json
{
  "id": "<uuid-v4>",
  "serviceId": "exception",
  "params": {
    "text": "<text>"
  },
  "outputVariable": null
}
```
