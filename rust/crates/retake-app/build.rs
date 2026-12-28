use std::env;
use std::path::{Path, PathBuf};

fn dunce_path(path: &Path) -> PathBuf {
    let raw = path.to_string_lossy();
    let trimmed = raw.strip_prefix(r"\\?\").unwrap_or(&raw);
    PathBuf::from(trimmed)
}

fn main() {
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let app = dunce_path(&manifest.join("../../../app"));

    println!("cargo:rerun-if-changed={}", app.join("rt_core.h").display());
    println!(
        "cargo:rerun-if-changed={}",
        app.join("vendor/miniaudio.h").display()
    );
    println!(
        "cargo:rerun-if-changed={}",
        app.join("rt_audio_other.c").display()
    );
    println!(
        "cargo:rerun-if-changed={}",
        app.join("rt_midi_other.c").display()
    );
    println!(
        "cargo:rerun-if-changed={}",
        app.join("desktop_other.c").display()
    );
    println!(
        "cargo:rerun-if-changed={}",
        app.join("rt_audio_mac.c").display()
    );
    println!(
        "cargo:rerun-if-changed={}",
        app.join("rt_midi_mac.c").display()
    );

    let mut build = cc::Build::new();
    build.include(&app).include(app.join("vendor"));
    build.warnings(false);

    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    match target_os.as_str() {
        "macos" => {
            build.file(app.join("rt_audio_mac.c"));
            build.file(app.join("rt_midi_mac.c"));
            println!("cargo:rustc-link-lib=framework=AudioToolbox");
            println!("cargo:rustc-link-lib=framework=CoreAudio");
            println!("cargo:rustc-link-lib=framework=CoreFoundation");
            println!("cargo:rustc-link-lib=framework=CoreMIDI");
        }
        "windows" => {
            build.file(app.join("rt_audio_other.c"));
            build.file(app.join("rt_midi_other.c"));
            build.file(app.join("desktop_other.c"));
            build.define("UNICODE", None);
            build.define("_UNICODE", None);
            if env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
                build.flag("/std:c11");
                build.flag("/experimental:c11atomics");
            } else {
                build.std("c11");
            }
            println!("cargo:rustc-link-lib=ole32");
            println!("cargo:rustc-link-lib=user32");
            println!("cargo:rustc-link-lib=advapi32");
            println!("cargo:rustc-link-lib=winmm");
        }
        _ => {
            build.file(app.join("rt_audio_other.c"));
            build.file(app.join("rt_midi_other.c"));
            build.file(app.join("desktop_other.c"));
            build.std("c11");
            println!("cargo:rustc-link-lib=m");
            println!("cargo:rustc-link-lib=pthread");
            println!("cargo:rustc-link-lib=dl");
        }
    }

    build.compile("retake_native");
}
