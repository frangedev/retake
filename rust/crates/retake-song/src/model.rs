use serde::{Deserialize, Serialize};

use crate::time::Timing;
use crate::units::{Beats, Db, Seconds};

fn default_format() -> u64 {
    1
}
fn default_times() -> u64 {
    1
}

/// song.json. Field order here is the order on disk.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Song {
    #[serde(default = "default_format")]
    pub format: u64,
    pub name: String,
    pub engine_version: String,
    pub tempo: f64,
    pub beats_per_bar: u64,
    pub sections: Vec<Section>,
    pub lanes: Vec<Lane>,
    pub patterns: Vec<Pattern>,
    pub arrangement: Vec<Placement>,
}

/// Sections follow each other from bar 1; together they are the length of the song.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Section {
    pub name: String,
    pub bars: u64,
}

/// `sounds` lists the sounds this lane may use; a note without `sound` uses the first.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lane {
    pub id: String,
    pub name: String,
    pub sounds: Vec<String>,
}

/// One breakpoint of a recorded MIDI controller lane. `beat` is in pattern-local beats
/// (0 to `bars * beats_per_bar`), `value` is 0..1 for CCs/aftertouch or -1..1 for pitch bend.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ControlPoint {
    pub beat: f64,
    pub value: f64,
}

/// One recorded MIDI controller curve on a pattern (CC, pitch bend, or aftertouch).
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Controller {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cc: Option<u64>,
    pub points: Vec<ControlPoint>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pattern {
    pub name: String,
    pub lane: String,
    pub bars: u64,
    /// Delay of every second sixteenth, as a part of a sixteenth (0 to 0.5).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub swing: Option<f64>,
    pub notes: Vec<Note>,
    /// Recorded MIDI controllers (CC, pitch bend, aftertouch) over this pattern.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub controllers: Vec<Controller>,
}

/// One hit, note or chord. `at` is a position inside the pattern; `len` is in sixteenths.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Note {
    pub at: String,
    pub len: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sound: Option<String>,
    /// "F1", "C#4", or several for a chord: "F3 Ab3 C4".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pitch: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<Db>,
    /// The pitch a glide starts from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    /// The vowel of a voice note: "a", "e", "i", "o" or "u".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vowel: Option<String>,
    /// Moves the start by a part of a sixteenth (-0.5 to 0.5), for off-grid hits.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shift: Option<f64>,
    /// The person edited this note: an agent may not change it (locked).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hand: Option<bool>,
    /// The note makes no sound. A deleted note stays known and locked this way.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub off: Option<bool>,
}

/// Puts a pattern at song bar `bar` (from 1), repeated `times` times back to back. A trimmed
/// clip has `bars`, its length, in place of `times`. `skip` leaves out bars of the pattern at
/// the start. The pattern repeats until the clip ends.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Placement {
    pub pattern: String,
    pub bar: u64,
    #[serde(default = "default_times")]
    pub times: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skip: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bars: Option<u64>,
}

impl Song {
    pub fn timing(&self) -> Timing {
        Timing {
            tempo: self.tempo,
            beats_per_bar: self.beats_per_bar,
        }
    }

    pub fn bars(&self) -> u64 {
        self.sections.iter().map(|x| x.bars).sum()
    }

    pub fn length_beats(&self) -> Beats {
        Beats {
            beats: (self.bars() * self.beats_per_bar) as f64,
        }
    }

    pub fn length(&self) -> Seconds {
        self.timing().seconds(self.length_beats())
    }

    pub fn lane_index(&self, id: &str) -> Option<u64> {
        self.lanes.iter().position(|l| l.id == id).map(|i| i as u64)
    }

    pub fn pattern_index(&self, name: &str) -> Option<u64> {
        self.patterns
            .iter()
            .position(|p| p.name == name)
            .map(|i| i as u64)
    }

    /// The section that holds this time, or "" outside the song.
    pub fn section_at(&self, t: Seconds) -> String {
        let beat = self.timing().beats(t).beats;
        let mut start = 0u64;
        for x in &self.sections {
            let end = start + x.bars * self.beats_per_bar;
            if beat >= start as f64 && beat < end as f64 {
                return x.name.clone();
            }
            start = end;
        }
        String::new()
    }
}

/// MIDI number of "C4" (60), "F#1", "Bb3".
pub fn parse_pitch(text: &str) -> Option<f64> {
    let b = text.as_bytes();
    if b.len() < 2 || b.len() > 4 {
        return None;
    }
    let mut base: i64 = match b[0] {
        b'C' => 0,
        b'D' => 2,
        b'E' => 4,
        b'F' => 5,
        b'G' => 7,
        b'A' => 9,
        b'B' => 11,
        _ => return None,
    };
    let mut i = 1usize;
    if b[1] == b'#' {
        base += 1;
        i = 2;
    } else if b[1] == b'b' {
        base -= 1;
        i = 2;
    }
    if i + 1 != b.len() || b[i] < b'0' || b[i] > b'8' {
        return None;
    }
    let octave = (b[i] - b'0') as i64;
    Some((base + (octave + 1) * 12) as f64)
}

/// Frequency in Hz of a MIDI number (69 = 440 Hz).
pub fn pitch_hz(midi: f64) -> f64 {
    440.0 * 2f64.powf((midi - 69.0) / 12.0)
}

/// Pitch text for a MIDI note number, clamped to C0..B8 (12..119) so `parse_pitch` accepts it.
pub fn format_pitch(midi: u64, flats: bool) -> String {
    let m = midi.clamp(12, 119);
    let names_sharp = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
    let names_flat = ["C", "Db", "D", "Eb", "E", "F", "Gb", "G", "Ab", "A", "Bb", "B"];
    let oct = m / 12 - 1;
    let pc = (m % 12) as usize;
    let name = if flats { names_flat[pc] } else { names_sharp[pc] };
    format!("{name}{oct}")
}

/// Human-readable name for a MIDI Control Change number.
pub fn controller_name(cc: u64) -> String {
    match cc {
        1 => "mod".into(),
        2 => "breath".into(),
        7 => "volume".into(),
        10 => "pan".into(),
        11 => "expression".into(),
        64 => "sustain".into(),
        71 => "resonance".into(),
        74 => "cutoff".into(),
        _ => format!("cc{cc}"),
    }
}

pub fn note_copy(n: &Note) -> Note {
    n.clone()
}

pub fn controller_copy(c: &Controller) -> Controller {
    c.clone()
}

pub fn pattern_copy(p: &Pattern) -> Pattern {
    p.clone()
}

fn db_of(x: Option<Db>) -> Option<f64> {
    x.map(|d| d.db)
}

pub fn same_note(a: &Note, b: &Note) -> bool {
    a.at == b.at
        && a.len == b.len
        && a.sound == b.sound
        && a.pitch == b.pitch
        && db_of(a.level) == db_of(b.level)
        && a.from == b.from
        && a.vowel == b.vowel
        && a.shift == b.shift
        && a.hand == b.hand
        && a.off == b.off
}

pub fn same_section(a: &Section, b: &Section) -> bool {
    a.name == b.name && a.bars == b.bars
}

pub fn same_sections(a: &[Section], b: &[Section]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| same_section(x, y))
}

pub fn same_lane(a: &Lane, b: &Lane) -> bool {
    a.id == b.id && a.name == b.name && a.sounds == b.sounds
}

pub fn same_lanes(a: &[Lane], b: &[Lane]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| same_lane(x, y))
}

pub fn same_controller(a: &Controller, b: &Controller) -> bool {
    a.name == b.name
        && a.cc == b.cc
        && a.points.len() == b.points.len()
        && a.points
            .iter()
            .zip(&b.points)
            .all(|(x, y)| x.beat == y.beat && x.value == y.value)
}

pub fn same_pattern(a: &Pattern, b: &Pattern) -> bool {
    a.name == b.name
        && a.lane == b.lane
        && a.bars == b.bars
        && a.swing == b.swing
        && a.notes.len() == b.notes.len()
        && a.controllers.len() == b.controllers.len()
        && a.notes.iter().zip(&b.notes).all(|(x, y)| same_note(x, y))
        && a.controllers
            .iter()
            .zip(&b.controllers)
            .all(|(x, y)| same_controller(x, y))
}

pub fn same_placement(a: &Placement, b: &Placement) -> bool {
    a.pattern == b.pattern && a.bar == b.bar && a.times == b.times && a.skip == b.skip && a.bars == b.bars
}

/// Piecewise-linear value of a controller at pattern-local `beat`.
pub fn sample_controller(c: &Controller, beat: f64) -> Option<f64> {
    let n = c.points.len();
    if n == 0 {
        return None;
    }
    if beat <= c.points[0].beat {
        return Some(c.points[0].value);
    }
    if beat >= c.points[n - 1].beat {
        return Some(c.points[n - 1].value);
    }
    let mut lo = 0usize;
    let mut hi = n - 1;
    while lo + 1 < hi {
        let mid = (lo + hi) / 2;
        if c.points[mid].beat <= beat {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let a = c.points[lo];
    let b = c.points[hi];
    let dt = b.beat - a.beat;
    if dt <= 0.0000001 {
        return Some(b.value);
    }
    let f = (beat - a.beat) / dt;
    Some(a.value + (b.value - a.value) * f)
}
