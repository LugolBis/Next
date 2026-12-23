# `case` — Case

Service `case`: **one branch** of a `crate::MatchService`. It only exists in the "Cases" slot of a
`match` (the editor offers it nowhere else); it is a step in its own right so that each case has its
own parameters and block, and can be reordered, folded or moved like any other step.

Parameters:
 - `operator`: how to compare the `match`'s value (see `MatchOperator`);
 - `operands`: the comparison value(s), **expressions** separated by commas: `5` · `1, 10` ·
   `"a", "b"` · `$LIMITE` · `$LIMITE * 2`; one for `==`, two for `between`, as many as wanted for
   `in`, none for `isEmpty`;
 - `negate`: inverts the test (`in` plus `negate` means "none of these values");
 - `breakAfter`: `true` (the default) stops after this case, `false` keeps evaluating the next ones.

Output, read by the `match` and shown on the run screen: `SKIPPED` (the test was false, nothing
ran), `MATCHED` (the body ran, carry on) or `BREAK` (the body ran, stop).

## Caractéristiques

- **requiresForeground** : non
- **Produit une sortie** : oui — la stocker via `outputVariable`

## Paramètres

| Paramètre | Type | Obligatoire | Défaut | Description |
|-----------|------|-------------|--------|-------------|
| `operator` | STRING | non | `==` | == != < <= > >= · between (a, b) · in (a, b, c…) · contains · startsWith · endsWith · matches (regex) · isEmpty · expression (test libre) |
| `operands` | STRING | non | — | Valeur(s) de comparaison, séparées par des virgules. Ex. 5 · 1, 10 · "a", "b" · $LIMITE · $A > 3 && $B < 2 (avec « expression ») |
| `negate` | BOOL | non | `false` | Inverser le test (NOT) |
| `breakAfter` | BOOL | non | `true` | true : s'arrêter après ce case (else if) · false : continuer d'évaluer les cases suivants |

## Slots (étapes imbriquées)

Chaque slot contient une liste d'étapes, au même format que l'étape parente.

- `body` — Alors : Étapes exécutées si le test réussit.

## Exemple

```json
{
  "id": "<uuid-v4>",
  "serviceId": "case",
  "params": {
    "operator": "==",
    "negate": "false",
    "breakAfter": "true"
  },
  "outputVariable": "<CASE_OUTPUT>",
  "slots": {
    "body": []
  }
}
```
