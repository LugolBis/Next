//! The Android specifics no crate covers: vibration, runtime permissions, the app's data directory and
//! the foreground service that keeps a run alive with the screen off.
//!
//! Everything here goes through JNI against the `Context` that `ndk-context` hands out. Two pieces
//! cannot be done from Rust, since Android wants a class of the app's own for them: the foreground
//! service, and the listener `TextToSpeech` reports to. Both live in the Kotlin file under
//! `mobile/android/`, and this module only calls their static methods.

use std::sync::Arc;
use std::time::Duration;

use jni::objects::{JClass, JObject, JString, JValue, JValueOwned};
use jni::{AttachGuard, JavaVM};
use next_core::permission::PermissionChecker;
use next_core::service::{NextError, NextResult};

use crate::background::BackgroundSession;
use crate::permissions::PlatformPermissions;
use crate::vibration::Vibrator;

/// The app's own Kotlin classes, all in `mobile/android/MainActivity.kt`.
const SHIM: &str = "dev.dioxus.main.NextBackgroundService";
const JOURNAL: &str = "dev.dioxus.main.NextApplication";

/// Runs `action` with the JNI environment and the app `Context`, or returns `None` when the process has
/// no Android context (which only happens in a unit test).
fn with_context<T>(action: impl FnOnce(&mut AttachGuard<'_>, &JObject) -> jni::errors::Result<T>) -> Option<T> {
    let ctx = ndk_context::android_context();
    if ctx.vm().is_null() || ctx.context().is_null() {
        return None;
    }
    // Safety: `ndk-context` hands out the pointers the runtime published for this process.
    let vm = unsafe { JavaVM::from_raw(ctx.vm().cast()) }.ok()?;
    let mut env = vm.attach_current_thread().ok()?;
    let context = unsafe { JObject::from_raw(ctx.context().cast()) };
    match action(&mut env, &context) {
        Ok(value) => Some(value),
        Err(e) => {
            log::warn!("JNI call failed: {e}");
            // Leaving a pending Java exception would poison every later call.
            let _ = env.exception_clear();
            None
        }
    }
}

/// Calls a static method of one of the app's **own** classes, named with dots.
///
/// The class is asked of the application's class loader, never of JNI's `FindClass`, which is what
/// passing a name to `call_static_method` comes down to. On a thread Rust created there is no Java frame
/// to take a loader from, so `FindClass` falls back on the system's, which knows Android's classes and
/// none of ours: every such call failed, and failed quietly, since [`with_context`] turns it into `None`.
fn call_shim<'a>(
    env: &mut AttachGuard<'a>,
    context: &JObject,
    class: &str,
    method: &str,
    signature: &str,
    args: &[JValue],
) -> jni::errors::Result<JValueOwned<'a>> {
    let loader = env
        .call_method(context, "getClassLoader", "()Ljava/lang/ClassLoader;", &[])?
        .l()?;
    let name = env.new_string(class)?;
    let class = env
        .call_method(
            &loader,
            "loadClass",
            "(Ljava/lang/String;)Ljava/lang/Class;",
            &[JValue::Object(&name)],
        )?
        .l()?;
    env.call_static_method(JClass::from(class), method, signature, args)
}

/// The absolute path of a `File` the `Context` hands back.
fn path_of(env: &mut AttachGuard<'_>, file: &JObject) -> jni::errors::Result<std::path::PathBuf> {
    let path = env
        .call_method(file, "getAbsolutePath", "()Ljava/lang/String;", &[])?
        .l()?;
    let path: String = env.get_string(&JString::from(path))?.into();
    Ok(std::path::PathBuf::from(path))
}

/// The app's data directory: the app-specific external files directory when it is mounted, otherwise
/// the internal one.
pub fn files_dir() -> Option<std::path::PathBuf> {
    with_context(|env, context| {
        let external = env
            .call_method(
                context,
                "getExternalFilesDir",
                "(Ljava/lang/String;)Ljava/io/File;",
                &[JValue::Object(&JObject::null())],
            )?
            .l()?;
        let file = if external.is_null() {
            env.call_method(context, "getFilesDir", "()Ljava/io/File;", &[])?.l()?
        } else {
            external
        };
        path_of(env, &file)
    })
}

/// The internal files directory (`/data/user/0/<package>/files`), where versions of the app before the
/// external directory kept their data. [`crate::paths::AppPaths`] takes those files over once.
pub fn internal_files_dir() -> Option<std::path::PathBuf> {
    with_context(|env, context| {
        let file = env.call_method(context, "getFilesDir", "()Ljava/io/File;", &[])?.l()?;
        path_of(env, &file)
    })
}

/// Vibration through `VibratorManager` (Android 12+) or the legacy `Vibrator`.
#[derive(Debug, Default, Clone, Copy)]
pub struct AndroidVibrator;

impl AndroidVibrator {
    /// The system `Vibrator`, whichever way this Android version exposes it.
    fn resolve<'a>(env: &mut AttachGuard<'a>, context: &JObject) -> jni::errors::Result<JObject<'a>> {
        let manager_name = env.new_string("vibrator_manager")?;
        let manager = env
            .call_method(
                context,
                "getSystemService",
                "(Ljava/lang/String;)Ljava/lang/Object;",
                &[JValue::Object(&manager_name)],
            )?
            .l()?;
        if !manager.is_null() {
            let default = env
                .call_method(&manager, "getDefaultVibrator", "()Landroid/os/Vibrator;", &[])?
                .l()?;
            if !default.is_null() {
                return Ok(default);
            }
        }
        let legacy_name = env.new_string("vibrator")?;
        env.call_method(
            context,
            "getSystemService",
            "(Ljava/lang/String;)Ljava/lang/Object;",
            &[JValue::Object(&legacy_name)],
        )?
        .l()
    }
}

impl Vibrator for AndroidVibrator {
    fn vibrate(&self, duration: Duration) -> NextResult<()> {
        let done = with_context(|env, context| {
            let vibrator = Self::resolve(env, context)?;
            if vibrator.is_null() {
                return Ok(false);
            }
            // DEFAULT_AMPLITUDE is -1; minSdk is 26, so VibrationEffect always exists.
            let effect = env
                .call_static_method(
                    "android/os/VibrationEffect",
                    "createOneShot",
                    "(JI)Landroid/os/VibrationEffect;",
                    &[JValue::Long(duration.as_millis() as i64), JValue::Int(-1)],
                )?
                .l()?;
            env.call_method(
                &vibrator,
                "vibrate",
                "(Landroid/os/VibrationEffect;)V",
                &[JValue::Object(&effect)],
            )?;
            Ok(true)
        });
        match done {
            Some(true) => Ok(()),
            _ => Err(NextError::ServiceUnavailable(
                "Vibrator n'est pas disponible sur cet appareil".into(),
            )),
        }
    }

    fn cancel(&self) {
        with_context(|env, context| {
            let vibrator = Self::resolve(env, context)?;
            if !vibrator.is_null() {
                env.call_method(&vibrator, "cancel", "()V", &[])?;
            }
            Ok(())
        });
    }

    fn has_vibrator(&self) -> bool {
        with_context(|env, context| {
            let vibrator = Self::resolve(env, context)?;
            if vibrator.is_null() {
                return Ok(false);
            }
            env.call_method(&vibrator, "hasVibrator", "()Z", &[])?.z()
        })
        .unwrap_or(false)
    }
}

/// Runtime permissions through `Context.checkSelfPermission` and the Java shim's request helper.
#[derive(Debug, Default, Clone, Copy)]
pub struct AndroidPermissions;

impl PermissionChecker for AndroidPermissions {
    fn is_granted(&self, permission: &str) -> bool {
        with_context(|env, context| {
            let name = env.new_string(permission)?;
            // PERMISSION_GRANTED is 0.
            let result = env
                .call_method(
                    context,
                    "checkSelfPermission",
                    "(Ljava/lang/String;)I",
                    &[JValue::Object(&name)],
                )?
                .i()?;
            Ok(result == 0)
        })
        // No Android context means a unit test: nothing is gated there.
        .unwrap_or(true)
    }
}

impl PlatformPermissions for AndroidPermissions {
    fn request(&self, permissions: &[&str]) {
        let joined = permissions.join(",");
        with_context(|env, context| {
            let names = env.new_string(&joined)?;
            call_shim(
                env,
                context,
                SHIM,
                "requestPermissions",
                "(Landroid/content/Context;Ljava/lang/String;)V",
                &[JValue::Object(context), JValue::Object(&names)],
            )?;
            Ok(())
        });
    }

    fn open_app_settings(&self) {
        with_context(|env, context| {
            call_shim(
                env,
                context,
                SHIM,
                "openAppSettings",
                "(Landroid/content/Context;)V",
                &[JValue::Object(context)],
            )?;
            Ok(())
        });
    }

    fn battery_optimized(&self) -> bool {
        with_context(|env, context| {
            call_shim(
                env,
                context,
                SHIM,
                "isBatteryOptimized",
                "(Landroid/content/Context;)Z",
                &[JValue::Object(context)],
            )?
            .z()
        })
        .unwrap_or(false)
    }

    fn open_battery_settings(&self) {
        with_context(|env, context| {
            call_shim(
                env,
                context,
                SHIM,
                "openBatterySettings",
                "(Landroid/content/Context;)V",
                &[JValue::Object(context)],
            )?;
            Ok(())
        });
    }
}

/// The foreground service of type `microphone`: a persistent notification plus a bounded wake lock, so
/// a run holding the `listener` survives a locked screen.
#[derive(Debug, Default, Clone, Copy)]
pub struct AndroidBackgroundSession;

impl BackgroundSession for AndroidBackgroundSession {
    fn start(&self, activity_id: &str, activity_name: &str) -> NextResult<()> {
        let started = with_context(|env, context| {
            let id = env.new_string(activity_id)?;
            let name = env.new_string(activity_name)?;
            call_shim(
                env,
                context,
                SHIM,
                "start",
                "(Landroid/content/Context;Ljava/lang/String;Ljava/lang/String;)Z",
                &[JValue::Object(context), JValue::Object(&id), JValue::Object(&name)],
            )?
            .z()
        });
        match started {
            Some(true) => Ok(()),
            Some(false) => Err(NextError::ServiceUnavailable(
                "Android a refusé le service d'arrière-plan : vérifiez l'autorisation du micro et les notifications."
                    .into(),
            )),
            None => Err(NextError::ServiceUnavailable(
                "Impossible de démarrer le service d'arrière-plan.".into(),
            )),
        }
    }

    fn update(&self, progress: &str) {
        with_context(|env, context| {
            let text = env.new_string(progress)?;
            call_shim(
                env,
                context,
                SHIM,
                "update",
                "(Landroid/content/Context;Ljava/lang/String;)V",
                &[JValue::Object(context), JValue::Object(&text)],
            )?;
            Ok(())
        });
    }

    fn stop(&self) {
        with_context(|env, context| {
            call_shim(
                env,
                context,
                SHIM,
                "stop",
                "(Landroid/content/Context;)V",
                &[JValue::Object(context)],
            )?;
            Ok(())
        });
    }

    fn is_running(&self) -> bool {
        with_context(|env, context| call_shim(env, context, SHIM, "isRunning", "()Z", &[])?.z()).unwrap_or(false)
    }
}

/// What the notification's "Arrêter" button calls. Registered by the app at start-up, called from the
/// Java shim's thread, so it must be cheap and must not touch the interface directly.
static STOP_HANDLER: std::sync::Mutex<Option<Arc<dyn Fn() + Send + Sync>>> = std::sync::Mutex::new(None);

/// Registers what "Arrêter" does; replaces any earlier handler.
pub fn set_stop_handler(handler: Arc<dyn Fn() + Send + Sync>) {
    *STOP_HANDLER.lock().expect("stop handler") = Some(handler);
}

/// Called by `NextBackgroundService` when the user taps "Arrêter" on the persistent notification.
///
/// # Safety
/// Called by the JVM through JNI, with the signature declared by the Kotlin `external fun`.
#[no_mangle]
pub extern "C" fn Java_dev_dioxus_main_NextBackgroundService_nativeStopRequested(
    _env: jni::JNIEnv,
    _class: jni::objects::JClass,
) {
    let handler = STOP_HANDLER.lock().expect("stop handler").clone();
    if let Some(handler) = handler {
        handler();
    }
}

/// The voice, through the `NextSpeech` object of `mobile/android/MainActivity.kt`.
///
/// Android reports the end of an utterance to a Java listener, so this cannot be Rust alone. The `tts`
/// crate brings a class of its own for that, which it needs from the moment the library loads and which
/// `dx` has no way to package; see the note in this crate's `Cargo.toml`.
#[cfg(feature = "speech")]
#[derive(Debug, Default, Clone, Copy)]
pub struct AndroidSpeech;

#[cfg(feature = "speech")]
mod speech {
    use std::collections::HashMap;
    use std::sync::atomic::{AtomicI64, Ordering};
    use std::sync::{LazyLock, Mutex, MutexGuard, PoisonError};
    use std::time::Duration;

    use async_trait::async_trait;
    use jni::objects::{JClass, JString, JValue};
    use jni::sys::jlong;
    use jni::JNIEnv;
    use next_core::service::{NextError, NextResult};
    use tokio::sync::oneshot;

    use super::{call_shim, with_context, AndroidSpeech};
    use crate::speech::SpeechSynthesizer;

    const SPEECH: &str = "dev.dioxus.main.NextSpeech";

    /// How long one utterance may take before the service gives up on it.
    const UTTERANCE_TIMEOUT: Duration = Duration::from_secs(300);

    /// `None` when the text was read, otherwise why it was not.
    type Outcome = Option<String>;

    /// The utterances Android has not reported on yet, by the number it was given for them.
    static PENDING: LazyLock<Mutex<HashMap<jlong, oneshot::Sender<Outcome>>>> = LazyLock::new(Mutex::default);
    static NEXT_ID: AtomicI64 = AtomicI64::new(1);

    /// Never panics on a poisoned lock: one of the callers is Java, which a panic must not cross into.
    fn pending() -> MutexGuard<'static, HashMap<jlong, oneshot::Sender<Outcome>>> {
        PENDING.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Silences the voice if the utterance is still being read when this goes, which is how dropping the
    /// future (the "Arrêter" button) stops it.
    struct Speaking(jlong);

    impl Drop for Speaking {
        fn drop(&mut self) {
            if pending().remove(&self.0).is_some() {
                with_context(|env, context| call_shim(env, context, SPEECH, "stop", "()V", &[])?.v());
            }
        }
    }

    #[async_trait]
    impl SpeechSynthesizer for AndroidSpeech {
        async fn speak(&self, text: &str, rate: f32, language: &str) -> NextResult<()> {
            let (done, outcome) = oneshot::channel();
            let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
            pending().insert(id, done);
            let _speaking = Speaking(id);

            with_context(|env, context| {
                let text = env.new_string(text)?;
                let language = env.new_string(language)?;
                call_shim(
                    env,
                    context,
                    SPEECH,
                    "speak",
                    "(Landroid/content/Context;JLjava/lang/String;FLjava/lang/String;)V",
                    &[
                        JValue::Object(context),
                        JValue::Long(id),
                        JValue::Object(&text),
                        JValue::Float(rate),
                        JValue::Object(&language),
                    ],
                )?
                .v()
            })
            .ok_or_else(|| NextError::ServiceUnavailable("Synthèse vocale indisponible sur cet appareil.".into()))?;

            match next_core::time::timeout(UTTERANCE_TIMEOUT, outcome).await {
                Ok(Ok(Some(reason))) => Err(NextError::ServiceUnavailable(format!(
                    "Impossible de lire le texte : {reason}."
                ))),
                _ => Ok(()),
            }
        }

        fn release(&self) {
            // An engine being shut down reports nothing more: whoever still waits is let go here.
            pending().clear();
            with_context(|env, context| call_shim(env, context, SPEECH, "release", "()V", &[])?.v());
        }
    }

    /// Called by `NextSpeech` once an utterance is over, on whichever thread Android reports it.
    #[no_mangle]
    pub extern "system" fn Java_dev_dioxus_main_NextSpeech_nativeFinished(
        mut env: JNIEnv,
        _class: JClass,
        id: jlong,
        error: JString,
    ) {
        let outcome = if error.is_null() {
            None
        } else {
            Some(match env.get_string(&error) {
                Ok(reason) => reason.into(),
                Err(_) => "raison inconnue".to_string(),
            })
        };
        if let Some(done) = pending().remove(&id) {
            let _ = done.send(outcome);
        }
    }
}

/// Hands a crash report to the Kotlin side, which appends it to `crash.log` next to the app's data.
///
/// Rust's own panics never reach Android's crash dialog with anything readable in them: the process
/// aborts and the message stays in the system log, which needs `adb` to read. Routing them through
/// the same file as the Java handler means one place to look, on a phone, over a USB cable.
pub fn record_crash(kind: &str, origin: &str, detail: &str) {
    with_context(|env, context| {
        // A panic often comes from unwrapping a failed JNI call, whose exception is then still pending.
        // Android aborts on the next JNI call made in that state, so it has to go before anything can
        // be written; and it is the actual reason, so it goes into the report.
        let mut detail = detail.to_string();
        if env.exception_check()? {
            let thrown = env.exception_occurred()?;
            env.exception_clear()?;
            let trace = env
                .call_static_method(
                    "android/util/Log",
                    "getStackTraceString",
                    "(Ljava/lang/Throwable;)Ljava/lang/String;",
                    &[JValue::Object(&thrown)],
                )?
                .l()?;
            let trace: String = env.get_string(&JString::from(trace))?.into();
            detail.push_str("\n\nException Java en attente :\n");
            detail.push_str(&trace);
        }
        let kind = env.new_string(kind)?;
        let origin = env.new_string(origin)?;
        let detail = env.new_string(detail)?;
        call_shim(
            env,
            context,
            JOURNAL,
            "record",
            "(Landroid/content/Context;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V",
            &[
                JValue::Object(context),
                JValue::Object(&kind),
                JValue::Object(&origin),
                JValue::Object(&detail),
            ],
        )?;
        Ok(())
    });
}

/// Makes every Rust panic land in `crash.log`, then lets it carry on exactly as it would have.
///
/// Call it once, as early as the process allows. The previous hook still runs, so nothing about how
/// the process dies changes — this only makes the reason legible without a cable and a toolchain.
pub fn report_panics() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let location = match info.location() {
            Some(at) => format!("{}:{}:{}", at.file(), at.line(), at.column()),
            None => "emplacement inconnu".to_string(),
        };
        let message = info.to_string();
        let backtrace = std::backtrace::Backtrace::force_capture().to_string();
        log::error!("panique Rust à {location} : {message}");
        record_crash("Rust", &location, &format!("{message}\n\n{backtrace}"));
        previous(info);
    }));
}

/// Every Android capability, assembled.
pub fn capabilities() -> (
    Arc<dyn Vibrator>,
    Arc<dyn PlatformPermissions>,
    Arc<dyn BackgroundSession>,
) {
    (
        Arc::new(AndroidVibrator),
        Arc::new(AndroidPermissions),
        Arc::new(AndroidBackgroundSession),
    )
}
