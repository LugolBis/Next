# `match` — Match

Service `match` : le `case … esac` de Next, utilisable à la place d'un `if / else if / else`.

Le bloc évalue **une fois** son `subject` (une variable ou une expression : `$ETAT`, `lower($REPONSE)`, `$A + $B`),
puis parcourt **dans l'ordre** les étapes `case` de l'emplacement « Cases ». Chaque [CaseService] teste la valeur avec
l'opérateur de son choix (voir [MatchOperator] : `==`, `between`, `in`, `contains`, `matches`, expression libre…) et, si
le test réussit, exécute son propre bloc « Alors ».

**Break ou suite — par case.** Le paramètre `breakAfter` du `case` décide de ce qui suit l'exécution de son bloc :
 - `true` (défaut) : on **s'arrête** (c'est le `;;` de Bash, le « else if ») ;
 - `false` : on **continue d'évaluer** les `case` suivants, qui s'exécutent s'ils correspondent aussi (le `;;&` de Bash).
Un `case` dont le test échoue n'exécute rien et ne coupe jamais la suite.

**Sinon.** L'emplacement « Sinon » est exécuté si **aucun** case n'a correspondu (le « else »).

Variable locale : `$MATCH` contient la valeur comparée, visible dans tous les emplacements (cases, corps, sinon) ;
elle masque puis restaure une variable globale homonyme, comme l'index d'une boucle (les `match` s'imbriquent donc).

Sortie : les numéros (à partir de 1) des cases exécutés, séparés par des virgules (`2`, `1,3`), `default` si « Sinon »
a été exécuté, `none` si rien ne s'est exécuté.

## Caractéristiques

- **requiresForeground** : non
- **Produit une sortie** : oui — la stocker via `outputVariable`

## Paramètres

| Paramètre | Type | Obligatoire | Défaut | Description |
|-----------|------|-------------|--------|-------------|
| `subject` | STRING | non | — | Valeur à comparer, évaluée une fois (variable ou expression). Ex. $ETAT · lower($REPONSE). Inutile si les cases utilisent « expression ». Disponible ensuite dans $$SUBJECT_VARIABLE. *(expression)* |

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
