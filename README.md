<p align="center">
  <img src="design/logo.svg" width="280" alt="Next" style="background-color: white; border-radius: 20px;">
</p>

<h3 align="center">Say it. Chain it. Measure it.</h3>

<p align="center">
  <a href="https://github.com/LugolBis/Next/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/LugolBis/Next"></a>
  <a href="https://github.com/LugolBis/Next/actions/workflows/build.yml"><img alt="Build" src="https://github.com/LugolBis/Next/actions/workflows/build.yml/badge.svg"></a>
  <img alt="Android 8.0+" src="https://img.shields.io/badge/Android-8.0%2B-3DDC84?logo=android&logoColor=white">
  <img alt="iPhone: web app" src="https://img.shields.io/badge/iPhone-web%20app-000000?logo=safari&logoColor=white">
  <img alt="Rust" src="https://img.shields.io/badge/Rust-Dioxus-DEA584?logo=rust&logoColor=white">
</p>

<p align="center">
  <a href="#getting-started">Getting Started</a> ·
  <a href="#your-data">Your data</a> ·
  <a href="#iphone-and-ipad-the-web-app">iPhone</a> ·
  <a href="#architecture">Architecture</a> ·
  <a href="#cicd-and-fork-notes">CI/CD &amp; fork notes</a>
</p>

---

**Next turns your phone into a programmable, voice-driven lab.** Snap small *services* together - listen for a word, speak, timestamp, record, visualise - into **activities**, then run them hands-free, even with the screen off.

How fast do you *really* react? Say "next" and Next tells you, to the millisecond, run after run, with charts to prove it.

## Why you'll like it

- 🧩 **Compose, don't code.** Build an activity by stacking services in a visual editor. Variables (`$T0`, `$WORD`) flow from one step to the next.
- 🎙️ **Always listening, offline on Android.** There, recognition runs on the phone through an open-source engine (Vosk), on a language pack you install once: no speech service, no network call while listening, and a foreground service of type `microphone` keeps it going with the screen locked. In the browser it is the browser's own recognizer, which is a different bargain - see [iPhone and iPad](#iphone-and-ipad-the-web-app).
- 📊 **Analytics built in.** Persist any variable of any run, then explore min / max / average / median, deltas between timestamps and run cadence on custom dashboards.
- 🔒 **Private by design.** Everything stays on your device - JSON and SQLite in the Android app, the browser's own storage in the web app. One tap exports a full backup, in the same format on both.
- 🔌 **Truly extensible.** A new service is **one Rust type and one line of wiring**. No core changes.
- 📱 **One codebase, every phone.** The same Rust builds the Android app and the web app that serves iPhones; only the thin layer that touches the device differs. Android is what this was written for and tested on; the browser build is [honest about what it cannot do](#iphone-and-ipad-the-web-app).
- 🚀 **CI included.** Every push builds, tests and compiles the whole workspace to WebAssembly; every push to `main` puts the web app online; every tag publishes a signed APK.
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
| **iPhone, iPad** | Always current | 🌐 [**Open the web app**](https://lugolbis.github.io/Next/) in Safari, then *Share → Add to Home Screen* |
| **Any browser** | Always current | 🌐 The same link, on a computer or an Android phone |

> **Replace the placeholders once.** The links in this README point to `LugolBis/Next`. After forking or cloning, run
> `sed -i 's#LugolBis/Next#your-user/your-repo#g' README.md`.

**Sideload it on Android**

The APK is built for **arm64 (`arm64-v8a`)**, which is every Android phone sold for years now. A 32-bit
device will refuse to install it; building for `armeabi-v7a` as well is a second line in the workflow
and a second Rust compilation, so it is not done until someone needs it.

1. Download the `.apk` on your phone (or copy it over).
2. Allow *Install unknown apps* for your browser / file manager when Android asks.
3. Open the APK and tap **Install** - or, from a computer: `adb install -r Next-<version>.apk`.
4. On first run, allow the **microphone** and **notifications** (Android 13+).
5. Open the Listener step in the editor and accept the offer to download your language pack (once, ~50 MB).

**Use it on an iPhone or an iPad**

There is no App Store listing and no file to sideload: Next runs **in the browser**, and a browser is something every iPhone already has.

1. Open <https://lugolbis.github.io/Next/> in **Safari**.
2. Tap **Share** (the square with the arrow), then **Add to Home Screen**.
3. Open it from the home screen. It gets its own icon, fills the screen, has no address bar, and opens without a connection - the same interface as the Android app.
4. The first time a run listens, Safari asks for the **microphone**: allow it. There is no language pack to download.

Why a web app and not a native one: Apple runs only signed applications, handing a signed build to anyone else needs a paid developer account ($99/year), and a free Apple ID gives an app that stops opening after seven days. A page costs nothing, updates itself, and installs in two taps. What that bargain costs you is set out in [iPhone and iPad: the web app](#iphone-and-ipad-the-web-app) - read it before relying on Next there, because for the microphone it really matters.

> **No app store is involved, anywhere.** Next is not on Google Play or the App Store, and nothing here requires an account with either - not even an Apple ID.

*Requirements: Android 8.0+ (API 26), or a browser from the last few years: Safari 16.4+, Chrome, Firefox, Edge. A real device is strongly recommended: the microphone and the voice are the point.*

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

To build the Android app you need its toolchain - the Android SDK with NDK 27 and JDK 17 - plus `libvosk` for the ABI you are building:

```bash
dx serve  --package next-app --platform android --features mobile,device   # on a connected device
dx bundle --package next-app --platform android --features mobile,device --release --package-types apk
```

The web app - the one that serves iPhones - needs nothing but the WebAssembly target:

```bash
rustup target add wasm32-unknown-unknown
dx serve  --package next-app --platform web --features web        # http://localhost:8080
dx bundle --package next-app --platform web --features web --release
python3 web/patch-index.py <the built index.html>                 # manifest, icons, service worker
```

A browser needs a secure origin for the microphone: `localhost` counts, any other machine needs HTTPS.

*(No `device` feature? The Android app builds and runs, with the microphone, the voice and the downloads replaced by stubs that report "indisponible". It is how the UI is worked on from a laptop. The web build never uses that feature: what it needs comes from the browser.)*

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

- A runtime permission: return it from `required_permissions()` **and** add it to [`mobile/android/AndroidManifest.xml`](mobile/android/AndroidManifest.xml). In the browser there is nothing to declare: it asks the user itself, when the capability is first used.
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

Everything Next records is yours and stays on your device: the activities, the dashboards and every run.

| Where | Android app | Web app |
|---|---|---|
| It lives in | `Android/data/com.next.app/files` - `activities.json`, `dashboards.json`, `databases/next.db` | the browser's storage for this site, the same JSON plus the runs as one document |
| Reachable from a computer | Yes, over USB/MTP or `adb pull` | No - the export is the way out |
| Kept by the system backup | Yes, Android Auto Backup | Yes, as part of the browser's data (iCloud on an iPhone) |
| Lost when | you uninstall, or *Clear data* | you clear the website data, or the browser evicts a site you have not opened in a long time |

**Installing an update keeps all of it.** The data belongs to the application, not to the file you installed. Three things have to stay the same for Android to see a *new version of the same app* rather than a different one, and the pipeline enforces all three, printing the certificate fingerprint in the run summary:

| Must not change | Why |
|---|---|
| The identifier, `com.next.app` | `[bundle] identifier` in `Dioxus.toml`. A different one is a different app, installed beside the old one. |
| The signing key | Android refuses to install a build signed with another key over an existing one; the only way through is an uninstall, which erases the data. |
| The `versionCode` | `dx` writes `1` into the Gradle file it generates and offers no setting for it, so every build carries the same number. An update still installs - Android refuses a *lower* code, not an equal one - but it will not stop you from installing an older APK over a newer one. The file name is what tells them apart. |

The web app has one equivalent rule, and it is the address: **the data belongs to the site**. Served from another domain, or another path, the browser sees a different site with empty storage. Export a backup before moving the page.

**The safety net is the same everywhere:** **menu ⋮ → Export backup**, and *Import* to restore it. On Android both open the system's file browser, so the backup goes to any folder you pick - a USB key or a cloud drive included - and comes back from anywhere, with no storage permission to grant. The format is identical on Android and in the browser, so a backup moves between them - from the phone to the browser you will have to pass the file yourself, since the web import only offers the copies the browser kept.

**Coming from the Kotlin version?** The Rust app uses the same identifier and the same directory, so it is an ordinary update. If your data had stayed in the internal directory, it is taken over once, on first launch, and the old files are kept as `*.migrated`.

The same directory means the same database file, and the Kotlin app kept its runs there through Room - another schema, under a version number Room set itself. The app used to refuse such a file and stop at *Next n'a pas pu démarrer*, which on a phone that had ever run the Kotlin release meant it never opened at all. It now tells a foreign database from one of its own: a file whose tables are not Next's is moved beside itself as `next.db.legacy` (the write-ahead log travels with it) and a fresh one is created, so nothing is deleted and the app starts. A database that really is Next's, written by a **newer** build, is still refused - there, refusing is what protects the runs.

**If the app closes on its own.** A phone shows "Next s'est fermée" and keeps the reason to itself; reading it normally takes `adb`, a cable and a computer set up for it. So the app writes it down instead, into

```
Download/Next/next-journal.txt
```

Not the app's own directory: since Android 11, `Android/data` is hidden from MTP and from every file manager, so a phone plugged into a computer shows nothing there at all. `Download` is written through `MediaStore`, needs no permission from Android 10 onwards, and does show over a cable. (A copy is still kept in the app's directory, which is what older Androids expose.)

Every start of the app is written there, and so are an uncaught Java exception and a Rust panic. Each entry carries the date, the build, the Android release, the exact model and the ABIs, then the stack trace. Nothing about how the app dies changes: the handler that was already in place still runs.

**A file that stops at `Démarrage` means a native crash: open the app once more, then read it again.** When the native library calls `abort()`, no code of ours gets to run, so nothing can be written at that moment. Android keeps its own record of it, and the next start copies that into the journal under `Fermeture précédente`: the reason from Android 11 onwards, and from Android 12 the signal, the stack and the last lines of the system log as well.

**Formats.** The JSON files carry a version number: a file written by a newer version of Next is never silently reinterpreted, and a file that cannot be read is set aside as `*.json.corrupt` instead of being overwritten. The SQLite database has numbered, additive migrations (`crates/next-storage/src/database.rs`); dropping or recreating a table is forbidden, a test fails if a version has no migration, and the CI fails if one tries.

---

## iPhone and iPad: the web app

On Android, Next is an application. On an iPhone it is a **page you add to the home screen**, and that is a deliberate trade: no App Store, no Apple ID, no certificate to renew, no seven-day expiry - in exchange for what a browser is not allowed to do. The same Rust builds both; only the layer that touches the device differs ([`crates/next-web`](crates/next-web)).

Everything below is read off the code rather than off an iPhone: **nothing here has been tried on a real device**, because none was available while it was written. The build is checked by the pipeline, which compiles the whole workspace to WebAssembly on every push; that proves it builds, not that Safari behaves.

### What you get

| | Android app | Web app on iOS |
|---|---|---|
| Install | an `.apk`, directly | Safari → *Share* → *Add to Home Screen* |
| Cost, account | none | none |
| Expires | never | never |
| Updates | you install the new APK | the page updates itself on the next visit |
| Works offline | yes | yes, once it has been opened once (a service worker keeps the app) |
| Your data | files in the app's directory | the browser's own storage, for this site |

The fourteen services, the editor, the dashboards and the charts are the same code and behave the same way. What follows is the list of what is not the same.

### Running with the screen off - the real limitation

This is the one that decides whether Next is useful to you on an iPhone.

- **Android** declares a foreground service of type `microphone`, with a notification and a wake lock. A run carries on with the screen locked and the phone in a pocket.
- **A browser cannot do that.** No web page gets a background service. Next asks instead for a **screen wake lock** (Safari 16.4 and up), which keeps the screen from turning off *while the page is in front*. Lock the phone or switch apps and iOS freezes the page: the run stops where it stood and picks up when you come back - with the timings wrong, because the clock did not stop.

So on an iPhone, **leave Next on screen for the length of a run**. An activity meant to listen in the background through the night is an Android activity.

### Hearing the keyword

The `listener` service works, with one difference that matters if you chose Next for its privacy:

- On Android recognition is **Vosk, offline, on the device** - a language pack you install once, no network, nothing leaving the phone.
- In a browser there is no engine Next can ship, so it uses the browser's own recognizer. **Safari sends the audio to Apple's servers**, Chrome to Google's. It needs a connection, and your voice leaves the device.

The rest follows from that: no language pack to download (every language the browser accepts reads as ready), a tag the browser does not know fails during the run rather than before it, and a run with no connection fails at the first `listener` step. The browser also ends a recognition session at every pause; Next restarts it, so a long wait for the keyword still works.

### The other services

| Service | Android app | Web app on iOS |
|---|---|---|
| `speaker` | the system's text-to-speech | the browser's voices, which are the system's. Safari will not speak until the page has been touched once - the tap on **Démarrer** counts. |
| `vibrate` | vibrates for exactly the time asked | **nothing at all**: no browser on iOS can vibrate the phone. The step reports itself unavailable rather than pretending. On Android's Chrome it works. |
| `clock`, `wait`, `set`, `match`, `case`, `condition`, `loop`, `retry`, `exception` | — | identical: they are plain Rust, and the same code runs in both. |
| `bi`, `dashboard` | runs in SQLite | runs as JSON in the browser's storage, same statistics, same charts. |

### Your data in a browser

It lives in the browser's storage, under the address of the site, and it survives closing the tab, restarting the phone and updating the app.

What it does **not** survive, and this is the part worth knowing:

- **Clearing the website data**, in Safari's settings, deletes it - as uninstalling the Android app would.
- **Safari evicts storage for sites you have not opened in a while** (its rule is seven days of no use, though a site added to the home screen is treated as in use). Open Next now and then, or keep an export.
- **Private browsing** keeps nothing.
- **The address is part of the identity**: the same app served from another domain, or another path, is another site to the browser, with empty storage.
- **Space is limited** - a few megabytes for everything. Thousands of runs will eventually fill it; the app says so when a write fails, and the way out is to export and delete.

**Export a backup** from the home screen: it downloads a `.json` file (on iOS, into the Files app) *and* keeps a copy inside the browser that the import list offers you. A backup exported on Android imports here, and the other way round - it is the same format.

One gap: the import can only offer the copies the browser kept. A `.json` file sitting in your Files app cannot be picked yet - that needs a file picker the web build does not have.

### Permissions

The browser asks, not the app: Safari raises the microphone prompt the first time a run listens, and the answer is remembered per site. There is nothing for Next to check beforehand, so a refused microphone shows up as a failed `listener` step. To change your mind: *Settings → Safari → Microphone*, or the **aA** menu in the address bar for the site's own setting.

### Browsers other than Safari

On an iPhone, Chrome, Firefox and Edge all use Apple's web engine, so they behave like Safari - with one exception: **only Safari can add a page to the home screen**. Install from Safari; use whichever browser you like afterwards.

On a computer or an Android phone the same page works in Chrome, Firefox, Edge and Safari; there, Chrome and Firefox also vibrate and install as an app.

### If you want the native iPhone app anyway

Nothing in the codebase stands in the way: the device layer is a handful of traits ([`crates/next-platform`](crates/next-platform)), and an iOS implementation of them next to the Android one is all it would take - plus the CI job, a macOS runner, and an Apple account to sign with. It was removed because the result was an app that stopped opening after a week unless its owner re-signed it, which is not an application anyone can hand to someone else.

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

    subgraph PLAT["Platform · one trait per capability"]
        MIC["Android: microphone · voice<br/>vibration · foreground service"]
        VOSK["Offline recognition<br/>+ language packs"]
        WEBP["Browser: voices · wake lock<br/>recognizer · storage"]
    end

    subgraph DATA["Local data · next-storage"]
        JSON[("JSON<br/>activities · dashboards")]
        SQL[("SQLite · runs<br/>(browser: JSON)")]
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
| `next-platform` | Microphone, voice, vibration, permissions, background session, downloads - each behind a trait, with a portable implementation, an Android one (JNI) and a no-op one. |
| `next-listener` | Keyword spotting: the recognizer trait, the Vosk engine and the language-pack store. |
| `next-services` | The fourteen services, and `all_services()`. |
| `next-storage` | The JSON stores, SQLite and the backup. |
| `next-runtime` | The run controller: start, pause, resume, cancel, and the state the UI watches. |
| `next-web` | The same traits implemented against the browser: storage, voices, wake lock, recognizer, downloads. Compiled only for WebAssembly. |
| `next-app` | The Dioxus interface, shared by every build. |
| `next-docs` | `next-catalog`, which dumps the service catalogue as JSON for the generated documentation. |

- **Contract + registry** - every service implements `NextService`; `all_services()` hands them to the registry, so adding one never touches the core.
- **A platform-free engine** - variable substitution, parameter validation, permission checks and error handling live in `next-core` and are tested on any machine.
- **A run controller that outlives the screen** - it owns the execution and opens a background session when a step needs one (the Listener). On Android that is a foreground service of type `microphone`, which is what lets an activity run with the screen locked; in a browser it is the screen wake lock, which is all a page is given.
- **Nothing in the engine knows where it runs** - waiting and starting a task go through `next_core::time` and `next_core::task`, Tokio on a device and the page's own queue in a browser, which is what lets the same engine compile to WebAssembly.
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

Everything lives in [`.github/workflows/build.yml`](.github/workflows/build.yml). Six jobs, and no macOS runner anywhere:

| Job | Runs on | What it does |
|---|---|---|
| **Vérifications** | every push and PR | `cargo fmt --check`, `cargo clippy -D warnings`, the whole test suite, and the persistence guard rails (no destructive migration, identifier unchanged, backup still declared) |
| **Documentation** | push to `main` | Regenerates the skill from `next-catalog` and commits it if it moved |
| **Android** | every push and PR | Fetches the NDK and `libvosk`, builds the APK with `dx`, signs it, then **verifies** the identifier, the version, the minimum Android release and the certificate fingerprint |
| **Web** | every push and PR | Lints the whole workspace for `wasm32`, builds the page with `dx` (in release on `main` and on a tag), folds in the manifest, the icons and the service worker, then **verifies** that the page carries them |
| **Mise en ligne** | push to `main` | Publishes that page to GitHub Pages - which is the iPhone "install" |
| **Release** | tag `vX.Y.Z` | Attaches the signed APK, and the page as a zip for self-hosting, to a GitHub Release |

The version the package carries is the workspace version in `Cargo.toml`, since that is what `dx` writes
into the Gradle file; a tag that disagrees with it stops the build rather than ship an APK announcing
something else. The file name carries more: `Next-1.2.0.apk` for a tag, `Next-1.2.0-dev.<run>.apk`
otherwise, which is how two builds of the same version are told apart. `versionCode` stays at `1` - see
the table above.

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
5. **Turn on Pages,** under *Settings → Pages → Build and deployment → Source: **GitHub Actions***. Without it the web job still builds and checks the page, but nothing is published and the iPhone link goes nowhere.
6. **Set the base path to your repository's name.** `[web.app] base_path` in `Dioxus.toml` has to match, because GitHub serves a project site at `/<repository>/`; on a custom domain or a user site, remove the line. A mismatch gives a blank page, and the web job prints a warning when it spots one.
7. **Apple needs nothing from you.** No account, no certificate, no profile, no Mac: that is the whole point of serving iOS as a page.
8. **Shipping under your own name?** Change `[bundle] identifier` in `Dioxus.toml` **and** the `APP_ID` of the workflow. Remember that a new identifier is a new application: it installs beside Next instead of updating it. The same caution applies to the web address - a new one is a new site, with empty storage.
9. **Play Store?** Not needed, and not configured: the pipeline builds no `.aab`, since an App Bundle cannot be installed directly and only serves Google Play. Add `--package-types aab` to the Android job's `dx bundle` call if you ever publish there.
10. **Publish a version:** `git tag v1.0.0 && git push origin v1.0.0`.

There is a step-by-step version of all this, with the exact values to paste, in `SETUP.md` - which is deliberately **not** committed, since it is about your repository and not about the code.

### Subtleties worth knowing

- **Signing decides whether users keep their data.** One key, for ever, for everything you distribute. A build signed with a different key cannot be installed over the previous one, and the way out - uninstall, reinstall - erases the activities, the dashboards and the runs. The pipeline therefore refuses to publish an unsigned build, and prints the certificate fingerprint of every signed one so you can compare it with the last release.
- **Pull requests from forks can't read secrets.** They build and test, but never sign - by design.
- **Artifacts vs releases.** Actions artifacts need a GitHub login and expire after 30 days; Release assets are public and permanent.
- **Your services ride the existing pipeline.** Tests under `crates/*/tests` run on every push; no workflow change needed.
- **Keyed lists are a crash, not a glitch.** Dioxus panics - and the whole app dies - when two sibling elements carry the same `key`. The run screen keyed each block's slot on the slot's *name*, and `body` belongs to Loop, to Case and to Retry alike, so any activity with two blocks killed the app on *Démarrer*: both demos shipped that way. Slots are now keyed on their owning block, as the editor always did. Lists keyed on text a user controls - a validation message, a metric label - are keyed on their position instead, because the same message can legitimately appear twice (name three variables the same and the editor used to take the app down with it). `crates/next-runtime/tests/run_rows.rs` checks every demo for repeated keys.
- **Database guard rails - keep them.** The build fails if `database.rs` grows a `DROP TABLE` or a `DELETE FROM`, and a test fails if the schema version moves without a migration. Both exist so that an update never starts from an empty database.
- **Native libraries must be aligned on 16 KB.** Since Android 15 a device may run with 16 KB memory pages instead of 4 KB, and its dynamic linker then refuses any library whose `LOAD` segments are aligned more finely. One is enough to sink the app: `libmain.so` declares `libvosk.so` as `NEEDED`, so a rejected libvosk takes libmain with it and the app closes at launch having drawn nothing - no Rust of yours ever runs, and the log is the only place it says why. The libvosk of vosk-android 0.3.47 was aligned on 4 KB; 0.3.75 is aligned on 16 KB for arm64 and exposes the same 36 symbols plus five. The workflow checks the AAR on arrival **and** every `.so` inside the finished APK, so no library can slip in misaligned whatever it came from.
- **`libvosk` is fetched, not vendored.** The Android job takes it from the published AAR on Maven Central (`VOSK_ANDROID_VERSION`). Recognition itself never leaves the phone - only the build downloads anything. The web app links no such library: there, the browser recognizes.
- **The APK is checked for what it contains, not only for what it says.** `libmain.so` is linked against libvosk (`readelf -d` shows `NEEDED libvosk.so`), so the package has to carry that library or the app dies before its first screen. `dx` copies into `jniLibs` every link argument that ends in `.so` - which is how it already ships `libc++_shared` - so the workflow hands it the file itself, `-C link-arg=…/libvosk.so`, and not just the `-L` directory. A step then looks inside the finished APK and refuses one missing either library, or carrying the wrong ABI. The first APK this pipeline ever signed had neither: x86_64 only, no libvosk. Green from end to end, and unable to install or to start.
- **No library may bring a `JNI_OnLoad` of its own.** Android runs that function while it loads `libmain.so`, before any code of ours. The `tts` crate has one, which looks up a Java class, `rs.tts.Bridge`, and panics when the package does not contain it - and `dx` has no way to package it. Every APK up to 1.0.0-dev.66 therefore died on opening, whatever else was fixed, leaving a journal that stopped at `Démarrage`. On Android the voice now goes through `TextToSpeech` from the app's own Kotlin, and the workflow refuses an APK whose `libmain.so` exports `JNI_OnLoad`.
- **Calling the app's Kotlin from Rust needs the app's class loader.** On a thread Rust created, JNI's `FindClass` only sees Android's own classes, so naming one of ours in `call_static_method` fails - quietly, here. Go through `call_shim` in `crates/next-platform/src/android.rs`.
- **Gradle assembles the debug variant.** `dx` only reaches `assembleRelease` when the signing keys sit in `Dioxus.toml`, which would mean committing them; the workflow signs the package itself afterwards instead, with the key held in the repository secrets. The Rust is still compiled in release mode for a tag - but the package is marked debuggable, so anyone with `adb` on the phone can read inside the app. For a personal sideloaded build that is the same exposure as `allowBackup`; it is worth knowing before handing the APK to someone else.
- **The launcher icon comes from `mobile/android/res/`.** `dx` writes a stock icon and offers no setting for another, so `crates/next-app/build.rs` copies that directory into the project it generates, and the manifest points at `next_launcher` instead of `ic_launcher`. Keep the names there distinct from the ones `dx` writes. The drawing is `design/logo.svg`, scaled to stay inside the circle every launcher shows.
- **The back button is answered in Rust.** `MainActivity` hands each press to `Nav::back` (`crates/next-app/src/nav.rs`), which closes the menu or dialog on top, then the page, and only leaves the app from the main one - to the background, so a run goes on. Anything new that opens over a page has to call `use_back`, or the button will leave the page behind it; `Menu` and `Dialog` already do.
- **Foreground-service type.** A service of yours needing something other than `microphone` is a manifest change, not a CI one - but it is the first thing to check if a background run is refused on Android 14+.
- **The WebAssembly lint is the guard rail for iOS.** `cargo clippy --target wasm32-unknown-unknown` runs on every push, so a dependency that only exists on a phone - SQLite, Tokio's threads, the file system - breaks the build at once instead of breaking Safari silently.
- **A green web job is not a working web app.** It says the Rust compiles, the page is built and the manifest, the icons and the service worker are in it. Whether Safari behaves is a different question, and nothing here has yet been opened on a real iPhone.
- **The favicon is the design's own logo.** `web/icons/next.svg` is `design/logo.svg` re-framed on its bounding box - the drawing sits in the middle band of a 512 square, which as a tab icon would be a sliver floating in empty space. The wordmark had no explicit fill, so it fell back to black and vanished on a dark tab strip; it now follows `prefers-color-scheme`, like the interface. The PNG stays declared after it for browsers that ignore SVG favicons. The home-screen icons beside it are still the generated blue `N` of `web/make-icons.py`, not the logo.
- **The service worker is network-first.** A cached WebAssembly bundle one version behind would run old code against new data, so every request goes to the network first and the cache only answers when the network does not. The cache's name carries the commit, which retires the old one at each deploy.
- **Pages publishes the whole origin.** The data of the web app belongs to the address it is served from: moving the site, or renaming the repository, gives every user an empty application. Say so before you do it.
