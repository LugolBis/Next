# `match` — Match

Service `match`: the `case ... esac` of Next, usable instead of an `if / else if / else`.

The block evaluates its `subject` **once** (a variable or an expression: `$ETAT`, `lower($REPONSE)`,
`$A + $B`), then walks the `case` steps of the "Cases" slot **in order**. Each `CaseService` tests
the value with the operator of its choice (see `MatchOperator`: `==`, `between`, `in`, `contains`,
`matches`, a free expression...) and, when the test succeeds, runs its own "Alors" block.

**Break or carry on — per case.** A `case`'s `breakAfter` parameter decides what follows its body:
 - `true` (the default): **stop** (the `;;` of Bash, the "else if");
 - `false`: **keep evaluating** the later cases, which run too when they also match (the `;;&` of Bash).

A `case` whose test fails runs nothing and never cuts the rest short.

**Sinon.** The "Sinon" slot runs when **no** case matched (the "else").

Local variable: `$MATCH` holds the compared value, visible in every slot (cases, bodies, sinon); it
shadows and then restores a global of the same name, like a loop index, so `match` blocks nest.

Output: the numbers (from 1) of the cases that ran, comma separated (`2`, `1,3`), `default` when
"Sinon" ran, `none` when nothing did.

## Caractéristiques

- **requiresForeground** : non
- **Produit une sortie** : oui — la stocker via `outputVariable`

## Paramètres

| Paramètre | Type | Obligatoire | Défaut | Description |
|-----------|------|-------------|--------|-------------|
| `subject` | STRING | non | — | Valeur à comparer, évaluée une fois (variable ou expression). Ex. $ETAT · lower($REPONSE). Inutile si les cases utilisent « expression ». Disponible ensuite dans $MATCH. *(expression)* |

## Slots (étapes imbriquées)

Chaque slot contient une liste d'étapes, au même format que l'étape parente.

- `cases` — Cases : Évalués dans l'ordre. « break » (défaut) arrête au premier qui correspond ; sinon la suite est évaluée aussi.
- `default` — Sinon : Exécuté si aucun case ne correspond.

## Exemple

```json
{
  "id": "<uuid-v4>",
  "serviceId": "match",
  "params": {},
  "outputVariable": "<MATCH_OUTPUT>",
  "slots": {
    "cases": [],
    "default": []
  }
}
```
