//! Song folders, the Retake root, trust, and the last song used.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use retake_song::{atomic_write_text, file_exists, read_file_text, song_path};

use crate::text::{line, one_line, stop, Stop};

fn join(dir: &str, name: &str) -> String {
    Path::new(dir).join(name).to_string_lossy().into_owned()
}

fn looks_like_root(path: &Path) -> bool {
    path.join("songs").join("how-low-60s").join("song.json").is_file()
        || (path.join("songs").is_dir() && path.join("rust").join("Cargo.toml").is_file())
}

fn walk_root(start: &Path) -> Option<PathBuf> {
    let mut cur = start.to_path_buf();
    loop {
        if looks_like_root(&cur) {
            return Some(cur);
        }
        if !cur.pop() {
            return None;
        }
    }
}

/// The Retake folder: songs, takes, and the window binary live under it.
pub fn tool_root() -> Result<String, Stop> {
    if let Ok(v) = env::var("RETAKE_ROOT") {
        let trimmed = v.trim();
        if !trimmed.is_empty() {
            return Ok(trimmed.to_string());
        }
    }
    if let Ok(exe) = env::current_exe() {
        if let Some(dir) = exe.parent() {
            if let Some(root) = walk_root(dir) {
                return Ok(root.to_string_lossy().into_owned());
            }
        }
    }
    if let Ok(cwd) = env::current_dir() {
        if let Some(root) = walk_root(&cwd) {
            return Ok(root.to_string_lossy().into_owned());
        }
    }
    Err(stop("cannot find the Retake folder; set RETAKE_ROOT"))
}

fn user_home() -> Option<String> {
    env::var("HOME")
        .ok()
        .or_else(|| env::var("USERPROFILE").ok())
        .filter(|s| !s.is_empty())
}

fn home_dir() -> Result<String, Stop> {
    if let Ok(v) = env::var("RETAKE_HOME") {
        if !v.is_empty() {
            return Ok(v);
        }
    }
    let Some(home) = user_home() else {
        return Err(stop("set HOME or RETAKE_HOME"));
    };
    Ok(join(&home, ".config/retake"))
}

/// A resolved path. Windows writes it as \\?\C:\..., and it cannot start a program in such a folder.
fn resolved(path: &str) -> Result<String, Stop> {
    let real = fs::canonicalize(path).map_err(|_| stop(format!("no such folder: {}", line(path))))?;
    let mut text = real.to_string_lossy().into_owned();
    if cfg!(windows) && text.starts_with(r"\\?\") && text.len() > 6 && text.as_bytes().get(5) == Some(&b':')
    {
        text = text[4..].to_string();
    }
    Ok(text)
}

/// The absolute form of a song folder, with links in the path resolved.
pub fn canonical(dir: &str) -> Result<String, Stop> {
    let real = resolved(dir)?;
    if !file_exists(&real) {
        return Err(stop(format!("no such folder: {}", line(dir))));
    }
    if real.contains('\n') {
        return Err(stop("a song folder path cannot contain a line break"));
    }
    if !file_exists(&song_path(&real)) {
        return Err(stop(format!(
            "{} has no song.json; give a song folder with --song",
            line(&real)
        )));
    }
    Ok(real)
}

fn is_link(path: &str) -> bool {
    fs::symlink_metadata(path)
        .map(|m| m.file_type().is_symlink())
        .unwrap_or(false)
}

fn refuse_links_in(dir: &str, rel: &str) -> Result<(), Stop> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Ok(());
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let child_rel = format!("{rel}/{}", line(&name));
        let child = join(dir, &name);
        let kind = entry.file_type().ok();
        if kind.map(|k| k.is_symlink()).unwrap_or(false) || is_link(&child) {
            return Err(stop(format!(
                "{child_rel} is a link; a song folder must hold real files"
            )));
        }
        if kind.map(|k| k.is_dir()).unwrap_or(false) {
            refuse_links_in(&child, &child_rel)?;
        }
    }
    Ok(())
}

/// Refuses links inside a song folder, so no read or write leaves it.
pub fn refuse_links(song: &str) -> Result<(), Stop> {
    for name in [
        "song.json",
        "rules.json",
        "mixer.json",
        "proposals.json",
        "instruments",
        "marks",
        "takes",
        "cache",
        ".retake",
    ] {
        let path = join(song, name);
        if is_link(&path) {
            return Err(stop(format!(
                "{name} is a link; a song folder must hold real files"
            )));
        }
        if matches!(name, "instruments" | "marks" | "takes" | "cache" | ".retake") {
            refuse_links_in(&path, name)?;
        }
    }
    Ok(())
}

fn trust_path() -> Result<String, Stop> {
    Ok(join(&home_dir()?, "trusted"))
}

/// True for the bundled song and for folders the user trusted with `retake trust`.
pub fn is_trusted(song: &str) -> Result<bool, Stop> {
    if let Ok(root) = tool_root() {
        let songs = join(&root, "songs");
        let bundled = resolved(&join(&songs, "how-low-60s")).unwrap_or_default();
        if song == bundled {
            return Ok(true);
        }
    }
    let path = trust_path()?;
    if !file_exists(&path) {
        return Ok(false);
    }
    let text = read_file_text(&path).map_err(|e| stop(one_line(&e)))?;
    Ok(text.split('\n').any(|one| one == song))
}

pub fn require_trust(song: &str) -> Result<(), Stop> {
    if !is_trusted(song)? {
        return Err(stop(format!(
            "this song holds code that is not trusted; ask the user, then run: retake trust '{}'",
            line(song)
        )));
    }
    Ok(())
}

pub fn add_trust(song: &str) -> Result<(), Stop> {
    if is_trusted(song)? {
        return Ok(());
    }
    let path = trust_path()?;
    let mut old = String::new();
    if file_exists(&path) {
        old = read_file_text(&path).map_err(|e| stop(one_line(&e)))?;
    }
    old.push_str(song);
    old.push('\n');
    atomic_write_text(&path, &old).map_err(|e| stop(one_line(&e)))?;
    Ok(())
}

/// The song folder of a command: --song, else the current folder, else the last one used.
pub fn find_song(flag: Option<&str>) -> Result<String, Stop> {
    if let Some(dir) = flag {
        let song = canonical(dir)?;
        remember(&song);
        return Ok(song);
    }
    if file_exists("song.json") {
        return canonical(".");
    }
    let last = join(&home_dir()?, "last");
    if file_exists(&last) {
        let text = read_file_text(&last).unwrap_or_default();
        if !text.trim().is_empty() {
            return canonical(text.trim());
        }
    }
    Err(stop("which song? add --song SONGFOLDER"))
}

pub fn remember(song: &str) {
    if let Ok(home) = home_dir() {
        let _ = atomic_write_text(&join(&home, "last"), &format!("{song}\n"));
    }
}

pub fn join_path(dir: &str, name: &str) -> String {
    join(dir, name)
}
