# `set` — Set

Service `set` : calcule une **expression** et range le résultat dans une **variable globale** (créée si elle n'existe
pas, écrasée sinon). C'est le même langage que le service `condition` (voir `core/expr/ExpressionHelp.kt`), mais le
résultat n'est pas forcément un booléen : nombre, texte, vrai/faux ou date.

Exemples (`variable` = `expression`) :
 - `N` = `$N + 1` (compteur) ; `TOTAL` = `$TOTAL + (time($T1) - time($T0))` (cumul de durées) ;
 - `NOM` = `upper(trim($NOM))` ; `ANSWER` = `$SCORE >= 10 && $TRIES < 3` (booléen) ;
 - `LIMITE` = `now() + seconds(30)` (date).

L'expression n'est **jamais substituée textuellement** : les `$NOM` sont liés aux variables avec leur type (comme dans
`condition`). La variable n'est écrite que si l'évaluation réussit en entier : une erreur ne la modifie pas.

Plusieurs opérations → plusieurs étapes `set`, exécutées dans l'ordre (la 2e voit le résultat de la 1re).

Sortie : la valeur calculée (donc aussi utilisable via « Stocker la sortie dans la variable »).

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
