# `condition` — Condition

Service `condition` : évalue une expression booléenne et renvoie `true` ou `false` en sortie.
Typiquement placé dans l'emplacement « Arrêter quand » d'un `loop`, mais utilisable partout
(sortie nommée → `$OK`, `failIfFalse` pour interrompre l'activity).

L'expression n'est **jamais substituée textuellement** : les `$NOM` sont liés aux variables au moment de
l'évaluation, avec leur type (nombre, booléen, texte). Casts, arithmétique, comparaisons, fonctions : voir
`core/expr/ExpressionHelp.kt`. Exemples : `$I >= 5`, `time($T1) - time($T0) < 1000`, `now() - time($T0) > seconds(10)`.

## Caractéristiques

- **requiresForeground** : non
- **Produit une sortie** : oui — la stocker via `outputVariable`

## Paramètres

| Paramètre | Type | Obligatoire | Défaut | Description |
|-----------|------|-------------|--------|-------------|
| `expression` | STRING | oui | — | Expression booléenne. Ex. $I >= 5 · $NOM == "Alice" · time($T1) - time($T0) < 1000 *(expression)* |
| `failIfFalse` | BOOLEAN | non | `false` | Interrompre l'activity si la condition est fausse |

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
