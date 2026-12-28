//! Compile a song folder's instruments/*.rs and render with that program.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use retake_song::{
    atomic_write_text, cache_dir, curves_path, file_exists, list_dir, program_name, read_file_text,
    render_info_path, song_path, take_dir,
};

use crate::paths::join_path;
use crate::state::remove_path;
use crate::text::{line, one_line, stop, Stop};

pub struct Built {
    pub song: String,
    pub program: String,
    #[allow(dead_code)]
    pub fresh: bool,
}

fn read(path: &str) -> Result<String, Stop> {
    read_file_text(path).map_err(|e| stop(one_line(&e)))
}

fn names(folder: &str) -> Result<Vec<String>, Stop> {
    if !file_exists(folder) {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    for name in list_dir(folder).map_err(|e| stop(format!("cannot list {} ({})", line(folder), one_line(&e))))? {
        if name.ends_with(".rs") {
            out.push(name);
        }
    }
    out.sort();
    Ok(out)
}

fn print_of(parts: &[String]) -> u64 {
    let mut all = String::new();
    for p in parts {
        all.push_str(&p.len().to_string());
        all.push(':');
        all.push_str(p);
    }
    retake_engine::seed_of(&all)
}

/// What a take stores: song.json and instruments/*.rs.
pub fn song_print(song: &str) -> Result<String, Stop> {
    let mut parts = vec![read(&song_path(song))?];
    let folder = join_path(song, "instruments");
    for name in names(&folder)? {
        parts.push(name.clone());
        parts.push(read(&join_path(&folder, &name))?);
    }
    Ok(format!("{}", print_of(&parts)))
}

fn rust_root(root: &str) -> String {
    join_path(root, "rust")
}

fn crate_path(root: &str, name: &str) -> String {
    Path::new(&rust_root(root))
        .join("crates")
        .join(name)
        .to_string_lossy()
        .replace('\\', "/")
}

fn module_name(file: &str) -> Result<String, Stop> {
    let stem = file.strip_suffix(".rs").unwrap_or(file);
    if stem.is_empty()
        || !stem
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        || stem.chars().next().is_some_and(|c| c.is_ascii_digit())
    {
        return Err(stop(format!(
            "instruments/{file} must be a Rust module name such as kick.rs"
        )));
    }
    Ok(stem.to_string())
}

fn write_work(root: &str, song: &str, work: &str) -> Result<(), Stop> {
    let folder = join_path(song, "instruments");
    let files = names(&folder)?;
    if !files.iter().any(|n| n == "band.rs") {
        return Err(stop("instruments/band.rs is missing"));
    }
    fs::create_dir_all(join_path(work, "src"))
        .map_err(|e| stop(format!("cannot make the build folder ({})", e.kind())))?;
    let mut lib = String::from("#![allow(unused_mut, unused_variables, unused_assignments, dead_code, non_snake_case, unused_parens, unused_imports)]\n");
    for name in &files {
        let module = module_name(name)?;
        lib.push_str(&format!("pub mod {module};\n"));
        let dest = join_path(&join_path(work, "src"), name);
        atomic_write_text(&dest, &read(&join_path(&folder, name))?).map_err(|e| stop(one_line(&e)))?;
    }
    atomic_write_text(&join_path(&join_path(work, "src"), "lib.rs"), &lib).map_err(|e| stop(one_line(&e)))?;
    let engine = crate_path(root, "retake-engine");
    let instruments = crate_path(root, "retake-instruments");
    let song_crate = crate_path(root, "retake-song");
    let cargo = format!(
        "[package]\nname = \"retake-song-render\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[dependencies]\nretake-engine = {{ path = \"{engine}\" }}\nretake-instruments = {{ path = \"{instruments}\" }}\nretake-song = {{ path = \"{song_crate}\" }}\n\n[profile.dev]\noverflow-checks = false\n\n[profile.release]\noverflow-checks = false\n"
    );
    atomic_write_text(&join_path(work, "Cargo.toml"), &cargo).map_err(|e| stop(one_line(&e)))?;
    let main = r#"use retake_engine::{prepare_sound, render_song, song_lane_sounds};
use retake_instruments::WithBuiltins;
use retake_song_render::band::Band;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(|s| s.as_str()) == Some("--prepare") {
        if args.len() < 5 {
            eprintln!("usage: render --prepare SONG LANE SOUND OUT [KEY...]");
            std::process::exit(2);
        }
        let mut keys = Vec::new();
        for k in args.iter().skip(5) {
            if let Ok(n) = k.parse::<u64>() {
                keys.push(n);
            }
        }
        let needed = retake_engine::prepare_needed_sounds(&args[1], &args[2], &args[3], &args[4], &keys);
        let kit = WithBuiltins::for_sounds(Band::default(), &needed);
        if let Err(err) = prepare_sound(&kit, &args[1], &args[2], &args[3], &args[4], &keys) {
            eprintln!("{}", err.message());
            std::process::exit(1);
        }
        return;
    }
    if args.len() != 2 {
        eprintln!("usage: render <song folder> <output folder>");
        std::process::exit(2);
    }
    let sounds = song_lane_sounds(&args[0]);
    let kit = WithBuiltins::for_sounds(Band::default(), &sounds);
    match render_song(&kit, &args[0], &args[1]) {
        Ok(done) => eprintln!(
            "rendered {} events, {} lanes, {} frames",
            done.events.events.len(),
            done.info.lanes.len(),
            done.info.frames
        ),
        Err(err) => {
            eprintln!("{}", err.message());
            std::process::exit(1);
        }
    }
}
"#;
    atomic_write_text(&join_path(&join_path(work, "src"), "main.rs"), main).map_err(|e| stop(one_line(&e)))?;
    Ok(())
}

fn cargo_bin() -> String {
    if cfg!(windows) {
        "cargo.exe".into()
    } else {
        "cargo".into()
    }
}

fn compile_words(stdout: &str, stderr: &str) -> String {
    let text = format!("{stdout}{stderr}").replace("src/", "instruments/");
    let mut kept = Vec::new();
    for one in text.lines() {
        if !one.trim().is_empty() {
            kept.push(one.to_string());
        }
    }
    if kept.len() > 24 {
        kept.split_off(kept.len() - 24).join("\n")
    } else {
        kept.join("\n")
    }
}

/// Builds the render program of a song, or returns the one that already matches its source.
pub fn build_song(root: &str, song: &str) -> Result<Built, Stop> {
    build_song_for(root, song, song)
}

pub fn build_song_for(root: &str, song: &str, _kit_from: &str) -> Result<Built, Stop> {
    retake_song::load_song(song).map_err(|e| stop(one_line(&e)))?;
    let fingerprint = song_print(song)?;
    let work = join_path(
        &join_path(root, "build/work"),
        &format!("{}", retake_engine::seed_of(song)),
    );
    let program = join_path(&work, &program_name("render"));
    let mark = join_path(&work, "fingerprint");
    if file_exists(&program) && file_exists(&mark) && read(&mark)? == fingerprint {
        return Ok(Built {
            song: song.to_string(),
            program,
            fresh: false,
        });
    }
    remove_path(&work).map_err(|e| stop(format!("cannot clear the build folder ({})", e.what)))?;
    write_work(root, song, &work)?;
    let mut cmd = Command::new(cargo_bin());
    cmd.args(["build", "--release", "--offline"])
        .current_dir(&work)
        .env("CARGO_TARGET_DIR", join_path(&work, "target"));
    let output = match cmd.output() {
        Ok(out) => out,
        Err(_) => {
            let mut retry = Command::new(cargo_bin());
            retry
                .args(["build", "--release"])
                .current_dir(&work)
                .env("CARGO_TARGET_DIR", join_path(&work, "target"));
            retry
                .output()
                .map_err(|e| stop(format!("cannot run cargo ({e}); install a stable Rust toolchain")))?
        }
    };
    if !output.status.success() {
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        if stderr.contains("offline") || stderr.contains("no matching package") {
            let mut retry = Command::new(cargo_bin());
            retry
                .args(["build", "--release"])
                .current_dir(&work)
                .env("CARGO_TARGET_DIR", join_path(&work, "target"));
            let output = retry
                .output()
                .map_err(|e| stop(format!("cannot run cargo ({e})")))?;
            if !output.status.success() {
                return Err(stop(compile_words(
                    &String::from_utf8_lossy(&output.stdout),
                    &String::from_utf8_lossy(&output.stderr),
                )));
            }
        } else {
            return Err(stop(compile_words(&stdout, &stderr)));
        }
    }
    let built_bin = PathBuf::from(join_path(&join_path(&work, "target"), "release"))
        .join(program_name("retake-song-render"));
    if !built_bin.is_file() {
        return Err(stop("the song render program was not produced"));
    }
    fs::copy(&built_bin, &program).map_err(|e| stop(format!("cannot install the built program ({e})")))?;
    atomic_write_text(&mark, &fingerprint).map_err(|e| stop(one_line(&e)))?;
    Ok(Built {
        song: song.to_string(),
        program,
        fresh: true,
    })
}

fn run_program(program: &str, args: &[&str]) -> Result<(), Stop> {
    let output = Command::new(program)
        .args(args)
        .output()
        .map_err(|_| stop(format!("cannot start the render program {}", line(program))))?;
    if !output.status.success() {
        let said = String::from_utf8_lossy(&output.stderr);
        return Err(stop(format!("the render failed: {}", said.trim())));
    }
    Ok(())
}

/// Runs a built render program. The output folder is emptied first.
pub fn run_render(built: &Built, song: &str, out: &str) -> Result<(), Stop> {
    let folder = if song.is_empty() {
        built.song.as_str()
    } else {
        song
    };
    remove_path(out).map_err(|_| stop(format!("cannot clear {}", line(out))))?;
    run_program(&built.program, &[folder, out])
}

pub fn run_prepare(
    built: &Built,
    song: &str,
    lane: &str,
    sound: &str,
    out_dir: &str,
    keys: &[u64],
) -> Result<(), Stop> {
    let mut args = vec![
        "--prepare".to_string(),
        song.to_string(),
        lane.to_string(),
        sound.to_string(),
        out_dir.to_string(),
    ];
    for k in keys {
        args.push(k.to_string());
    }
    let refs: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
    run_program(&built.program, &refs)
}

pub fn strip_snapshot_suffix(name: &str) -> String {
    if name.ends_with(".snapshot") {
        name[..name.len() - 9].to_string()
    } else {
        name.to_string()
    }
}

/// Makes cache/<n> from what take n holds, if it is not there.
pub fn ensure_cache(root: &str, song: &str, n: u64) -> Result<(), Stop> {
    let cache = cache_dir(song, n);
    if file_exists(&render_info_path(&cache)) && file_exists(&curves_path(&cache)) {
        return Ok(());
    }
    let take = take_dir(song, n);
    let copy = join_path(
        &join_path(root, "build/work"),
        &format!("{}-take", retake_engine::seed_of(song)),
    );
    remove_path(&copy).map_err(|e| stop(format!("cannot clear the build folder ({})", e.what)))?;
    fs::create_dir_all(join_path(&copy, "instruments"))
        .map_err(|e| stop(format!("cannot clear the build folder ({})", e.kind())))?;
    atomic_write_text(&song_path(&copy), &read(&join_path(&take, "song.json"))?)
        .map_err(|e| stop(one_line(&e)))?;
    let folder = join_path(&take, "instruments");
    let mut kept = Vec::new();
    if file_exists(&folder) {
        for name in list_dir(&folder).map_err(|e| stop(format!("take {n} has no instruments ({})", one_line(&e))))? {
            if name.ends_with(".snapshot") {
                kept.push(name);
            }
        }
    }
    for name in kept {
        let dest = join_path(
            &join_path(&copy, "instruments"),
            &strip_snapshot_suffix(&name),
        );
        atomic_write_text(&dest, &read(&join_path(&folder, &name))?).map_err(|e| stop(one_line(&e)))?;
    }
    let built = build_song_for(root, &copy, song)?;
    run_render(&built, &copy, &cache)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strip_snapshot_suffix_only_removes_trailing_snapshot() {
        assert_eq!(strip_snapshot_suffix("kick.rs.snapshot"), "kick.rs");
        assert_eq!(
            strip_snapshot_suffix("my.snapshot.rs.snapshot"),
            "my.snapshot.rs"
        );
        assert_eq!(strip_snapshot_suffix("kick.rs"), "kick.rs");
    }
}
