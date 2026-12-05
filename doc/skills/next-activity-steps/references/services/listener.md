# `listener` — Listener

Le contrôle a détecté un problème, avec le détail à montrer à l'utilisateur.

## Caractéristiques

- **requiresForeground** : oui
- **Permissions Android** : `android.permission.RECORD_AUDIO`
- **Produit une sortie** : oui — la stocker via `outputVariable`

## Paramètres

| Paramètre | Type | Obligatoire | Défaut | Description |
|-----------|------|-------------|--------|-------------|
| `keyword` | STRING | non | `next` | Mot à détecter |
| `language` | STRING | non | `en-US` | Langue de reconnaissance (ex. en-US, fr-FR) |
| `timeoutSeconds` | INT | non | `0` | Abandon après N secondes (0 = attendre indéfiniment) |
| `preferOffline` | BOOLEAN | non | `false` | Préférer la reconnaissance hors-ligne si disponible |
| `engine` | STRING | non | `raw.trim().toDoubleOrNull() ?: return@mapNotNull null` | Moteur : auto, on_device (hors-ligne, packs de langue gérés par Next) ou system (service par défaut du téléphone) |

## Exemple

```json
{
  "id": "<uuid-v4>",
  "serviceId": "listener",
  "params": {
    "keyword": "next",
    "language": "en-US",
    "timeoutSeconds": "0",
    "preferOffline": "false",
    "engine": "raw.trim().toDoubleOrNull() ?: return@mapNotNull null"
  },
  "outputVariable": "<LISTENER_OUTPUT>"
}
```
