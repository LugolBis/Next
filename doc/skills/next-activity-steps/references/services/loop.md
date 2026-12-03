# `loop` — Loop

Service `loop` : répète les étapes de l'emplacement **« Répéter »**. Les boucles peuvent s'imbriquer.

Arrêt de la boucle (le premier qui survient) :
 - `times` : nombre d'itérations ;
 - l'emplacement **« Arrêter quand »** : on y place une étape (typiquement `condition`) ; la **sortie de la dernière
   étape** doit valoir `true` pour arrêter. Évalué **après** chaque itération (do-while) ou **avant** (`checkFirst`) ;
 - `maxIterations` : garde-fou, **uniquement sans `times`** — atteint, la boucle échoue (elle ne s'arrête pas en silence).

Variables : tout ce qui est visible avant la boucle l'est dedans ; ce que les étapes y définissent (leur variable de
sortie) reste visible **après**. Seule exception, `indexVariable` : numéro d'itération (1, 2, …) **local à la boucle**,
qui masque puis restaure une variable de même nom (des boucles imbriquées peuvent donc réutiliser `I` sans conflit).

Sortie : le nombre d'itérations effectuées.

Une pause de 1 ms sépare les itérations : l'exécution se fait sur le thread principal, une boucle sans aucune
attente (ex. une simple condition) le figerait.

## Caractéristiques

- **requiresForeground** : non
- **Produit une sortie** : oui — la stocker via `outputVariable`

## Paramètres

| Paramètre | Type | Obligatoire | Défaut | Description |
|-----------|------|-------------|--------|-------------|
| `times` | INT | non | — | Nombre d'itérations (vide : jusqu'à la condition d'arrêt) |
| `indexVariable` | STRING | non | — | Variable recevant le n° d'itération (1, 2…), locale à la boucle. Ex. I |
| `checkFirst` | BOOLEAN | non | `false` | Évaluer la condition d'arrêt avant chaque itération (while) au lieu d'après (do-while) |
| `maxIterations` | INT | non | `1000` | Garde-fou sans « times » : au-delà, la boucle échoue |

## Slots (étapes imbriquées)

Chaque slot contient une liste d'étapes, au même format que l'étape parente.

- `body` — Répéter : Étapes exécutées à chaque itération.
- `stopWhen` — Arrêter quand : Étapes évaluées pour décider d'arrêter ; la sortie de la dernière (ex. Condition) doit valoir true.

## Exemple

```json
{
  "id": "<uuid-v4>",
  "serviceId": "loop",
  "params": {
    "checkFirst": "false",
    "maxIterations": "1000"
  },
  "outputVariable": "<LOOP_OUTPUT>",
  "slots": {
    "body": [],
    "stopWhen": []
  }
}
```
