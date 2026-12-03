# `clock` — Clock

Service `clock` : renvoie l'instant courant en **output**. Nommez la variable de sortie de l'étape
(ex. `T0`) pour la réutiliser ensuite (`$T0`, service `bi`, dashboards…).

Paramètres : `format` (`ISO` par défaut ou `EPOCH_MILLIS`) et `zone` (`Europe/Paris` par défaut, `UTC`…).

## Caractéristiques

- **requiresForeground** : non
- **Produit une sortie** : oui — la stocker via `outputVariable`

## Paramètres

Aucun paramètre : utiliser `"params": {}`.

## Exemple

```json
{
  "id": "<uuid-v4>",
  "serviceId": "clock",
  "params": {},
  "outputVariable": "<CLOCK_OUTPUT>"
}
```
