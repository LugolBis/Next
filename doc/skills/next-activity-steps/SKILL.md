---
name: next-activity-steps
description: "Génère et valide des étapes JSON (id, serviceId, params, outputVariable, slots) pour les activities de l'application Next (Android et navigateur), à partir du catalogue de services Next. À utiliser dès que l'utilisateur veut créer, modifier, compléter ou vérifier une activity, une étape ou un enchaînement d'étapes Next, même s'il ne nomme aucun service. Services couverts : bi, case, clock, condition, dashboard, exception, listener, loop, match, retry, set, speaker, vibrate, wait."
---

# Étapes JSON pour les services Next

Une *activity* Next est une suite d'étapes ; chaque étape appelle un service avec des paramètres. Ce skill donne le format d'une étape et une fiche par service.

## Workflow

1. Repérer dans l'[index des services](#index-des-services) ceux dont l'activity a besoin.
2. Lire la fiche de chaque service retenu **avant** d'écrire son étape : les noms, types et paramètres obligatoires y sont définis, et les deviner produit des étapes invalides.
3. Écrire les étapes au format ci-dessous.
4. Si l'exécution de code est disponible, valider le résultat avec `python scripts/validate_steps.py <fichier.json>` et corriger jusqu'à zéro erreur.

## Format d'une étape

```json
{
  "id": "<uuid v4 unique, généré aléatoirement par étape>",
  "serviceId": "<identifiant du service>",
  "params": { "<nom>": "<valeur texte>", "...": "..." },
  "outputVariable": "<nom de variable>" | null,
  "slots": { "<slot>": [<étapes>] }  // UNIQUEMENT services « bloc »
}
```

**Règles :**

- `params` : toutes les valeurs sont des **chaînes**, même pour INT / DECIMAL / BOOLEAN (entier `"5"`, décimal `"0.5"`, booléen `"true"` / `"false"`). Un paramètre facultatif sans défaut peut être omis.
- `$NOM` dans une valeur référence la variable `NOM` (substituée avant l'exécution). `outputVariable` est le nom nu : `NOM`, sans `$`.
- `id` : **UUID v4 unique** dans toute l'activity, étapes imbriquées comprises, jamais réutilisé. Les UUID écrits à la main se répètent ou sont invalides : les générer avec du code (`python -c "import uuid; print(uuid.uuid4())"`) quand c'est possible.
- `outputVariable` : si non `null` **et** si le service produit une sortie, elle y est stockée. Sinon, laisser `null`.
- Paramètre **variableList** : valeur = chaîne contenant un tableau JSON de **noms** de variables (ex. `"[\"$T0\", \"$T1\"]"`). Le moteur ne les substitue pas : le service lit leurs valeurs dans le contexte d'exécution.
- Paramètre **expression** : valeur = expression du petit langage de Next à analyser (ex. `"$I >= 5 && time($T1) - time($T0) < 3000"`).
- `slots` : chaque slot est une liste d'étapes du même format (récursif). Omettre `slots` pour les services sans slot.

## Index des services

Ouvrir la fiche d'un service pour connaître ses paramètres, ses slots et un exemple.

| Service | Nom | Rôle | Sortie | Slots |
|---------|-----|------|--------|-------|
| [`bi`](references/services/bi.md) | BI | Enregistre dans la base locale les variables choisies pour ce run (statistiques : DashBoards). | oui | — |
| [`case`](references/services/case.md) | Case | Une branche d'un Match : un test sur la valeur comparée et le bloc à exécuter s'il réussit. | oui | `body` |
| [`clock`](references/services/clock.md) | Clock | Renvoie l'heure courante (Europe/Paris par défaut) ; à stocker dans une variable de sortie, ex. | oui | — |
| [`condition`](references/services/condition.md) | Condition | Évalue une expression (comparaisons, calculs, casts) et renvoie true ou false. | oui | — |
| [`dashboard`](references/services/dashboard.md) | DashBoard | Évalue un DashBoard et renvoie son résumé texte (à stocker dans une variable). | oui | — |
| [`exception`](references/services/exception.md) | Exception | Échoue volontairement avec le message fourni. | non | — |
| [`listener`](references/services/listener.md) | Listener | Écoute le micro jusqu'à entendre un mot-clé (« next ») et renvoie l'heure de détection (ex. | oui | — |
| [`loop`](references/services/loop.md) | Loop | Répète des étapes N fois et/ou jusqu'à ce qu'une condition soit vraie. | oui | `body`, `stopWhen` |
| [`match`](references/services/match.md) | Match | Compare une valeur à une suite de cases (égal, intervalle, liste, texte, regex, expression…) : if / else if / else. | oui | `cases`, `default` |
| [`retry`](references/services/retry.md) | Retry | Exécute des étapes et les réessaie jusqu'à N tentatives en cas d'erreur. | oui | `body` |
| [`set`](references/services/set.md) | Set | Calcule une expression (calculs, texte, casts, dates) et la stocke dans une variable globale. | oui | — |
| [`speaker`](references/services/speaker.md) | Speaker | Lit un texte à voix haute (synthèse vocale). | non | — |
| [`vibrate`](references/services/vibrate.md) | Vibrate | Fait vibrer le smartphone pendant le nombre de secondes choisi. | oui | — |
| [`wait`](references/services/wait.md) | Wait | Attend un nombre de secondes. | non | — |
