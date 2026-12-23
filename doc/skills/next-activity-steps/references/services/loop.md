# `loop` — Loop

Service `loop`: repeats the steps of the **"Répéter"** slot. Loops may nest.

The loop stops on whichever comes first:
 - `times`: a number of iterations;
 - the **"Arrêter quand"** slot: put a step there (typically a `condition`); the *output of the last
   step* must be `true` to stop. Evaluated *after* each iteration (do-while) or *before* it
   (`checkFirst`);
 - `maxIterations`: a guard rail, *only without `times`* — reaching it fails the loop, so it never
   stops silently.

Variables: everything visible before the loop is visible inside it, and what the steps define (their
output variable) stays visible *after*. The one exception is `indexVariable`: the iteration number
(1, 2, ...) *local to the loop*, which shadows and then restores a variable of the same name, so
nested loops may both use `I` without clashing.

Output: how many iterations ran.

## Caractéristiques

- **requiresForeground** : non
- **Produit une sortie** : oui — la stocker via `outputVariable`

## Paramètres

| Paramètre | Type | Obligatoire | Défaut | Description |
|-----------|------|-------------|--------|-------------|
| `times` | INT | non | — | Nombre d'itérations (vide : jusqu'à la condition d'arrêt) |
| `indexVariable` | STRING | non | — | Variable recevant le n° d'itération (1, 2…), locale à la boucle. Ex. I |
| `checkFirst` | BOOL | non | `false` | Évaluer la condition d'arrêt avant chaque itération (while) au lieu d'après (do-while) |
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
