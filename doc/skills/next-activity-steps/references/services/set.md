# `set` — Set

Service `set`: computes an **expression** and puts the result into a **global variable** (created
when it does not exist, overwritten otherwise). It is the same language as the `condition` service,
but the result need not be a boolean: a number, a text, true/false or a date.

Examples (`variable` = `expression`):
 - `N` = `$N + 1` (a counter); `TOTAL` = `$TOTAL + (time($T1) - time($T0))` (accumulated durations);
 - `NOM` = `upper(trim($NOM))`; `ANSWER` = `$SCORE >= 10 && $TRIES < 3` (a boolean);
 - `LIMITE` = `now() + seconds(30)` (a date).

The expression is *never* substituted textually: the `$NAME`s are bound to the variables with their
type, as in `condition`. The variable is written only when the evaluation succeeds in full: an error
leaves it alone.

Several operations mean several `set` steps, run in order (the second sees the first's result).

Output: the computed value, so it also works with "Stocker la sortie dans la variable".

## Caractéristiques

- **requiresForeground** : non
- **Produit une sortie** : oui — la stocker via `outputVariable`

## Paramètres

| Paramètre | Type | Obligatoire | Défaut | Description |
|-----------|------|-------------|--------|-------------|
| `variable` | STRING | oui | — | Nom de la variable à définir ou écraser, sans « $ ». Ex. TOTAL |
| `expression` | STRING | oui | — | Valeur calculée. Ex. $N + 1 · upper($NOM) · time($T1) - time($T0) · "Bonjour " + $NOM *(expression)* |

## Exemple

```json
{
  "id": "<uuid-v4>",
  "serviceId": "set",
  "params": {
    "variable": "<variable>",
    "expression": "<expression>"
  },
  "outputVariable": "<SET_OUTPUT>"
}
```
