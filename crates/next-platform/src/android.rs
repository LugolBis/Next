//! The Android specifics no crate covers: vibration, runtime permissions, the app's data directory and
//! the foreground service that keeps a run alive with the screen off.
//!
//! Everything here goes through JNI against the `Context` that `ndk-context` hands out. The one piece
//! that cannot be done from Rust is the foreground service itself: Android requires a `Service` class
//! declared in the manifest, so the app bundles the small Java shim in `mobile/android/` and this module
//! only calls its static methods.

use std::sync::Arc;
use std::time::Duration;

use jni::objects::{JObject, JString, JValue};
use jni::{AttachGuard, JavaVM};
use next_core::permission::PermissionChecker;
use next_core::service::{NextError, NextResult};

use crate::background::BackgroundSession;
use crate::permissions::PlatformPermissions;
use crate::vibration::Vibrator;

/// The fully qualified name of the Java shim the app bundles.
const SHIM: &str = "dev/dioxus/main/NextBackgroundService";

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
            env.call_static_method(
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
            env.call_static_method(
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
            env.call_static_method(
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
            env.call_static_method(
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
            env.call_static_method(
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
            env.call_static_method(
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
            env.call_static_method(SHIM, "stop", "(Landroid/content/Context;)V", &[JValue::Object(context)])?;
            Ok(())
        });
    }

    fn is_running(&self) -> bool {
        with_context(|env, _context| env.call_static_method(SHIM, "isRunning", "()Z", &[])?.z()).unwrap_or(false)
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

/// Hands a crash report to the Kotlin side, which appends it to `crash.log` next to the app's data.
///
/// Rust's own panics never reach Android's crash dialog with anything readable in them: the process
/// aborts and the message stays in the system log, which needs `adb` to read. Routing them through
/// the same file as the Java handler means one place to look, on a phone, over a USB cable.
pub fn record_crash(kind: &str, origin: &str, detail: &str) {
    with_context(|env, context| {
        let kind = env.new_string(kind)?;
        let origin = env.new_string(origin)?;
        let detail = env.new_string(detail)?;
        env.call_static_method(
            "dev/dioxus/main/NextApplication",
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
