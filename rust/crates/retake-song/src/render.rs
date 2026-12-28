use serde::{Deserialize, Serialize};

use crate::error::{problem, SongError};
use crate::files::{atomic_write, read_json, write_json};
use crate::units::{Beats, Db, SAMPLE_RATE};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RenderLane {
    pub id: String,
    pub name: String,
    pub file: String,
}

/// render.json. It is written last: if it exists, the render is complete.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RenderInfo {
    pub engine_version: String,
    pub sample_rate: u64,
    pub frames: u64,
    pub lanes: Vec<RenderLane>,
}

/// One sounding note. `source` is "file:line" of the data that made it.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Event {
    pub id: String,
    pub lane: String,
    pub sound: String,
    /// "bar.beat.sixteenth" in the song.
    pub at: String,
    pub beat: Beats,
    pub start_frame: u64,
    /// Where the note is released; its tail may ring longer.
    pub end_frame: u64,
    /// MIDI number; the lowest one of a chord.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pitch: Option<f64>,
    pub level: Db,
    pub source: String,
    /// "file:line" of the instrument function that sounds it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instrument_source: Option<String>,
    /// Seconds from the start until the note's own sound has fallen 40 dB.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ring_s: Option<f64>,
    /// The frame after the last sample of the note, after a mono cut.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stop_frame: Option<u64>,
    /// The MIDI numbers of a chord in the order of song.json; empty for a single note or a drum.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pitches: Vec<f64>,
}

/// One placed pattern: a line of `arrangement` in song.json.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Clip {
    pub lane: String,
    pub pattern: String,
    pub start_frame: u64,
    pub end_frame: u64,
    pub source: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Events {
    pub events: Vec<Event>,
    #[serde(default)]
    pub clips: Vec<Clip>,
}

pub fn render_info_path(cache: &str) -> String {
    std::path::Path::new(cache)
        .join("render.json")
        .to_string_lossy()
        .into_owned()
}

pub fn events_path(cache: &str) -> String {
    std::path::Path::new(cache)
        .join("events.json")
        .to_string_lossy()
        .into_owned()
}

pub fn load_render(cache: &str) -> Result<RenderInfo, SongError> {
    read_json(&render_info_path(cache))
}

pub fn save_render(cache: &str, info: &RenderInfo) -> Result<(), SongError> {
    write_json(&render_info_path(cache), info)
}

pub fn load_events(cache: &str) -> Result<Events, SongError> {
    read_json(&events_path(cache))
}

pub fn save_events(cache: &str, events: &Events) -> Result<(), SongError> {
    write_json(&events_path(cache), events)
}

/// Writes interleaved samples as little-endian f32, atomically.
pub fn write_f32(path: &str, samples: &[f32]) -> Result<(), SongError> {
    let mut out = Vec::with_capacity(samples.len() * 4);
    for x in samples {
        out.extend_from_slice(&x.to_bits().to_le_bytes());
    }
    atomic_write(path, &out)
}

pub fn read_f32(path: &str) -> Result<Vec<f32>, SongError> {
    let data = std::fs::read(path).map_err(|e| {
        problem(path, "", &format!("cannot read the file ({})", e.kind()))
    })?;
    if data.len() % 4 != 0 {
        return Err(problem(
            path,
            "",
            "the size is not a whole number of f32 samples",
        ));
    }
    let n = data.len() / 4;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let at = i * 4;
        let bits = u32::from_le_bytes([data[at], data[at + 1], data[at + 2], data[at + 3]]);
        out.push(f32::from_bits(bits));
    }
    Ok(out)
}

#[allow(dead_code)]
fn _rate() -> u64 {
    SAMPLE_RATE
}
