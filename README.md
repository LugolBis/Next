<p align="center">
  <img src="design/logo.svg" width="280" alt="Next" style="background-color: white; border-radius: 20px;">
</p>

<h3 align="center">Say it. Chain it. Measure it.</h3>

<p align="center">
  <a href="https://github.com/LugolBis/Next/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/LugolBis/Next"></a>
  <a href="https://github.com/LugolBis/Next/actions/workflows/build.yml"><img alt="Build" src="https://github.com/LugolBis/Next/actions/workflows/build.yml/badge.svg"></a>
  <img alt="Android 8.0+" src="https://img.shields.io/badge/Android-8.0%2B-3DDC84?logo=android&logoColor=white">
  <img alt="Kotlin" src="https://img.shields.io/badge/Kotlin-Jetpack%20Compose-7F52FF?logo=kotlin&logoColor=white">
</p>

<p align="center">
  <a href="#getting-started">Getting Started</a> ·
  <a href="#architecture">Architecture</a> ·
  <a href="#cicd-and-fork-notes">CI/CD &amp; fork notes</a>
</p>

---

**Next turns your phone into a programmable, voice-driven lab.** Snap small *services* together - listen for a word, speak, timestamp, record, visualise - into **activities**, then run them hands-free, even with the screen off.

How fast do you *really* react? Say "next" and Next tells you, to the millisecond, run after run, with charts to prove it.

## Why you'll like it

- 🧩 **Compose, don't code.** Build an activity by stacking services in a visual editor. Variables (`$T0`, `$WORD`) flow from one step to the next.
- 🎙️ **Always listening.** The Listener runs as an Android foreground service, so it keeps working while your screen is locked.
- 📊 **Analytics built in.** Persist any variable of any run, then explore min / max / average / median, deltas between timestamps and run cadence on custom dashboards.
- 🔒 **Private by design.** Everything stays on your device (JSON + SQLite). One tap exports a full backup.
- 🔌 **Truly extensible.** A new service is **one Kotlin class and one line of wiring**. No core changes.
- 🚀 **CI included.** Every push produces an installable APK; every tag produces a GitHub Release.
- 📦​ **Update safe.** You can easily update the application without fear data or configuration lost.
- 🔁 **Loops and conditions.** Nest blocks, repeat steps N times or until a condition holds, with real variable scoping and a small expression language (casts, arithmetic, comparisons).

## What's in the box

| Service | What it does | Output you can reuse |
|---|---|---|
| `listener` | Waits for a keyword (default *"next"*), screen on or off | Timestamp of the detection |
| `speaker` | Reads text aloud (English text-to-speech) | - |
| `clock` | Current time (Europe/Paris by default; ISO-8601 or epoch millis) | Timestamp |
| `wait` | Pauses for N seconds | - |
| `loop` | A **block**: repeats nested steps N times and/or until a stop condition is true; loops nest | Number of iterations |
| `condition` | Evaluates an expression (casts, arithmetic, comparisons) | `true` / `false` |
| `bi` | Saves chosen variables of the current run to local SQLite | Run key |
| `dashboard` | Evaluates a dashboard and summarises it in text | Summary text |

---

## Getting Started

### 1. Install the app

| Channel | Built from | Get it |
|---|---|---|
| **Release** (recommended) | Tagged versions `vX.Y.Z` | 📦 [**Latest release**](https://github.com/LugolBis/Next/releases/latest) → download `Next-<version>.apk` from *Assets* · [all releases](https://github.com/LugolBis/Next/releases) |
| **Debug** (bleeding edge) | Every push to `main` | 🛠️ [**Latest debug build**](https://github.com/LugolBis/Next/actions/workflows/build.yml?query=branch%3Amain) → open the newest green run → *Artifacts* → `next-debug-apk` |

> **Replace the placeholders once.** The links in this README point to `LugolBis/Next`. After forking or cloning, run
> `sed -i 's#LugolBis/Next#your-user/your-repo#g' README.md`.

> **Good to know.** GitHub only lets *signed-in* users download Actions artifacts (they also expire after 30 days). Releases are public and permanent. If you want a login-free link to the latest debug build, see [CI/CD and fork notes](#cicd-and-fork-notes).

**Sideload it**

1. Download the `.apk` on your phone (or copy it over).
2. Allow *Install unknown apps* for your browser / file manager when Android asks.
3. Open the APK and tap **Install** - or, from a computer: `adb install -r Next-<version>.apk`.
4. On first run, allow the **microphone** and **notifications** (Android 13+).

Updating? Install the new APK **over** the old one: your activities, dashboards and runs are kept, as long as both APKs are signed with the same key (details in [CI/CD and fork notes](#cicd-and-fork-notes)).

*Requirements: Android 8.0+ (API 26). A real device is strongly recommended - speech recognition and text-to-speech rely on Google services and on the English voice being installed.*

### 2. Build your first activity (60 seconds)

Let's measure a reaction time. Open the **Next** tab, tap **+**, and add these steps:

| # | Service | Parameters | Store output in variable |
|---|---|---|---|
| 1 | `speaker` | `text` = `Say next now` | - |
| 2 | `clock` | *(defaults)* | `T0` |
| 3 | `listener` | *(defaults)* | `T_DETECT` |
| 4 | `bi` | `variables_a_stocker` = `["$T0", "$T_DETECT"]` | - |

Tap ▶, say "next", repeat a few times. Then open the **Previous** tab → **+** → pick your activity → *Add a metric* → **Delta between two variables** (`T0` → `T_DETECT`, chart: *Bars*). That's your reaction-time dashboard.

**Variables in 30 seconds.** Write `$NAME` or `${NAME}` in any parameter; Next substitutes it before the service runs (`$$` gives a literal `$`). Each step can store its output in a named variable that every later step can read.

### 3. Run it from source

```bash
git clone https://github.com/LugolBis/Next.git && cd Next
gradle wrapper --gradle-version 8.9        # once - or just open the folder in Android Studio
./gradlew testDebugUnitTest installDebug   # unit tests, then install on the connected device
```

You need JDK 17 and the Android SDK (platform 35).

### 4. Add your own service

A service is a Kotlin class that implements one small interface. Next discovers it, lists it in the editor, generates its parameter form, validates its inputs, handles permissions and errors, and runs it in sequence. All you write is the *what*.

#### The service contract

```kotlin
interface NextService {
    val id: String                                   // stable key stored in JSON, e.g. "random"
    val displayName: String                          // name shown in the editor
    val description: String                          // one-liner shown in the service picker
    val parameters: List<ParamSpec> get() = emptyList()          // the input schema
    val requiredPermissions: List<String> get() = emptyList()    // Android permissions to obtain before running
    val requiresForeground: Boolean get() = false                // keep running with the screen off
    suspend fun execute(context: ExecutionContext, params: ServiceParams): ServiceResult
    fun release() {}                                 // free heavy resources (called after each run)
}
```

| Piece | What you need to know |
|---|---|
| `ParamSpec(name, type, required, defaultValue, description)` | One named input. `type` is `STRING`, `INT`, `DECIMAL` or `BOOLEAN`. Defaults are applied and types are checked **before** `execute` is called. |
| `ServiceParams` | The resolved inputs: `string("x")`, `int("x")`, `double("x")`, `boolean("x")`. `$VARIABLES` are already substituted. |
| `ExecutionContext` | Read-only snapshot: `activityId`, `activityName`, `variables` (globals + earlier outputs), `runStartedAtMillis`. |
| `ServiceResult` | `Success(output)` - the optional `output` string lands in the variable the user named for that step. Or throw. |
| Errors | Throw a `NextException` (`InvalidParameterException`, `ServiceUnavailableException`, `ServiceTimeoutException`, `PermissionDeniedException`…). The message is shown on the run screen and the activity stops cleanly. Any other exception is wrapped for you. |
| `requiresForeground` | `true` makes any activity containing your service run under a foreground service (persistent notification, wake lock), so it survives a locked screen. |

**Rules of the road**

- **The `id` is forever.** It is persisted in users' JSON; duplicates fail fast at startup.
- **Be cancel-safe.** *Stop* cancels your coroutine. Use `delay`, `suspendCancellableCoroutine`, `invokeOnCancellation { … }` and release hardware promptly.
- **Don't block the main thread.** Runs happen on `Dispatchers.Main.immediate`; hop to `withContext(Dispatchers.IO)` for heavy work.
- **Services are singletons.** Create costly resources lazily and free them in `release()`.
- **Need an Android `Context`?** Inject it: `@Inject constructor(@ApplicationContext private val context: Context)`.
- **Outputs are strings.** Format them so other steps (and the BI statistics) can parse them.

#### Step 1 - Write the service

Create `app/src/main/java/com/next/app/services/RandomService.kt`:

```kotlin
package com.next.app.services

import com.next.app.core.service.*
import javax.inject.Inject
import javax.inject.Singleton
import kotlin.random.Random

@Singleton
class RandomService @Inject constructor() : NextService {
    override val id = "random"
    override val displayName = "Random"
    override val description = "Returns a random integer between min and max (inclusive)."
    override val parameters = listOf(
        ParamSpec("min", ParamType.INT, required = false, defaultValue = "1", description = "Lower bound (inclusive)"),
        ParamSpec("max", ParamType.INT, required = false, defaultValue = "6", description = "Upper bound (inclusive)"),
    )

    override suspend fun execute(context: ExecutionContext, params: ServiceParams): ServiceResult {
        val min = params.int("min")
        val max = params.int("max")
        if (min > max) throw InvalidParameterException("max", "must be greater than or equal to min")
        return ServiceResult.Success(output = Random.nextInt(min, max + 1).toString())
    }
}
```

#### Step 2 - Register it

In `app/src/main/java/com/next/app/di/ServicesModule.kt`, add the import and **one line**:

```kotlin
@Binds @IntoSet abstract fun random(impl: RandomService): NextService
```

That's the whole integration: Hilt collects every `@IntoSet` binding into the service registry. No other file changes.

#### Step 3 - Declare permissions or background needs (only if applicable)

- Android permission → add it to `requiredPermissions` (Next requests it at run time) **and** to `AndroidManifest.xml`.
- Must work with the screen off → `override val requiresForeground = true`.
  > The bundled foreground service is declared with type `microphone`. If your service needs another type (location, camera…), update `android:foregroundServiceType` in the manifest, the matching `FOREGROUND_SERVICE_*` permission, and the type passed in `RunForegroundService`.

#### Step 4 - Test it

The contract is plain Kotlin, so a JVM test is enough - `app/src/test/java/com/next/app/services/RandomServiceTest.kt`:

```kotlin
class RandomServiceTest {
    @Test fun `returns a value within bounds`() = runTest {
        val result = RandomService().execute(
            ExecutionContext(activityId = "a", activityName = "a", variables = emptyMap(), runStartedAtMillis = 0),
            ServiceParams(mapOf("min" to "3", "max" to "3")),
        ) as ServiceResult.Success
        assertEquals("3", result.output)
    }
}
```

#### Step 5 - Use it

Reinstall, open the activity editor and pick **Random** in the service list. Store its output in `DICE`, add a `speaker` with `You rolled $DICE`, add `DICE` to `bi`, and chart it with a dashboard's *Statistics of a variable* metric. Your service is now a first-class citizen.

### 5. Forking and shipping your own build?

Read **[CI/CD and fork notes ↓](#cicd-and-fork-notes)** first - it covers signing, data safety across updates, secrets, and the guard rails you'll want to keep.

---

## Architecture

Next is service-oriented: the app knows **a contract**, not a list of features. Services plug into a registry; an engine runs them in order and threads variables between them; everything the UI shows comes from a small set of local stores.

```mermaid
flowchart TB
    subgraph UI["UI · Jetpack Compose"]
        ED["Activity editor"]
        RUN["Run screen"]
        DASH["Dashboards"]
    end

    subgraph RT["Runtime"]
        CTRL["Run controller<br/>+ foreground service"]
        ENG["Activity engine<br/>variables · permissions · errors"]
        REG["Service registry"]
    end

    subgraph SVC["Services · one contract, any number of plug-ins"]
        L["Listener"]
        SP["Speaker"]
        CK["Clock"]
        BIS["BI"]
        DBS["DashBoard"]
        YOU["Your service"]
    end

    subgraph DATA["Local data"]
        JSON[("JSON files<br/>activities · dashboards")]
        SQL[("SQLite<br/>runs")]
    end

    ED --> JSON
    DASH --> JSON
    RUN --> CTRL --> ENG --> REG --> SVC
    BIS -->|persists variables| SQL
    DASH -->|statistics via the BI API| BIS
    
    DI(["Hilt multibinding<br/>1 class + 1 line"]) -.->|registers| REG
```

- **Contract + registry** - every service implements `NextService`; Hilt multibinding feeds them all to the registry, so adding one never touches the core.
- **A pure-Kotlin engine** - variable substitution, parameter validation, permission checks and error handling live in a framework-free core, tested on the JVM.
- **A run controller that outlives the screen** - it owns the execution and starts the foreground service when a step needs it (e.g. the Listener), which is what lets an activity run with the screen locked.
- **All numbers computed in one place** - the BI layer stores runs and produces every statistic; dashboards only render what it returns.

How a run flows:

```mermaid
sequenceDiagram
    actor U as You
    participant UI as Run screen
    participant RC as Run controller
    participant FS as Foreground service
    participant EN as Engine
    participant SV as Services
    participant DB as SQLite · BI API

    U->>UI: Tap Start
    UI->>UI: Request microphone / notification permissions
    UI->>RC: start(activity)
    opt a step needs background execution (e.g. Listener)
        RC->>FS: start (notification + wake lock)
    end
    RC->>EN: run(activity)
    loop each step, in order
        EN->>EN: substitute variables, apply defaults, validate types
        EN->>SV: execute(context, params)
        SV-->>EN: output, or an error that stops the run
        EN->>EN: store the output in the step's variable
        EN-->>UI: live step status
    end
    Note over SV,DB: a BI step persists the chosen variables as one run
    EN-->>RC: finished
    RC->>FS: stop
    U->>UI: Open a dashboard (Previous tab)
    UI->>DB: ask for statistics
    DB-->>UI: ready-to-render results
```

---

## CI/CD and fork notes

Everything lives in [`.github/workflows/build.yml`](.github/workflows/build.yml).

| Trigger | What happens |
|---|---|
| Push to `main`, pull request, manual run | Guard rails → unit tests → **debug APK** uploaded as artifact `next-debug-apk` (kept 30 days) |
| Tag `vX.Y.Z` | Also builds the **release APK** (`next-release-apk`) and publishes a **GitHub Release** with `Next-X.Y.Z.apk` and generated notes |
| Manual run with `build_release` ticked | Builds the release artifact only (no GitHub Release) |

`versionName` comes from the tag (`v1.2.0` → `1.2.0`); `versionCode` is the workflow run number, so it always increases.

### Fork checklist

1. **Fork, then enable Actions.** GitHub disables workflows on forks until you click *Enable* in the **Actions** tab.
2. **Replace the placeholders** in this README (`sed` one-liner above).
3. **Allow the release step to write.** The workflow requests `contents: write`; if your organisation restricts workflow permissions, grant *Read and write* under *Settings → Actions → General*.
4. **Create a release key** and store it as secrets (*Settings → Secrets and variables → Actions*):
   ```bash
   keytool -genkeypair -v -keystore release.keystore -alias next -keyalg RSA -keysize 2048 -validity 10000
   base64 -w0 release.keystore        # macOS: base64 -i release.keystore
   ```
   Secrets: `KEYSTORE_BASE64` (the output above), `KEYSTORE_PASSWORD`, `KEY_ALIAS`, `KEY_PASSWORD`. Never commit the keystore (it is git-ignored).
5. **Publish a version:** `git tag v1.0.0 && git push origin v1.0.0`.
6. **Shipping under your own name?** Change `applicationId` in `app/build.gradle.kts` so your build can't collide with other installs of Next.

### Subtleties worth knowing

- **Signing decides whether users keep their data.**
  - Debug builds are signed with the committed `app/debug.keystore` (public by design), so every debug APK - from CI or your laptop - shares one signature and installs *over* the previous one, data intact.
  - Release builds use *your* secrets key: a **different signature**. Android refuses to install one over the other, and the only way out is an uninstall, which wipes local data. Stick to one channel per device, or export a backup first (menu ⋮ → *Export backup*).
  - Without the secrets, the release APK silently falls back to the debug key (installable, not Play-Store-ready). The public debug key means anyone could sign an APK that updates yours: **use your own key for real distribution.**
- **Updates keep data; uninstalling doesn't.** Data lives in the app's external files directory and survives in-place updates, but not an uninstall. Backup export/import is the safety net.
- **Artifacts vs releases.** Actions artifacts need a GitHub login and expire; Release assets are public and permanent. For a login-free link to the latest debug build, use the third-party [nightly.link](https://github.com/oprypin/nightly.link) service, or publish debug builds to a rolling `nightly` pre-release, which gives a stable `…/releases/download/nightly/<file>.apk` URL (not configured in this workflow).
- **Pull requests from forks can't read secrets.** They build and test the debug APK but never the signed release - by design.
- **Your services ride the existing pipeline.** Tests under `app/src/test` run on every push, no workflow change needed. DAO tests use Robolectric, which downloads Android jars on its first run: expected on a GitHub runner.
- **Database guard rails - keep them.**
  - The build **fails** if `.fallbackToDestructiveMigration` appears in `app/src/main`.
  - `MigrationsTest` fails if you bump the Room schema version without adding a migration.
  - Room exports schemas to `app/schemas/`: **commit them** (the workflow uploads them as `room-schemas` and warns if they're missing).
- **Foreground-service type.** Your service needing a type other than `microphone` is a manifest + service change, not a CI one - but it's the first thing to check if a background run is refused on Android 14+.
- **Gradle wrapper.** The wrapper isn't committed; the workflow installs Gradle 8.9 itself. Commit `gradlew` and `gradle/wrapper/` to pin your own version: the workflow uses `./gradlew` automatically when it exists.
