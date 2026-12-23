//! Puts the Android resources of `mobile/android/res/` into the project `dx` generates.
//!
//! `dx` writes the whole Android project from templates of its own, launcher icon included, and has no
//! setting to add a resource to it. It does tell the build where the project is, since `wry` drops its
//! Kotlin files there the same way; this follows the same path to the resources next door. The names
//! under `mobile/android/res/` must not be ones `dx` writes itself: which copy won would then depend on
//! who came last.

use std::path::{Path, PathBuf};
use std::{env, fs, io};

/// Set by `dx` for an Android build: `<project>/app/src/main/kotlin/dev/dioxus/main`.
const KOTLIN_DIR: &str = "WRY_ANDROID_KOTLIN_FILES_OUT_DIR";

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed={KOTLIN_DIR}");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("android") {
        return;
    }
    // Absent from a plain `cargo check` for Android, which has no project to write into.
    let Some(kotlin) = env::var_os(KOTLIN_DIR).map(PathBuf::from) else {
        return;
    };
    let resources = kotlin
        .ancestors()
        .find(|directory| directory.ends_with("src/main"))
        .unwrap_or_else(|| panic!("{KOTLIN_DIR} ne désigne pas un projet Android : {}", kotlin.display()))
        .join("res");
    let ours = Path::new(&env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR")).join("../../mobile/android/res");
    if let Err(error) = copy_tree(&ours, &resources) {
        panic!(
            "Ressources Android impossibles à copier vers {} : {error}",
            resources.display()
        );
    }
}

/// Copies `from` into `to`, leaving alone the files already there and identical.
fn copy_tree(from: &Path, to: &Path) -> io::Result<()> {
    println!("cargo:rerun-if-changed={}", from.display());
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let source = entry?.path();
        let target = to.join(source.file_name().expect("a directory entry has a name"));
        if source.is_dir() {
            copy_tree(&source, &target)?;
            continue;
        }
        println!("cargo:rerun-if-changed={}", source.display());
        // Watched too: a project deleted and generated again needs its resources back.
        println!("cargo:rerun-if-changed={}", target.display());
        let content = fs::read(&source)?;
        if fs::read(&target).ok().as_ref() != Some(&content) {
            fs::write(&target, content)?;
        }
    }
    Ok(())
}
