# `retry` — Retry

Service `retry` : répète les étapes de l'emplacement **« Étapes à réessayer »** tant qu'elles échouent
et qu'il reste des tentatives.

Sémantique :
 - `times` : **nombre maximal de tentatives**, l'exécution initiale comprise (min 1, défaut 3).
   Exemple : `times = 3` → au plus 3 exécutions du body (1 essai + 2 ré-essais) ;
   `times = 1` → une seule exécution, aucun ré-essai.
 - Le body est relancé **depuis le début** à chaque tentative ; les variables qu'il a définies lors d'une
   tentative échouée conservent leur valeur (comme pour un `loop` interrompu).
 - En cas de succès (aucune exception), on sort immédiatement.
 - Si la dernière tentative échoue, l'erreur d'origine est relancée telle quelle (l'engine/écran d'exécution
   l'affiche comme pour n'importe quel service).

Variables : tout ce qui est visible avant l'étape l'est dedans ; ce que le body définit reste visible après.
Seule exception, `attemptVariable` : n° de tentative (1, 2, …) **local au service**, qui masque puis restaure
une variable de même nom.

Sortie : le nombre de tentatives réellement effectuées (utile pour logguer ou vérifier qu'un retry a eu lieu).

Reprise manuelle : seule l'erreur de la **dernière** tentative est proposée à la reprise (voir
[BlockRunner.setHandlesChildErrors]). Si l'utilisateur relance l'étape et qu'elle réussit, le body se poursuit
normalement dans cette même tentative ; une nouvelle erreur reste définitive (il n'y a plus de tentative).

Une pause (au moins 1 ms) sépare les tentatives, pour les mêmes raisons que dans `loop` : éviter de figer le
thread principal et laisser la coroutine céder / être annulée.

## Caractéristiques

- **requiresForeground** : non
- **Produit une sortie** : oui — la stocker via `outputVariable`

## Paramètres

| Paramètre | Type | Obligatoire | Défaut | Description |
|-----------|------|-------------|--------|-------------|
| `times` | INT | oui | `3` | Nombre maximal de tentatives (l'exécution initiale comprise), au moins 1. |
| `attemptVariable` | STRING | non | — | Variable recevant le n° de tentative (1, 2…), locale au service. Ex. ESSAI |
| `delayMillis` | INT | non | `0` | Délai entre deux tentatives (ms). 0 = pause minimale (1 ms) juste pour céder au scheduler. |

## Slots (étapes imbriquées)

Chaque slot contient une liste d'étapes, au même format que l'étape parente.

- `body` — Étapes à réessayer : Étapes exécutées à chaque tentative ; la première erreur déclenche une nouvelle tentative tant qu'il en reste.

## Exemple

```json
{
  "id": "<uuid-v4>",
  "serviceId": "retry",
  "params": {
    "times": "3",
    "delayMillis": "0"
  },
  "outputVariable": "<RETRY_OUTPUT>",
  "slots": {
    "body": []
  }
}
```
