# `retry` — Retry

Service `retry`: runs the steps of the **"Étapes à réessayer"** slot again while they fail and
attempts remain.

Semantics:
 - `times`: the **largest number of attempts**, the first run included (at least 1, 3 by default).
   `times = 3` means at most 3 runs of the body (1 try plus 2 retries); `times = 1` means one run and
   no retry.
 - The body restarts *from the beginning* on each attempt; the variables a failed attempt defined
   keep their value (as with an interrupted `loop`).
 - On success (no error) it returns at once.
 - If the last attempt fails, the original error propagates untouched: the engine and the run screen
   show it like any other service's.

Variables: everything visible before the step is visible inside, and what the body defines stays
visible after. The one exception is `attemptVariable`: the attempt number (1, 2, ...) *local to the
service*, which shadows and then restores a variable of the same name.

Output: how many attempts actually ran, which is handy to log or to check a retry happened.

Manual resume: only the *last* attempt's error is offered for resuming (see
`next_core::service::BlockRunner::set_handles_child_errors`). If the user resumes the step and it
succeeds, the body carries on inside that same attempt; a fresh error is final, since no attempt is
left.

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
