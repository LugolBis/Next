# `speaker` — Speaker

Service `speaker`: reads a text aloud through the platform speech engine, and waits for it to
finish.

The engine is created lazily on first use and freed by `NextService::release`. Dropping the future
(the "Arrêter" button) silences the voice.

## Caractéristiques

- **requiresForeground** : non
- **Produit une sortie** : non — laisser `outputVariable` à `null`

## Paramètres

| Paramètre | Type | Obligatoire | Défaut | Description |
|-----------|------|-------------|--------|-------------|
| `text` | STRING | oui | — | Texte à lire ; peut contenir $VARIABLE |
| `speechRate` | DECIMAL | non | `1.0` | Vitesse de lecture (1.0 = normale) |
| `language` | STRING | non | `en-US` | Langue de la voix (ex. en-US, fr-FR) |

## Exemple

```json
{
  "id": "<uuid-v4>",
  "serviceId": "speaker",
  "params": {
    "text": "<text>",
    "speechRate": "1.0",
    "language": "en-US"
  },
  "outputVariable": null
}
```
