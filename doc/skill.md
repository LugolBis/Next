# Skill — Générer des étapes JSON pour les services Next

Ce document décrit l'API de chaque service Next. Il est destiné à une IA (ou un développeur) qui doit produire des fichiers JSON valides représentant une étape d'activity.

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
- `params` : toutes les valeurs sont des **chaînes** (même pour INT / DECIMAL / BOOLEAN).
  - entier `"5"`, décimal `"0.5"`, booléen `"true"` / `"false"`.
- `$NOM` dans une valeur référence la variable `NOM` (substituée avant l'exécution).
- `id` : **UUID v4 unique** — généré aléatoirement, jamais réutilisé entre étapes.
- `outputVariable` : si non `null` **et** si le service produit une sortie, elle y est stockée.
- Paramètre **variableList** : valeur = tableau JSON de noms de variables (ex. `["$T0", "$T1"]`).
- Paramètre **expression** : valeur = expression Kotlin-like à analyser (ex. `"$I >= 5 && time($T1) - time($T0) < 3000"`).

## Services disponibles

### `bi` — BI

Service `bi` : persiste dans SQLite (table `runs`) les variables choisies pour le run courant.

Le paramètre `variables_a_stocker` contient des **noms** de variables (`["$T0", "$T_DETECT"]` ou
`T0, T_DETECT`) : l'engine ne les substitue pas (`variableList = true`) ; le service lit leurs valeurs
dans le contexte d'exécution. La clé du run est `(id de l'activity, instant de démarrage du run)` ;
plusieurs étapes `bi` dans une même exécution fusionnent leurs variables dans la même ligne.

Sortie : l'instant de démarrage du run (epoch millis), clé de la ligne enregistrée.

- **requiresForeground** : non
- **Produit une sortie** : oui — la stocker via `outputVariable`

| Paramètre | Type | Obligatoire | Défaut | Description |
|-----------|------|-------------|--------|-------------|
| `variables_a_stocker` | STRING | oui | — | Noms des variables à stocker : ["$T0", "$T_DETECT"] ou T0, T_DETECT *(liste de variables)* |

**Exemple :**

```json
{
  "id": "<uuid-v4>",
  "serviceId": "bi",
  "params": {
    "variables_a_stocker": "<variables_a_stocker>"
  },
  "outputVariable": "<BI_OUTPUT>"
}
```

### `case` — Case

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

- **requiresForeground** : non
- **Produit une sortie** : oui — la stocker via `outputVariable`

| Paramètre | Type | Obligatoire | Défaut | Description |
|-----------|------|-------------|--------|-------------|
| `operator` | STRING | non | `case` | == != < <= > >=  ·  between (a, b)  ·  in (a, b, c…)  ·  contains  ·  startsWith  ·  endsWith  ·  matches (regex)  ·  isEmpty  ·  expression (test libre) |
| `operands` | STRING | non | — | Valeur(s) de comparaison, séparées par des virgules. Ex. 5  ·  1, 10  ·  "a", "b"  ·  $LIMITE  ·  $A > 3 && $B < 2 (avec « expression ») |
| `negate` | BOOLEAN | non | `false` | Inverser le test (NOT) |
| `breakAfter` | BOOLEAN | non | `true` | true : s'arrêter après ce case (else if) · false : continuer d'évaluer les cases suivants |

**Slots (étapes imbriquées)** :

- `body` — Alors : Étapes exécutées si le test réussit.

**Exemple :**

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

### `clock` — Clock

Service `clock` : renvoie l'instant courant en **output**. Nommez la variable de sortie de l'étape
(ex. `T0`) pour la réutiliser ensuite (`$T0`, service `bi`, dashboards…).

Paramètres : `format` (`ISO` par défaut ou `EPOCH_MILLIS`) et `zone` (`Europe/Paris` par défaut, `UTC`…).

- **requiresForeground** : non
- **Produit une sortie** : oui — la stocker via `outputVariable`

*Aucun paramètre.*

**Exemple :**

```json
{
  "id": "<uuid-v4>",
  "serviceId": "clock",
  "params": {},
  "outputVariable": "<CLOCK_OUTPUT>"
}
```

### `condition` — Condition

Service `condition` : évalue une expression booléenne et renvoie `true` ou `false` en sortie.
Typiquement placé dans l'emplacement « Arrêter quand » d'un `loop`, mais utilisable partout
(sortie nommée → `$OK`, `failIfFalse` pour interrompre l'activity).

L'expression n'est **jamais substituée textuellement** : les `$NOM` sont liés aux variables au moment de
l'évaluation, avec leur type (nombre, booléen, texte). Casts, arithmétique, comparaisons, fonctions : voir
`core/expr/ExpressionHelp.kt`. Exemples : `$I >= 5`, `time($T1) - time($T0) < 1000`, `now() - time($T0) > seconds(10)`.

- **requiresForeground** : non
- **Produit une sortie** : oui — la stocker via `outputVariable`

| Paramètre | Type | Obligatoire | Défaut | Description |
|-----------|------|-------------|--------|-------------|
| `expression` | STRING | oui | — | Expression booléenne. Ex. $I >= 5  ·  $NOM == "Alice"  ·  time($T1) - time($T0) < 1000 *(expression)* |
| `failIfFalse` | BOOLEAN | non | `false` | Interrompre l'activity si la condition est fausse |

**Exemple :**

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

### `dashboard` — DashBoard

Service `dashboard` : évalue un DashBoard enregistré (via l'API BI) et renvoie son **résumé texte**
en output (ex. « Temps de réaction: Mesures 12, Moyenne 842 ms, … »), réutilisable par exemple par un
service `speaker` (`$SUMMARY`). L'affichage graphique est l'écran « Previous » de l'application.

- **requiresForeground** : non
- **Produit une sortie** : oui — la stocker via `outputVariable`

| Paramètre | Type | Obligatoire | Défaut | Description |
|-----------|------|-------------|--------|-------------|
| `dashboard` | STRING | oui | — | Nom (ou identifiant) du DashBoard à évaluer |

**Exemple :**

```json
{
  "id": "<uuid-v4>",
  "serviceId": "dashboard",
  "params": {
    "dashboard": "<dashboard>"
  },
  "outputVariable": "<DASHBOARD_OUTPUT>"
}
```

### `listener` — Listener

Écoute le micro jusqu'à entendre un mot-clé (« next ») et renvoie l'heure de détection (ex. T_DETECT).

- **requiresForeground** : oui
- **Permissions Android** : `android.permission.RECORD_AUDIO`
- **Produit une sortie** : oui — la stocker via `outputVariable`

| Paramètre | Type | Obligatoire | Défaut | Description |
|-----------|------|-------------|--------|-------------|
| `keyword` | STRING | non | `next` | Mot à détecter |
| `language` | STRING | non | `en-US` | Langue de reconnaissance (ex. en-US, fr-FR) |
| `timeoutSeconds` | INT | non | `0` | Abandon après N secondes (0 = attendre indéfiniment) |
| `preferOffline` | BOOLEAN | non | `false` | Préférer la reconnaissance hors-ligne si disponible |

**Exemple :**

```json
{
  "id": "<uuid-v4>",
  "serviceId": "listener",
  "params": {
    "keyword": "next",
    "language": "en-US",
    "timeoutSeconds": "0",
    "preferOffline": "false"
  },
  "outputVariable": "<LISTENER_OUTPUT>"
}
```

### `loop` — Loop

Service `loop` : répète les étapes de l'emplacement **« Répéter »**. Les boucles peuvent s'imbriquer.

Arrêt de la boucle (le premier qui survient) :
 - `times` : nombre d'itérations ;
 - l'emplacement **« Arrêter quand »** : on y place une étape (typiquement `condition`) ; la **sortie de la dernière
   étape** doit valoir `true` pour arrêter. Évalué **après** chaque itération (do-while) ou **avant** (`checkFirst`) ;
 - `maxIterations` : garde-fou, **uniquement sans `times`** — atteint, la boucle échoue (elle ne s'arrête pas en silence).

Variables : tout ce qui est visible avant la boucle l'est dedans ; ce que les étapes y définissent (leur variable de
sortie) reste visible **après**. Seule exception, `indexVariable` : numéro d'itération (1, 2, …) **local à la boucle**,
qui masque puis restaure une variable de même nom (des boucles imbriquées peuvent donc réutiliser `I` sans conflit).

Sortie : le nombre d'itérations effectuées.

Une pause de 1 ms sépare les itérations : l'exécution se fait sur le thread principal, une boucle sans aucune
attente (ex. une simple condition) le figerait.

- **requiresForeground** : non
- **Produit une sortie** : oui — la stocker via `outputVariable`

| Paramètre | Type | Obligatoire | Défaut | Description |
|-----------|------|-------------|--------|-------------|
| `times` | INT | non | — | Nombre d'itérations (vide : jusqu'à la condition d'arrêt) |
| `indexVariable` | STRING | non | — | Variable recevant le n° d'itération (1, 2…), locale à la boucle. Ex. I |
| `checkFirst` | BOOLEAN | non | `false` | Évaluer la condition d'arrêt avant chaque itération (while) au lieu d'après (do-while) |
| `maxIterations` | INT | non | `1000` | Garde-fou sans « times » : au-delà, la boucle échoue |

**Slots (étapes imbriquées)** :

- `body` — Répéter : Étapes exécutées à chaque itération.
- `stopWhen` — Arrêter quand : Étapes évaluées pour décider d'arrêter ; la sortie de la dernière (ex. Condition) doit valoir true.

**Exemple :**

```json
{
  "id": "<uuid-v4>",
  "serviceId": "loop",
  "params": {
    "checkFirst": "false",
    "maxIterations": "1000"
  },
  "outputVariable": "<LOOP_OUTPUT>",
  "slots": {
    "body": [],
    "stopWhen": []
  }
}
```

### `match` — Match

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

- **requiresForeground** : non
- **Produit une sortie** : oui — la stocker via `outputVariable`

| Paramètre | Type | Obligatoire | Défaut | Description |
|-----------|------|-------------|--------|-------------|
| `subject` | STRING | non | — | Valeur à comparer, évaluée une fois (variable ou expression). Ex. $ETAT  ·  lower($REPONSE). Inutile si les cases utilisent « expression ». Disponible ensuite dans $$SUBJECT_VARIABLE. *(expression)* |

**Slots (étapes imbriquées)** :

- `cases` — Cases : Évalués dans l'ordre. « break » (défaut) arrête au premier qui correspond ; sinon la suite est évaluée aussi.
- `default` — Sinon : Exécuté si aucun case ne correspond.

**Exemple :**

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

### `set` — Set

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

- **requiresForeground** : non
- **Produit une sortie** : oui — la stocker via `outputVariable`

| Paramètre | Type | Obligatoire | Défaut | Description |
|-----------|------|-------------|--------|-------------|
| `variable` | STRING | oui | — | Nom de la variable à définir ou écraser, sans « $ ». Ex. TOTAL |
| `expression` | STRING | oui | — | Valeur calculée. Ex. $N + 1  ·  upper($NOM)  ·  time($T1) - time($T0)  ·  "Bonjour " + $NOM *(expression)* |

**Exemple :**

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

### `speaker` — Speaker

Service `speaker` : lit un texte **en anglais** avec le moteur `TextToSpeech` d'Android
(voix de synthèse « Google Traduction »). Suspend jusqu'à la fin de la lecture.

Le moteur TTS est créé paresseusement au premier appel (initialisation asynchrone attendue
proprement → plus d'erreur « TTS non initialisé ») puis libéré via [release].

- **requiresForeground** : non
- **Produit une sortie** : non

| Paramètre | Type | Obligatoire | Défaut | Description |
|-----------|------|-------------|--------|-------------|
| `text` | STRING | oui | — | Texte à lire ; peut contenir $VARIABLE |
| `speechRate` | DECIMAL | non | `1.0` | Vitesse de lecture (1.0 = normale) |

**Exemple :**

```json
{
  "id": "<uuid-v4>",
  "serviceId": "speaker",
  "params": {
    "text": "<text>",
    "speechRate": "1.0"
  },
  "outputVariable": null
}
```

### `vibrate` — Vibrate

Fait vibrer le smartphone pendant le nombre de secondes choisi.

- **requiresForeground** : non
- **Produit une sortie** : oui — la stocker via `outputVariable`

| Paramètre | Type | Obligatoire | Défaut | Description |
|-----------|------|-------------|--------|-------------|
| `seconds` | DECIMAL | non | `1` | Durée en secondes (decimales authorisées, e.g. 0.5) max 60. |

**Exemple :**

```json
{
  "id": "<uuid-v4>",
  "serviceId": "vibrate",
  "params": {
    "seconds": "1"
  },
  "outputVariable": "<VIBRATE_OUTPUT>"
}
```

### `wait` — Wait

Service `wait` : fait une pause. Sert aussi d'exemple minimal d'extension (voir README).

- **requiresForeground** : non
- **Produit une sortie** : non

| Paramètre | Type | Obligatoire | Défaut | Description |
|-----------|------|-------------|--------|-------------|
| `seconds` | DECIMAL | oui | — | Durée de la pause en secondes |

**Exemple :**

```json
{
  "id": "<uuid-v4>",
  "serviceId": "wait",
  "params": {
    "seconds": "<decimal>"
  },
  "outputVariable": null
}
```
