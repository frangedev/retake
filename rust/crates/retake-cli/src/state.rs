//! Claim, check, mixer, and frozen-file state under a song folder.

use std::collections::HashMap;
use std::fs;
use std::path::Path;

use retake_mixer::MixerState;
use retake_song::{file_exists, read_file_text, read_json};
use serde::{Deserialize, Serialize};

use crate::text::{one_line, stop, Stop};

/// .retake/claim.json: what was true when the mark was handed out.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Claim {
    pub mark: u64,
    pub take: u64,
    pub mixer: MixerState,
    /// Fingerprints of files the agent may not change.
    pub frozen: HashMap<String, String>,
}

/// .retake/check.json
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Checked {
    pub mark: u64,
    pub fingerprint: String,
    pub passed: bool,
    pub failures: u64,
    /// The scope of the mark at the check.
    #[serde(default)]
    pub scope: String,
}

pub fn claim_path(song: &str) -> String {
    Path::new(song)
        .join(".retake/claim.json")
        .to_string_lossy()
        .into_owned()
}

pub fn check_path(song: &str) -> String {
    Path::new(song)
        .join(".retake/check.json")
        .to_string_lossy()
        .into_owned()
}

pub fn pending_dir(song: &str) -> String {
    Path::new(song)
        .join("cache/pending")
        .to_string_lossy()
        .into_owned()
}

pub fn remove_path(path: &str) -> Result<(), Stop> {
    let p = Path::new(path);
    if !p.exists() {
        return Ok(());
    }
    if p.is_dir() {
        fs::remove_dir_all(p).map_err(|e| stop(format!("cannot clear {} ({})", path, e.kind())))?;
    } else {
        fs::remove_file(p).map_err(|e| stop(format!("cannot clear {} ({})", path, e.kind())))?;
    }
    Ok(())
}

/// The mixer as it is now. A song without mixer.json has nothing held.
pub fn mixer_now(song: &str) -> Result<MixerState, Stop> {
    let path = Path::new(song).join("mixer.json").to_string_lossy().into_owned();
    if !file_exists(&path) {
        return Ok(MixerState {
            master: HashMap::new(),
            lanes: HashMap::new(),
        });
    }
    read_json(&path).map_err(|e| stop(one_line(&e)))
}

pub fn frozen_files(song: &str) -> HashMap<String, String> {
    let mut out = HashMap::new();
    for name in ["rules.json", "instruments/band.rs"] {
        let path = Path::new(song).join(name).to_string_lossy().into_owned();
        let print = match read_file_text(&path) {
            Ok(text) => format!("{}", retake_engine::seed_of(&text)),
            Err(_) => "absent".into(),
        };
        out.insert(name.to_string(), print);
    }
    out
}

pub fn load_claim(song: &str) -> Result<Option<Claim>, Stop> {
    let path = claim_path(song);
    if !file_exists(&path) {
        return Ok(None);
    }
    read_json(&path).map(Some).map_err(|e| stop(one_line(&e)))
}

pub fn load_checked(song: &str) -> Option<Checked> {
    let path = check_path(song);
    if !file_exists(&path) {
        return None;
    }
    read_json(&path).ok()
}

pub fn drop_work(song: &str) {
    for path in [claim_path(song), check_path(song), pending_dir(song)] {
        let _ = remove_path(&path);
    }
}
