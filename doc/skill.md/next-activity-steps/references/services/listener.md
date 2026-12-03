# `listener` — Listener

Écoute le micro jusqu'à entendre un mot-clé (« next ») et renvoie l'heure de détection (ex. T_DETECT).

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

## Exemple

```json
{
  "id": "<uuid-v4>",
  "serviceId": "listener",
  "params": {
    "keyword": "next",
    "language": "en-US",
    "timeoutSeconds": "0",
    "preferOffline": "false"
  },
  "outputVariable": "<LISTENER_OUTPUT>"
}
```
