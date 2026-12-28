//! Audio and MIDI settings stored under RETAKE_HOME or ~/.config/retake.

use std::env;
use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MidiMapping {
    pub cc: u64,
    #[serde(default)]
    pub channel: u64,
    #[serde(default)]
    pub lane: String,
    pub control: String,
    #[serde(default)]
    pub invert: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AudioMidiSettings {
    #[serde(default)]
    pub audio_device: String,
    #[serde(default = "default_buffer")]
    pub buffer_frames: u32,
    #[serde(default)]
    pub midi_device: String,
    #[serde(default)]
    pub midi_channel: u64,
    #[serde(default = "default_true")]
    pub midi_monitor: bool,
    #[serde(default = "default_true")]
    pub rec_click: bool,
    #[serde(default)]
    pub midi_mappings: Vec<MidiMapping>,
}

fn default_buffer() -> u32 {
    64
}
fn default_true() -> bool {
    true
}

impl Default for AudioMidiSettings {
    fn default() -> Self {
        Self {
            audio_device: String::new(),
            buffer_frames: 64,
            midi_device: String::new(),
            midi_channel: 0,
            midi_monitor: true,
            rec_click: true,
            midi_mappings: Vec::new(),
        }
    }
}

pub fn settings_path() -> Option<PathBuf> {
    if let Ok(v) = env::var("RETAKE_HOME") {
        if !v.is_empty() {
            return Some(PathBuf::from(v).join("settings.json"));
        }
    }
    let home = env::var("HOME")
        .ok()
        .or_else(|| env::var("USERPROFILE").ok())
        .filter(|s| !s.is_empty())?;
    Some(PathBuf::from(home).join(".config/retake/settings.json"))
}

pub fn load_settings() -> AudioMidiSettings {
    let Some(path) = settings_path() else {
        return AudioMidiSettings::default();
    };
    let Ok(text) = fs::read_to_string(&path) else {
        return AudioMidiSettings::default();
    };
    serde_json::from_str(&text).unwrap_or_default()
}

pub fn save_settings(cfg: &AudioMidiSettings) {
    let Some(path) = settings_path() else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(text) = serde_json::to_string_pretty(cfg) {
        let _ = fs::write(path, text);
    }
}
