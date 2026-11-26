# Next — composez des « activities » à partir de services

Application Android (Kotlin, Jetpack Compose) à **architecture orientée services**.
Une *activity* est une séquence ordonnée d'appels de services (`listener`, `speaker`, …) qui partagent
des **variables globales** (`$WORD`). Les activities sont éditées dans l'app et stockées en JSON.

Exemple : *« dis bonjour »* → `speaker("Say next to continue")` → `listener` (attend « next ») → `speaker("The word is $WORD")` ×2.

---

## 1. Démarrage

```bash
# 1) Une seule fois : générer le wrapper Gradle (gradlew + gradle-wrapper.jar, non versionnés ici)
gradle wrapper --gradle-version 8.9          # ou ouvrir le projet dans Android Studio

# 2) Build + tests + installation sur appareil
./gradlew testDebugUnitTest
./gradlew installDebug
```

Prérequis : JDK 17, Android SDK 35. `minSdk 26`, `targetSdk 35`
(le Play Store exige un `targetSdk` récent : à relever lors de la publication).

> **Appareil réel recommandé** : la reconnaissance vocale et le TTS dépendent des services Google
> (voix anglaise installée : *Paramètres → Synthèse vocale*). Ils sont souvent absents des émulateurs.

---

## 2. Architecture

### 2.1 Vue d'ensemble

```mermaid
flowchart LR
  subgraph UI["ui — Jetpack Compose + ViewModels"]
    List[ActivityListScreen]
    Editor[ActivityEditorScreen]
    Run[RunScreen]
  end
  subgraph Core["core — Kotlin pur (testable en JVM)"]
    Model["Activity · ServiceCall · Variable"]
    Engine[ActivityEngine]
    Resolver[VariableResolver]
    Validator[ActivityValidator]
    Registry[ServiceRegistry]
    Contract["«interface» NextService"]
  end
  subgraph Services["services — implémentations"]
    Listener[ListenerService<br/>SpeechRecognizer]
    Speaker[SpeakerService<br/>TextToSpeech]
    Wait[WaitService]
  end
  subgraph Storage["storage"]
    Repo[JsonActivityRepository] --> File[("filesDir/activities.json")]
  end
  DI{{"di — Hilt<br/>@Binds @IntoSet"}}

  List --> Repo
  Editor --> Repo
  Editor --> Validator
  Run --> Engine
  Engine --> Registry
  Engine --> Resolver
  Registry --> Contract
  Listener -.implémente.-> Contract
  Speaker -.implémente.-> Contract
  Wait -.implémente.-> Contract
  DI -.injecte l'ensemble des services.-> Registry
```

**Règle de dépendance** : `ui → core ← services / storage`. Le `core` ne dépend d'aucune classe Android
(le `Context` est injecté dans les services qui en ont besoin) ; c'est ce qui permet de tester
l'engine et la résolution de variables sans émulateur.

### 2.2 Flux d'exécution d'une activity

```mermaid
sequenceDiagram
  participant UI as RunScreen / RunViewModel
  participant E as ActivityEngine
  participant R as ServiceRegistry
  participant S as NextService

  UI->>E: missingPermissions(activity)
  UI->>UI: demande RECORD_AUDIO si besoin
  UI->>E: run(activity) : Flow<ExecutionEvent>
  loop pour chaque étape (arrêt à la 1re erreur)
    E-->>UI: StepStarted
    E->>R: require(serviceId)
    E->>E: vérifier les permissions
    E->>E: params : défaut → $VARIABLES → validation du type
    E->>S: execute(context, params)
    S-->>E: Success(output?) / exception
    E->>E: output → variable de sortie (si définie)
    E-->>UI: StepSucceeded / StepFailed
  end
  E-->>UI: Finished(success)
```

### 2.3 Choix techniques

| Sujet | Choix | Justification |
|---|---|---|
| UI | Jetpack Compose + Material 3 | Recommandé ; état hoisté dans des ViewModels. |
| DI | **Hilt** | Vérifié à la compilation (une dépendance manquante casse le build, pas l'app) et surtout le **multibinding** `@Binds @IntoSet` : le `ServiceRegistry` reçoit *tous* les services déclarés → ajouter un service = 1 classe + 1 ligne, sans toucher au cœur. Koin serait plus léger mais vérifie au runtime. |
| Asynchrone | Coroutines + Flow | `execute` est `suspend` (annulable) ; l'engine expose un `Flow<ExecutionEvent>`. |
| JSON | kotlinx.serialization | Natif Kotlin, sans réflexion, compatible R8. |
| Services de base | `SpeechRecognizer` / `TextToSpeech` | API Android natives, gratuites, sans bibliothèque tierce. |

---

## 3. Structure du projet

```
Next/
├── .github/workflows/build.yml          # CI/CD : tests, APK debug/release, GitHub Release
├── build.gradle.kts · settings.gradle.kts · gradle.properties
├── gradle/libs.versions.toml            # versions centralisées
└── app/
    ├── build.gradle.kts · proguard-rules.pro
    └── src/
        ├── main/
        │   ├── AndroidManifest.xml       # RECORD_AUDIO + <queries> (SpeechRecognizer / TTS)
        │   ├── res/ …
        │   └── java/com/next/app/
        │       ├── NextApplication.kt · MainActivity.kt
        │       ├── core/                         # ★ Kotlin pur
        │       │   ├── service/  NextService.kt · ServiceModel.kt (ParamSpec, ServiceParams, ServiceResult…) · NextErrors.kt
        │       │   ├── model/    Activity.kt (Activity, ServiceCall, Variable) · SampleActivities.kt
        │       │   ├── registry/ ServiceRegistry.kt
        │       │   ├── engine/   ActivityEngine.kt · VariableResolver.kt · ActivityValidator.kt · ExecutionEvent.kt
        │       │   └── permission/ PermissionChecker.kt
        │       ├── services/     ListenerService.kt · SpeakerService.kt · WaitService.kt
        │       ├── storage/      ActivityRepository.kt · JsonActivityRepository.kt · ActivitiesFile.kt
        │       ├── platform/     AndroidPermissionChecker.kt
        │       ├── di/           ServicesModule.kt (★ enregistrement) · AppModule.kt
        │       └── ui/           theme/ · navigation/ · list/ · editor/ · run/
        └── test/java/com/next/app/
            ├── core/    VariableResolverTest.kt · ActivityEngineTest.kt
            └── storage/ JsonActivityRepositoryTest.kt
```

---

## 4. Concepts clés

### Contrat d'un service

```kotlin
interface NextService {
    val id: String                       // "speaker" — stable, stocké dans le JSON
    val displayName: String
    val description: String
    val parameters: List<ParamSpec>      // schéma : nom, type, obligatoire, défaut
    val requiredPermissions: List<String>
    suspend fun execute(context: ExecutionContext, params: ServiceParams): ServiceResult
    fun release() {}
}
```

### Variables

* Définies au niveau de l'activity : `WORD = "hello"`.
* Référencées dans n'importe quel paramètre : `$WORD` ou `${WORD}` (utile collé à du texte : `${WORD}s`).
* `$$` produit un `$` littéral ; `$5` reste inchangé. La substitution n'est pas récursive.
* Une variable inconnue **échoue l'étape** avec un message clair (`Variable non définie : $WORD`).
* **Sortie de service** : si une étape renseigne « Stocker la sortie dans la variable » (`HEARD`), les étapes suivantes peuvent utiliser `$HEARD` (ex. le texte entendu par `listener`).

### Paramètres des services fournis

| Service | Paramètre | Type | Défaut | Rôle |
|---|---|---|---|---|
| `speaker` | `text` * | texte | — | Texte lu en anglais (voix TTS) |
| | `speechRate` | décimal | `1.0` | Vitesse |
| `listener` | `keyword` | texte | `next` | Mot à détecter |
| | `language` | texte | `en-US` | Langue de reconnaissance |
| | `timeoutSeconds` | entier | `0` | Abandon après N s (0 = infini) |
| | `preferOffline` | booléen | `false` | Préférer l'hors-ligne |
| `wait` | `seconds` * | décimal | — | Pause |

Utiliser `listener` **depuis du code Kotlin** (hors activity) : `listenerService.detections("next")` renvoie un `Flow<String>` qui émet à chaque détection.

### Format JSON (`filesDir/activities.json`, versionné)

```json
{
    "version": 1,
    "activities": [
        {
            "id": "demo-activity",
            "name": "Démo : dis « next »",
            "description": "",
            "variables": [ { "name": "WORD", "value": "hello" } ],
            "steps": [
                { "id": "…", "serviceId": "speaker", "params": { "text": "Say next to continue" } },
                { "id": "…", "serviceId": "listener", "params": {}, "outputVariable": "HEARD" },
                { "id": "…", "serviceId": "speaker", "params": { "text": "The word is $WORD" } },
                { "id": "…", "serviceId": "speaker", "params": { "text": "I repeat: ${WORD}" } }
            ]
        }
    ]
}
```

Écriture atomique (fichier `.tmp` puis renommage) ; fichier illisible ou de version future → copié en `activities.json.corrupt`, rien n'est perdu.
Pour faire évoluer le format : incrémenter `ActivitiesFile.CURRENT_VERSION` et compléter `migrate()`.

---

## 5. Guide : ajouter un nouveau service (≈ 5 minutes)

**Checklist**

1. [ ] Créer `app/src/main/java/com/next/app/services/MonService.kt` implémentant `NextService`, annoté `@Singleton` avec un `@Inject constructor(...)`.
2. [ ] Choisir un `id` **unique et définitif** (ex. `"vibrator"`).
3. [ ] Déclarer les `parameters` (nom, type, obligatoire, défaut) → l'éditeur affiche automatiquement les champs.
4. [ ] Déclarer `requiredPermissions` si besoin → l'engine/l'UI gèrent la demande.
5. [ ] Dans `execute` : lire les paramètres via `params.string/int/double/boolean`, lancer une `NextException` en cas d'erreur, et rester **annulable** (`delay`, `suspendCancellableCoroutine`…).
6. [ ] Libérer les ressources lourdes dans `release()`.
7. [ ] Enregistrer le service dans `di/ServicesModule.kt` : `@Binds @IntoSet abstract fun monService(impl: MonService): NextService`
8. [ ] (Recommandé) Ajouter un test unitaire.

**Exemple minimal** — c'est exactement `WaitService.kt` :

```kotlin
@Singleton
class WaitService @Inject constructor() : NextService {
    override val id = "wait"
    override val displayName = "Wait"
    override val description = "Attend un nombre de secondes."
    override val parameters = listOf(
        ParamSpec("seconds", ParamType.DECIMAL, description = "Durée de la pause en secondes"),
    )

    override suspend fun execute(context: ExecutionContext, params: ServiceParams): ServiceResult {
        val seconds = params.double("seconds")
        if (seconds < 0) throw InvalidParameterException("seconds", "doit être positif ou nul")
        delay((seconds * 1000).toLong())          // annulable
        return ServiceResult.Success()            // ou Success(output = "…") pour alimenter une variable
    }
}
```

```kotlin
// di/ServicesModule.kt — la seule ligne à ajouter
@Binds @IntoSet abstract fun wait(impl: WaitService): NextService
```

Aucun autre fichier à modifier : registre, éditeur, validation et moteur le découvrent seuls.

---

## 6. Bonnes pratiques et points d'attention

**Permissions**
* `RECORD_AUDIO` est demandée **à l'exécution**, juste avant le démarrage, uniquement si l'activity contient un service qui la déclare (`ActivityEngine.missingPermissions`). En cas de refus, l'écran propose d'ouvrir les paramètres de l'app.
* L'engine revérifie la permission avant chaque appel (défense en profondeur) : échec propre `PermissionDeniedException`.
* Android 11+ : le `<queries>` du manifeste est **indispensable** pour que `SpeechRecognizer` et `TextToSpeech` trouvent leurs moteurs.

**Cycle de vie**
* Le micro n'écoute que tant que le `Flow` est collecté : annuler (bouton *Arrêter*, retour arrière) détruit le `SpeechRecognizer` et arrête la voix.
* Le TTS est créé paresseusement et libéré par `ServiceRegistry.releaseAll()` à la fermeture de l'écran d'exécution (`RunViewModel.onCleared`).
* L'exécution est volontairement **au premier plan** (écran maintenu allumé) : depuis Android 14, l'accès micro en arrière-plan impose un *foreground service* de type `microphone` (évolution possible, hors périmètre ici).

**Gestion d'erreurs** — toutes les erreurs deviennent un `StepFailed` lisible, sans plantage : service introuvable, variable non résolue, paramètre invalide/mal typé, permission refusée, TTS non initialisé / voix absente, reconnaissance indisponible, timeout, exception inattendue (encapsulée). Validation statique avant sauvegarde (`ActivityValidator`) : nom, variables (syntaxe, doublons), services connus, paramètres obligatoires, variables référencées mais jamais définies.

**Testabilité** — `core` sans dépendance Android ; `PermissionChecker` et `ActivityRepository` sont des interfaces ; tests fournis : substitution de variables (ex. `$WORD` dans deux appels `speaker`), sortie → variable, service inconnu, permission manquante, valeurs par défaut, types, exception encapsulée, persistance (aller-retour, fichier corrompu, version future).

**Limites connues**
* `SpeechRecognizer` n'est pas un vrai *wake-word engine* : il est relancé en boucle (résultats partiels pour réagir vite). Certains appareils émettent un **bip** à chaque relance, et la reconnaissance peut nécessiter le réseau. Alternative gratuite pour un vrai mot-clé hors-ligne : **Vosk** (Apache 2.0) à brancher derrière `ListenerService` sans changer le contrat.
* Réordonner les étapes se fait avec ▲▼ (le drag & drop est une amélioration possible).
* Les libellés de l'UI sont en français dans le code ; les extraire dans `strings.xml` pour l'internationalisation.

---

## 7. CI/CD — `.github/workflows/build.yml`

| Événement | Actions |
|---|---|
| `push` sur `main`, `pull_request`, `workflow_dispatch` | tests unitaires → APK **debug** → *artifact* `next-debug-apk` (onglet **Actions**) |
| tag `vX.Y.Z` (ou dispatch avec « build_release ») | + APK **release** (artifact `next-release-apk`) |
| tag `vX.Y.Z` | + **GitHub Release** avec l'APK (`Next-X.Y.Z.apk`) et notes générées |

Le `versionName` vient du tag, le `versionCode` du numéro d'exécution.

**Signer l'APK release** (sans ces secrets, l'APK est signé avec la clé *debug* : installable, non publiable) :

```bash
keytool -genkeypair -v -keystore release.keystore -alias next -keyalg RSA -keysize 2048 -validity 10000
base64 -w0 release.keystore      # macOS : base64 -i release.keystore
```

*Settings → Secrets and variables → Actions* : `KEYSTORE_BASE64`, `KEYSTORE_PASSWORD`, `KEY_ALIAS`, `KEY_PASSWORD`.
Ne commitez jamais le keystore (déjà exclu par `.gitignore`).

Publier une version : `git tag v1.0.0 && git push origin v1.0.0`.

> Le workflow installe Gradle 8.9 lui-même (`gradle/actions/setup-gradle`) ; il utilise `./gradlew` si vous le versionnez.
> Pensez à activer Dependabot pour les actions et les dépendances.
