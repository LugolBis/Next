# `condition` — Condition

Service `condition`: evaluates a boolean expression and returns `true` or `false` as its output.
Typically placed in a `loop`'s "Arrêter quand" slot, but usable anywhere (a named output becomes
`$OK`; `failIfFalse` stops the activity).

The expression is *never* substituted textually: the `$NAME`s are bound to the variables at
evaluation time, with their type (number, boolean, text). Casts, arithmetic, comparisons and
functions: see `next_core::expr::EXPRESSION_HELP`. Examples: `$I >= 5`,
`time($T1) - time($T0) < 1000`, `now() - time($T0) > seconds(10)`.

## Caractéristiques

- **requiresForeground** : non
- **Produit une sortie** : oui — la stocker via `outputVariable`

## Paramètres

| Paramètre | Type | Obligatoire | Défaut | Description |
|-----------|------|-------------|--------|-------------|
| `expression` | STRING | oui | — | Expression booléenne. Ex. $I >= 5 · $NOM == "Alice" · time($T1) - time($T0) < 1000 *(expression)* |
| `failIfFalse` | BOOL | non | `false` | Interrompre l'activity si la condition est fausse |

## Exemple

```json
{
  "id": "<uuid-v4>",
  "serviceId": "condition",
  "params": {
    "expression": "<expression>",
    "failIfFalse": "false"
  },
  "outputVariable": "<CONDITION_OUTPUT>"
}
```
