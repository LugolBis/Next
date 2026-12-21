<p align="center">
  <img src="design/logo.svg" width="280" alt="Next" style="background-color: white; border-radius: 20px;">
</p>

<h3 align="center">Say it. Chain it. Measure it.</h3>

<p align="center">
  <a href="https://github.com/LugolBis/Next/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/LugolBis/Next"></a>
  <a href="https://github.com/LugolBis/Next/actions/workflows/build.yml"><img alt="Build" src="https://github.com/LugolBis/Next/actions/workflows/build.yml/badge.svg"></a>
  <img alt="Android 8.0+" src="https://img.shields.io/badge/Android-8.0%2B-3DDC84?logo=android&logoColor=white">
  <img alt="iOS 15+" src="https://img.shields.io/badge/iOS-15%2B-000000?logo=apple&logoColor=white">
  <img alt="Rust" src="https://img.shields.io/badge/Rust-Dioxus-DEA584?logo=rust&logoColor=white">
</p>

<p align="center">
  <a href="#getting-started">Getting Started</a> ·
  <a href="#your-data">Your data</a> ·
  <a href="#ios-what-works-and-what-does-not">iOS limits</a> ·
  <a href="#architecture">Architecture</a> ·
  <a href="#cicd-and-fork-notes">CI/CD &amp; fork notes</a>
</p>

---

**Next turns your phone into a programmable, voice-driven lab.** Snap small *services* together - listen for a word, speak, timestamp, record, visualise - into **activities**, then run them hands-free, even with the screen off.

How fast do you *really* react? Say "next" and Next tells you, to the millisecond, run after run, with charts to prove it.

## Why you'll like it

- 🧩 **Compose, don't code.** Build an activity by stacking services in a visual editor. Variables (`$T0`, `$WORD`) flow from one step to the next.
- 🎙️ **Always listening, always offline.** Recognition runs on the device through an open-source engine (Vosk), on a language pack you install once. No speech service, no network call while listening. On Android a foreground service of type `microphone` keeps it alive with the screen locked; on iOS the ground is shakier - read [iOS: what works and what does not](#ios-what-works-and-what-does-not).
- 📊 **Analytics built in.** Persist any variable of any run, then explore min / max / average / median, deltas between timestamps and run cadence on custom dashboards.
- 🔒 **Private by design.** Everything stays on your device (JSON + SQLite). One tap exports a full backup.
- 🔌 **Truly extensible.** A new service is **one Rust type and one line of wiring**. No core changes.
- 📱 **One codebase, two phones.** The same Rust builds the Android and the iOS app; only a manifest, a plist and one small Java shim are platform-specific. Android is the platform this was written for and tested on; iOS is a port with [known limits](#ios-what-works-and-what-does-not).
- 🚀 **CI included.** Every push builds and tests; every tag publishes installable packages for both platforms.
- 📦 **Update safe.** A new version installs over the old one and keeps your activities, dashboards and runs - see [Your data](#your-data).
- 🔁 **Loops and conditions.** Nest blocks, repeat steps N times or until a condition holds, with real variable scoping and a small expression language (casts, arithmetic, comparisons).

## What's in the box

| Service | What it does | Output you can reuse |
|---|---|---|
| `listener` | Waits for a keyword (default *"next"*), screen on or off, entirely offline | Timestamp of the detection |
| `speaker` | Reads text aloud (platform text-to-speech) | - |
| `clock` | Current time (Europe/Paris by default; ISO-8601 or epoch millis) | Timestamp |
| `wait` | Pauses for N seconds | - |
| `vibrate` | Vibrates for N seconds | Start timestamp |
| `loop` | A **block**: repeats nested steps N times and/or until a stop condition is true; loops nest | Number of iterations |
| `condition` | Evaluates an expression (casts, arithmetic, comparisons) | `true` / `false` |
| `match` | A **block**: runs the first `case` whose test matches a subject, else the default | The branch's output |
| `case` | A branch of a `match` | The branch's output |
| `set` | Defines or overwrites a global variable from an expression | The value |
| `retry` | A **block**: runs nested steps again when they fail | The last attempt's output |
| `exception` | A **block**: catches a failure and runs a recovery branch | The recovery's output |
| `bi` | Saves chosen variables of the current run to local SQLite | Run key |
| `dashboard` | Evaluates a dashboard and summarises it in text | Summary text |

The full, always-current catalogue - parameters, types, defaults, slots, permissions - is generated from the services themselves: [`doc/skills/next-activity-steps/`](doc/skills/next-activity-steps/).

---

## Getting Started

### 1. Install the app

| Platform | Channel | Get it |
|---|---|---|
| **Android** | Release (recommended) | 📦 [**Latest release**](https://github.com/LugolBis/Next/releases/latest) → `Next-<version>.apk` from *Assets* |
| **Android** | Bleeding edge | 🛠️ [**Latest build**](https://github.com/LugolBis/Next/actions/workflows/build.yml?query=branch%3Amain) → newest green run → *Artifacts* → `next-android` |
| **iOS** | Release | 📦 Same release page → `Next-<version>-unsigned.ipa`, which you sign yourself when installing it (below) |

> **Replace the placeholders once.** The links in this README point to `LugolBis/Next`. After forking or cloning, run
> `sed -i 's#LugolBis/Next#your-user/your-repo#g' README.md`.

**Sideload it on Android**

1. Download the `.apk` on your phone (or copy it over).
2. Allow *Install unknown apps* for your browser / file manager when Android asks.
3. Open the APK and tap **Install** - or, from a computer: `adb install -r Next-<version>.apk`.
4. On first run, allow the **microphone** and **notifications** (Android 13+).
5. Open the Listener step in the editor and accept the offer to download your language pack (once, ~50 MB).

**Install it on iOS**

iOS only runs signed applications, and signing for *other people's* devices needs a paid Apple Developer account. Next publishes an **unsigned** `.ipa` instead: you sign it for **your own** devices, for free, with any Apple ID.

1. Install [Sideloadly](https://sideloadly.io) (Windows / macOS) or [AltStore](https://altstore.io), or use Xcode on a Mac. From Linux, [AltServer-Linux](https://github.com/NyaMisty/AltServer-Linux) or [Sideloader](https://github.com/Dadoum/Sideloader) do the same job.
2. Plug the iPhone in, drop `Next-<version>-unsigned.ipa` on the tool, sign in with your Apple ID.
3. On the phone: *Settings → General → VPN & Device Management* → trust your developer certificate.
4. Allow the **microphone** on first run, then download your language pack from the editor.

What a free Apple ID costs you, in practice:

- **The app stops opening after 7 days.** Re-install it the same way to get another week; re-signing with the **same Apple ID** updates it in place and keeps your data. Switching to a different Apple ID means deleting the app first, which deletes its data - export a backup before you do that.
- **Three sideloaded apps per device**, and only devices you control.
- **You cannot give the signed app to anyone else** - they repeat these steps with their own Apple ID.

A paid account ($99/year) stretches the expiry to a year and lets you distribute to other people; the pipeline already knows how to use one if you ever add it ([CI/CD and fork notes](#cicd-and-fork-notes)). Nothing else here needs it.

**Signing is not the only difference.** Several things behave differently, or not at all, on iOS: read [iOS: what works and what does not](#ios-what-works-and-what-does-not) before you rely on the app there.

> **No app store is involved, on either platform.** Next is not on Google Play or the App Store, and nothing here requires an account with either.

*Requirements: Android 8.0+ (API 26) or iOS 15+. A real device is strongly recommended - the microphone and the voice are the point.*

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
cargo test --workspace                     # the whole engine, services and storage, off-device
```

To see the interface on your computer, with the device services stubbed out:

```bash
cargo install dioxus-cli --locked          # once
dx serve --package next-app --features desktop
```

To build for a phone you need the platform toolchain - the Android SDK with NDK 27 and JDK 17, or Xcode 15+ - plus `libvosk` for the ABI you are building:

```bash
dx serve  --package next-app --platform android --features mobile,device   # on a connected device
dx bundle --package next-app --platform android --features mobile,device --release --package-types apk
dx bundle --package next-app --platform ios     --features mobile,device --release
```

*(No `device` feature? The app builds and runs, with the microphone, the voice and the downloads replaced by stubs that report "indisponible". It is how the UI is worked on from a laptop.)*

### 4. Add your own service

A service is a Rust type that implements one trait. Next discovers it, lists it in the editor, generates its parameter form, validates its inputs, handles permissions and errors, runs it in sequence, and documents it. All you write is the *what*.

#### The service contract

```rust
#[async_trait]
pub trait NextService: Send + Sync {
    fn id(&self) -> &'static str;               // "vibrate" - what a step stores
    fn display_name(&self) -> &'static str;     // what the editor shows
    fn description(&self) -> &'static str;      // one French sentence, shown to the user

    fn parameters(&self) -> Vec<ParamSpec> { Vec::new() }        // the form, the types, the defaults
    fn required_permissions(&self) -> Vec<&'static str> { vec![] } // asked for before the run
    fn requires_foreground(&self) -> bool { false }              // keeps running with the screen off
    fn slots(&self) -> Vec<SlotSpec> { Vec::new() }              // a "block" service, like `loop`
    fn has_output(&self) -> bool { false }                       // offers the output-variable field

    async fn execute(&self, context: &ExecutionContext<'_>, params: &ServiceParams)
        -> NextResult<ServiceOutput>;
}
```

Everything else has a default: static checks (`validate`), variable scoping (`scoped_variables`, `defined_variables`), optional downloads (`optional_downloads`), cleanup (`release`).

#### Step 1 - Write the service

`crates/next-services/src/flash.rs`:

```rust
/// Service `flash`: turns the torch on for the chosen number of seconds.
pub struct FlashService {
    torch: Arc<dyn Torch>,
}

#[async_trait]
impl NextService for FlashService {
    fn id(&self) -> &'static str { "flash" }
    fn display_name(&self) -> &'static str { "Flash" }
    fn description(&self) -> &'static str { "Allume la lampe pendant le nombre de secondes choisi." }

    fn parameters(&self) -> Vec<ParamSpec> {
        vec![ParamSpec::new("seconds", "Durée en secondes.")
            .of_type(ParamType::Decimal)
            .defaulting("1")]
    }

    // The constants live in `next_platform::permissions::permission`; add the one you need there.
    fn required_permissions(&self) -> Vec<&'static str> { vec!["android.permission.CAMERA"] }

    async fn execute(&self, _context: &ExecutionContext<'_>, params: &ServiceParams)
        -> NextResult<ServiceOutput>
    {
        let seconds = params.double("seconds")?;
        if seconds <= 0.0 {
            return Err(NextError::invalid_parameter("seconds", "doit être strictement positif"));
        }
        self.torch.on()?;
        tokio::time::sleep(Duration::from_secs_f64(seconds)).await;
        self.torch.off()?;
        Ok(ServiceOutput::empty())
    }
}
```

The user-facing strings are French; the code and its comments are English.

#### Step 2 - Register it

One line in `crates/next-services/src/lib.rs`:

```rust
pub fn all_services(deps: &ServiceDeps) -> Vec<Arc<dyn NextService>> {
    vec![
        // …
        Arc::new(FlashService::new(Arc::clone(&deps.torch))),
    ]
}
```

That is the whole wiring. The editor, the engine, the validator and the generated documentation pick it up from there.

#### Step 3 - Declare permissions or background needs (only if applicable)

- A runtime permission: return it from `required_permissions()` **and** add it to [`mobile/android/AndroidManifest.xml`](mobile/android/AndroidManifest.xml) / [`mobile/ios/Info.plist`](mobile/ios/Info.plist).
- Running with the screen off: `requires_foreground() == true`. On Android that means the foreground service type must cover what you do (`microphone` today); on iOS, the matching `UIBackgroundModes` entry.

#### Step 4 - Test it

Tests live next to the crate they exercise and need no device:

```bash
cargo test -p next-services --test flash
```

`next-core`'s `test-util` feature gives you a scripted service, step builders and an in-memory BI repository, so a test is usually ten lines.

#### Step 5 - Use it

Rebuild, open the editor, add a **Flash** step. Its form, its validation and its reference page exist already.

### 5. Forking and shipping your own build?

Read **[CI/CD and fork notes ↓](#cicd-and-fork-notes)** first - it covers signing, data safety across updates, secrets, and the guard rails you'll want to keep.

---

## Your data

Everything Next records is yours and stays on the phone: `activities.json`, `dashboards.json` and `databases/next.db`, in one directory.

| Where | Android | iOS |
|---|---|---|
| Data directory | `Android/data/com.next.app/files` (app-specific external storage), or the internal one when external storage is not mounted | `Library/Application Support/Next`, inside the app container |
| Reachable from a computer | Yes, over USB/MTP or `adb pull` | No (it is not in *Documents*, on purpose) |
| Included in the system backup | Yes, Android Auto Backup | Yes, iCloud backup |

**Installing an update keeps all of it.** The directory belongs to the application, not to the APK or the IPA, and both systems keep an application's own directory across an in-place update. Three things have to stay the same for the system to see a *new version of the same app* rather than a different one:

| Must not change | Android | iOS |
|---|---|---|
| The identifier | `com.next.app` (`[bundle] identifier` in `Dioxus.toml`) | the same bundle identifier |
| The signature | the same signing key for every build you distribute | the same signing team - the same Apple ID for a sideloaded build, the same certificate for a distributed one |
| The direction of the version | `versionCode` only ever increases | `CFBundleVersion` only ever increases |

The pipeline enforces all three and prints the certificate fingerprint in the run summary, so you can check that a release is signed with the key the previous one used.

**What does lose data:** uninstalling, *Clear data* in the Android settings, or installing a build signed with a different key (Android refuses it over the existing app, and the only way through is an uninstall). The safety net is in the app: **menu ⋮ → Export backup**, and *Import* to restore it. Do that before switching channels.

**Coming from the Kotlin version?** The Rust app uses the same identifier and the same directory, so it is an ordinary update. If your data had stayed in the internal directory, it is taken over once, on first launch, and the old files are kept as `*.migrated`.

**Formats.** The JSON files carry a version number: a file written by a newer version of Next is never silently reinterpreted, and a file that cannot be read is set aside as `*.json.corrupt` instead of being overwritten. The SQLite database has numbered, additive migrations (`crates/next-storage/src/database.rs`); dropping or recreating a table is forbidden, a test fails if a version has no migration, and the CI fails if one tries.

---

## iOS: what works and what does not

Next was written for Android and ported to iOS, and the port is **unfinished in ways you should know about before you depend on it**. Nothing here has been checked on an iPhone: no device and no Mac were used while writing it, so the CI compiling the app is all the assurance there is. Everything in this section is read off the code, not off a phone.

### Distribution

| | Android | iOS |
|---|---|---|
| Install from | an `.apk`, directly, no account | an `.ipa` you re-sign yourself, with an Apple ID |
| Who can install your build | anyone you give the file to | only the devices of whoever signs it |
| App expires | never | **after 7 days** with a free Apple ID (a year with a paid one) |
| Apps per device | unlimited | three sideloaded apps with a free Apple ID |
| Cost | nothing | nothing, or $99/year to lift the two lines above |

This is Apple's rule for every application distributed outside the App Store, not a shortcoming of Next. See [Install the app](#1-install-the-app) for the steps.

### Running with the screen off

This is the biggest gap, and the one that matters most for a listener.

- **Android** declares a foreground service of type `microphone`, with a notification and a wake lock. `AndroidBackgroundSession` starts it when a step needs it, updates its notification with the run's progress, and stops it at the end.
- **iOS** has no such thing. The app declares `UIBackgroundModes: audio`, which keeps an application alive *only while it is actually capturing audio*. `AppleBackgroundSession` is therefore a set of no-ops, and `is_running()` always answers `false` - which is also why the run controller never pushes a progress update to the system, the thing that keeps Android's notification current.

What follows from that, on iOS:

- **Nothing in the code configures `AVAudioSession`.** The background-audio mode is only granted to an app whose audio session is in a recording category; the port assumes `cpal` sets that up, and that assumption has not been verified. If it turns out to be wrong, capture stops when the screen locks, and setting the category is the fix.
- **A run without a listening step has nothing holding the app awake.** An activity made of `wait`, `speaker` and `clock` is suspended when you lock the screen or switch apps, and continues when you come back - so its timings are wrong. On Android such a run usually keeps going: a backgrounded process is not frozen the moment the screen locks, though the system may still kill it. Keep screen-off activities built around `listener`.
- **An interruption can end the capture.** A phone call, Siri, or another app taking the microphone deactivates the audio session; nothing in the port re-activates it afterwards.
- **Low Power Mode curtails background work** and an application cannot opt out. Android's equivalent - the *"Désactiver l'optimisation de batterie"* shortcut - has no counterpart on iOS, and iOS kills background apps sooner under memory pressure.

### Services that behave differently

| Service | On Android | On iOS |
|---|---|---|
| `vibrate` | vibrates for exactly the number of seconds asked, and **Stop** cuts it short | iOS exposes no arbitrary-duration vibration: `AudioServicesPlaySystemSound` plays one fixed tap, so the duration becomes a **count of ~400 ms taps** (`seconds = 1` → 2 taps). The taps cannot be cancelled, and the step still waits the whole duration. |
| `listener` | Vosk, from the AAR the pipeline fetches | Vosk only when the repository variable `VOSK_IOS_URL` points at an iOS build of the library. Without it the app still has its microphone, its voice and its downloads, but **no recognition engine**: every `listener` step fails with *"indisponible"*, which makes most activities useless. The run summary of each iOS build says which of the two you got. |
| `speaker` | Android text-to-speech | `AVSpeechSynthesizer`, through the `tts` crate. Which voices exist, and in which languages, is up to the device. |

### Permissions

`ApplePermissions::is_granted` answers `true` for everything, because Apple raises the microphone prompt from `AVAudioSession` when capture starts rather than from an API the engine can ask ahead of time. Two consequences:

- The engine's pre-run permission check does nothing on iOS. A refused microphone surfaces **during** the run, as a service error, instead of as a permission screen before it.
- The *"Ouvrir les paramètres de l'application"* button does nothing on iOS: `open_app_settings` needs `UIApplication`, which nothing wires yet. Send people to *Settings → Next* by hand.

### Your data on iOS

The container is sealed on purpose (`UIFileSharingEnabled` is `false`): the activities, the dashboards and the SQLite database cannot be pulled over a cable the way `Android/data/com.next.app/files` can. The in-app **Export backup** is the only way out, and iCloud is what backs it up. Re-signing with the *same* Apple ID keeps everything; a different Apple ID means deleting the app first, which deletes its data - see [Your data](#your-data).

### Reach

arm64 devices, iOS 15 and up. The published package carries no simulator slice, and Next is not on the App Store.

### If you want to close these gaps

In rough order of how much they matter: set the `AVAudioSession` category and reactivate it after an interruption; give `AppleBackgroundSession` something real to hold and to report; wire `open_app_settings` through `UIApplication`; pin an iOS build of `libvosk` in `VOSK_IOS_URL`; and then run the thing on an actual iPhone, which is the only way any of the above gets confirmed.

---

## Architecture

Next is service-oriented: the app knows **a contract**, not a list of features. Services plug into a registry; an engine runs them in order and threads variables between them; everything the UI shows comes from a small set of local stores.

```mermaid
flowchart TB
    subgraph UI["UI · Dioxus (next-app)"]
        ED["Activity editor"]
        RUN["Run screen"]
        DASH["Dashboards"]
    end

    subgraph RT["Runtime · next-runtime"]
        CTRL["Run controller<br/>+ background session"]
        ENG["Activity engine<br/>variables · permissions · errors"]
        REG["Service registry"]
    end

    subgraph SVC["Services · next-services"]
        L["Listener"]
        SP["Speaker"]
        CK["Clock"]
        BIS["BI"]
        DBS["DashBoard"]
        YOU["Your service"]
    end

    subgraph PLAT["Platform · next-platform / next-listener"]
        MIC["Microphone · voice · vibration"]
        VOSK["Offline recognition<br/>+ language packs"]
    end

    subgraph DATA["Local data · next-storage"]
        JSON[("JSON files<br/>activities · dashboards")]
        SQL[("SQLite<br/>runs")]
    end

    ED --> JSON
    DASH --> JSON
    RUN --> CTRL --> ENG --> REG --> SVC
    SVC --> PLAT
    L --> VOSK
    BIS -->|persists variables| SQL
    DASH -->|statistics via the BI API| BIS

    REG0(["all_services()<br/>1 type + 1 line"]) -.->|registers| REG
```

| Crate | What lives there |
|---|---|
| `next-core` | The contract, the engine, variables, the expression language, time, the BI model. No I/O, no platform. |
| `next-platform` | Microphone, voice, vibration, permissions, background session, downloads - each behind a trait, with an Android (JNI) and an iOS implementation. |
| `next-listener` | Keyword spotting: the recognizer trait, the Vosk engine and the language-pack store. |
| `next-services` | The fourteen services, and `all_services()`. |
| `next-storage` | The JSON stores, SQLite and the backup. |
| `next-runtime` | The run controller: start, pause, resume, cancel, and the state the UI watches. |
| `next-app` | The Dioxus interface, shared by both platforms. |
| `next-docs` | `next-catalog`, which dumps the service catalogue as JSON for the generated documentation. |

- **Contract + registry** - every service implements `NextService`; `all_services()` hands them to the registry, so adding one never touches the core.
- **A platform-free engine** - variable substitution, parameter validation, permission checks and error handling live in `next-core` and are tested on any machine.
- **A run controller that outlives the screen** - it owns the execution and opens a background session when a step needs one (the Listener), which is what lets an activity run with the screen locked: a foreground service of type `microphone` on Android, the `audio` background mode on iOS.
- **All numbers computed in one place** - the BI layer stores runs and produces every statistic; dashboards only render what it returns.
- **Cancellation is a dropped future** - stopping a run drops it, and each service's `release()` is the safety net.

How a run flows:

```mermaid
sequenceDiagram
    actor U as You
    participant UI as Run screen
    participant RC as Run controller
    participant BG as Background session
    participant EN as Engine
    participant SV as Services
    participant DB as SQLite · BI API

    U->>UI: Tap Start
    UI->>UI: Request microphone / notification permissions
    UI->>RC: start(activity)
    opt a step needs background execution (e.g. Listener)
        RC->>BG: open (foreground service / audio mode)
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
    RC->>BG: close
    U->>UI: Open a dashboard (Previous tab)
    UI->>DB: ask for statistics
    DB-->>UI: ready-to-render results
```

---

## CI/CD and fork notes

Everything lives in [`.github/workflows/build.yml`](.github/workflows/build.yml). Five jobs:

| Job | Runs on | What it does |
|---|---|---|
| **Vérifications** | every push and PR | `cargo fmt --check`, `cargo clippy -D warnings`, the whole test suite, and the persistence guard rails (no destructive migration, identifier unchanged, backup still declared) |
| **Documentation** | push to `main` | Regenerates the skill from `next-catalog` and commits it if it moved |
| **Android** | every push and PR | Fetches the NDK and `libvosk`, builds the APK with `dx`, signs it, then **verifies** the identifier, the `versionCode` and the certificate fingerprint |
| **iOS** | every push and PR | Builds the app with `dx` on macOS and packages an **unsigned** `.ipa`; with an Apple certificate in the secrets, signs it instead. It compiles the port - it does not prove it works, see [iOS limits](#ios-what-works-and-what-does-not) |
| **Release** | tag `vX.Y.Z` | Attaches every package to a GitHub Release |

`versionName` comes from the tag (`v1.2.0` → `1.2.0`), or from the workspace version plus `-dev.<run>`; `versionCode` is the workflow run number, so it only ever increases.

### Fork checklist

1. **Fork, then enable Actions.** GitHub disables workflows on forks until you click *Enable* in the **Actions** tab.
2. **Replace the placeholders** in this README (`sed` one-liner above).
3. **Allow the release step to write.** The workflow requests `contents: write`; if your organisation restricts workflow permissions, grant *Read and write* under *Settings → Actions → General*.
4. **Create your Android key, once, and keep it forever.** It is what lets your users update without losing anything:
   ```bash
   keytool -genkeypair -v -keystore next.keystore -alias next \
           -keyalg RSA -keysize 2048 -validity 10000
   base64 -w0 next.keystore        # macOS: base64 -i next.keystore
   ```
   Secrets (*Settings → Secrets and variables → Actions*): `ANDROID_KEYSTORE_BASE64` (the output above), `ANDROID_KEYSTORE_PASSWORD`, `ANDROID_KEY_ALIAS`, `ANDROID_KEY_PASSWORD`. **Back the keystore up somewhere safe.** Losing it means no one can ever update your app in place.
5. **iOS needs nothing.** The job builds and publishes an unsigned `.ipa` on every push, which anyone installs on their own device with a free Apple ID. If you later buy an Apple Developer account, add `IOS_CERTIFICATE_BASE64` (a `.p12` distribution certificate), `IOS_CERTIFICATE_PASSWORD` and `IOS_PROVISIONING_PROFILE_BASE64`; the job then signs the package itself and drops the `-unsigned` suffix.
6. **For offline recognition on iOS,** set the repository variable `VOSK_IOS_URL` to the Vosk iOS archive you want linked. Without it the iOS app is built without the `vosk` feature and says so in the run summary.
7. **Shipping under your own name?** Change `[bundle] identifier` in `Dioxus.toml` **and** the `APP_ID` of the workflow. Remember that a new identifier is a new application: it installs beside Next instead of updating it.
8. **Play Store?** Not needed, and not configured: the pipeline builds no `.aab`, since an App Bundle cannot be installed directly and only serves Google Play. Add `--package-types aab` to the Android job's `dx bundle` call if you ever publish there.
9. **Publish a version:** `git tag v1.0.0 && git push origin v1.0.0`.

### Subtleties worth knowing

- **Signing decides whether users keep their data.** One key, for ever, for everything you distribute. A build signed with a different key cannot be installed over the previous one, and the way out - uninstall, reinstall - erases the activities, the dashboards and the runs. The pipeline therefore refuses to publish an unsigned build, and prints the certificate fingerprint of every signed one so you can compare it with the last release.
- **Pull requests from forks can't read secrets.** They build and test, but never sign - by design.
- **Artifacts vs releases.** Actions artifacts need a GitHub login and expire after 30 days; Release assets are public and permanent.
- **Your services ride the existing pipeline.** Tests under `crates/*/tests` run on every push; no workflow change needed.
- **Database guard rails - keep them.** The build fails if `database.rs` grows a `DROP TABLE` or a `DELETE FROM`, and a test fails if the schema version moves without a migration. Both exist so that an update never starts from an empty database.
- **`libvosk` is fetched, not vendored.** Android takes it from the published AAR on Maven Central (`VOSK_ANDROID_VERSION`); iOS takes it from `VOSK_IOS_URL`. Recognition itself never leaves the phone - only the build downloads anything.
- **Foreground-service type.** A service of yours needing something other than `microphone` is a manifest change, not a CI one - but it is the first thing to check if a background run is refused on Android 14+.
- **The 7-day iOS expiry is Apple's, not a bug.** A free Apple ID signs a development build, which the system refuses to launch after a week. Re-installing it from the same Apple ID keeps the data; a different Apple ID is a different signing team, and the app has to be deleted first.
- **The iOS job needs a macOS runner,** which is the slowest and most expensive part of the pipeline. It still runs on every push: a mobile app that only compiles for one of its two platforms is how a port rots. Free for public repositories; on a private one it bills at ten times the Linux rate, so limit it to tags there.
- **A green iOS job is not a working iOS app.** It says the Rust compiles and the bundle is built, nothing more. The gaps the code itself shows are listed under [iOS: what works and what does not](#ios-what-works-and-what-does-not); the ones only a device can show are still unknown.
