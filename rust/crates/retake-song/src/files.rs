use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;
use serde::Serialize;

use crate::error::{problem, Problem, SongError};
use crate::jsontext::pretty_json;

fn io_error(path: &str, kind: &str) -> SongError {
    problem(path, "", &format!("cannot use the file ({kind})"))
}

pub fn parent_folder(path: &str) -> String {
    Path::new(path)
        .parent()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Replaces `path` in one step: a sibling temporary file is written, flushed to disk and
/// renamed over `path`.
pub fn atomic_write(path: &str, bytes: &[u8]) -> Result<(), SongError> {
    let dir = parent_folder(path);
    if !dir.is_empty() {
        fs::create_dir_all(&dir).map_err(|e| io_error(path, &e.kind().to_string()))?;
    }
    let tmp = format!("{path}.tmp");
    {
        let mut f = fs::File::create(&tmp).map_err(|e| io_error(path, &e.kind().to_string()))?;
        f.write_all(bytes)
            .map_err(|e| io_error(path, &e.kind().to_string()))?;
        f.sync_all()
            .map_err(|e| io_error(path, &e.kind().to_string()))?;
    }
    fs::rename(&tmp, path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        io_error(path, &e.kind().to_string())
    })?;
    Ok(())
}

pub fn atomic_write_text(path: &str, text: &str) -> Result<(), SongError> {
    atomic_write(path, text.as_bytes())
}

pub fn file_exists(path: &str) -> bool {
    Path::new(path).exists()
}

pub fn program_name(name: &str) -> String {
    if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_string()
    }
}

pub fn list_dir(path: &str) -> Result<Vec<String>, SongError> {
    let mut out = Vec::new();
    if !file_exists(path) {
        return Ok(out);
    }
    let entries = fs::read_dir(path).map_err(|e| {
        problem(path, "", &format!("cannot list the folder ({})", e.kind()))
    })?;
    for entry in entries {
        let entry = entry.map_err(|e| {
            problem(path, "", &format!("cannot list the folder ({})", e.kind()))
        })?;
        out.push(entry.file_name().to_string_lossy().into_owned());
    }
    out.sort();
    Ok(out)
}

pub fn remove_file(path: &str) -> Result<(), SongError> {
    fs::remove_file(path).map_err(|e| io_error(path, &e.kind().to_string()))
}

pub fn remove_tree(path: &str) -> Result<(), SongError> {
    if !file_exists(path) {
        return Ok(());
    }
    fs::remove_dir_all(path).map_err(|e| io_error(path, &e.kind().to_string()))
}

pub fn rename_path(from: &str, to: &str) -> Result<(), SongError> {
    fs::rename(from, to).map_err(|e| io_error(to, &e.kind().to_string()))
}

pub fn read_file_text(path: &str) -> Result<String, SongError> {
    fs::read_to_string(path).map_err(|e| {
        if e.kind() == std::io::ErrorKind::InvalidData {
            problem(path, "", "the file is not UTF-8 text")
        } else {
            problem(path, "", &format!("cannot read the file ({})", e.kind()))
        }
    })
}

fn line_of(text: &str, at: usize) -> u64 {
    let b = text.as_bytes();
    let mut line = 1u64;
    for i in 0..at.min(b.len()) {
        if b[i] == b'\n' {
            line += 1;
        }
    }
    line
}

/// Decodes JSON and reports a failure with the file, line and field.
pub fn decode_json<T: DeserializeOwned>(path: &str, text: &str) -> Result<T, SongError> {
    serde_json::from_str(text).map_err(|e| {
        let line = e.line() as u64;
        let _ = line_of(text, 0);
        SongError {
            problems: vec![Problem {
                file: path.to_string(),
                line: if line > 0 { line } else { line_of(text, e.column()) },
                field: String::new(),
                what: format!("bad JSON: {e}"),
            }],
        }
    })
}

pub fn read_json<T: DeserializeOwned>(path: &str) -> Result<T, SongError> {
    let text = read_file_text(path)?;
    decode_json(path, &text)
}

/// Writes readable JSON atomically: objects without nested objects stay on one line.
pub fn write_json<T: Serialize>(path: &str, value: &T) -> Result<(), SongError> {
    let compact = serde_json::to_string(value).map_err(|e| problem(path, "", &e.to_string()))?;
    atomic_write_text(path, &pretty_json(&compact))
}

pub fn song_path(dir: &str) -> String {
    PathBuf::from(dir)
        .join("song.json")
        .to_string_lossy()
        .into_owned()
}
