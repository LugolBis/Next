# `exception` — Exception

Service `exception` : échoue volontairement avec le message fourni.

Utile pour tester la gestion d'erreurs d'une activity (reprise, `retry`, `try`, journalisation…).
Le paramètre `text` est un [ParamType.STRING] ordinaire : l'engine substitue les `$VARIABLE`
avant l'appel, exactement comme pour les autres services. Rien à faire ici.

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
