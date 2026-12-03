# `case` — Case

Service `case` : **une branche** d'un [MatchService]. Il n'existe que dans l'emplacement « Cases » d'un `match`
(l'éditeur ne le propose pas ailleurs) ; c'est une étape à part entière pour que chaque case ait ses propres
paramètres, son bloc, et puisse être réordonné, replié ou déplacé comme n'importe quelle étape.

Paramètres :
 - `operator` : comment comparer la valeur du `match` (voir [MatchOperator]) ;
 - `operands` : valeur(s) de comparaison, **expressions** séparées par des virgules : `5` · `1, 10` · `"a", "b"` ·
   `$LIMITE` · `$LIMITE * 2` ; une seule pour `==`, deux pour `between`, autant qu'on veut pour `in`, aucune pour `isEmpty` ;
 - `negate` : inverse le résultat du test (ex. `in` + `negate` = « n'est aucune de ces valeurs ») ;
 - `breakAfter` : `true` (défaut) s'arrête après ce case, `false` continue d'évaluer les suivants.

Sortie (lue par le `match`, affichée dans l'écran d'exécution) : [SKIPPED] (test faux, rien exécuté), [MATCHED]
(bloc exécuté, on continue) ou [BREAK] (bloc exécuté, on s'arrête).

## Caractéristiques

- **requiresForeground** : non
- **Produit une sortie** : oui — la stocker via `outputVariable`

## Paramètres

| Paramètre | Type | Obligatoire | Défaut | Description |
|-----------|------|-------------|--------|-------------|
| `operator` | STRING | non | `case` | == != < <= > >= · between (a, b) · in (a, b, c…) · contains · startsWith · endsWith · matches (regex) · isEmpty · expression (test libre) |
| `operands` | STRING | non | — | Valeur(s) de comparaison, séparées par des virgules. Ex. 5 · 1, 10 · "a", "b" · $LIMITE · $A > 3 && $B < 2 (avec « expression ») |
| `negate` | BOOLEAN | non | `false` | Inverser le test (NOT) |
| `breakAfter` | BOOLEAN | non | `true` | true : s'arrêter après ce case (else if) · false : continuer d'évaluer les cases suivants |

## Slots (étapes imbriquées)

Chaque slot contient une liste d'étapes, au même format que l'étape parente.

- `body` — Alors : Étapes exécutées si le test réussit.

## Exemple

```json
{
  "id": "<uuid-v4>",
  "serviceId": "case",
  "params": {
    "operator": "case",
    "negate": "false",
    "breakAfter": "true"
  },
  "outputVariable": "<CASE_OUTPUT>",
  "slots": {
    "body": []
  }
}
```
