//! Mixer state, held values, proposals and their files. Pure except load/save.

use std::collections::HashMap;
use std::fs;
use std::io::{self, Write};
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::controls::{controls, find_control, Control, Scope};

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Entry {
    pub value: f32,
    pub held: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub suggested: Option<f32>,
}

/// `mixer.json`. Keys are `Spec.key`; lanes are keyed by lane id.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct MixerState {
    pub master: HashMap<String, Entry>,
    pub lanes: HashMap<String, HashMap<String, Entry>>,
}

/// `proposals.json`: values the agent asks for.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Proposals {
    pub master: HashMap<String, f32>,
    pub lanes: HashMap<String, HashMap<String, f32>>,
}

fn default_strip(scope: Scope) -> HashMap<String, Entry> {
    let mut m = HashMap::new();
    for s in controls() {
        if s.scope == scope {
            m.insert(
                s.key.clone(),
                Entry {
                    value: s.default,
                    held: false,
                    suggested: None,
                },
            );
        }
    }
    m
}

pub fn default_state<S: AsRef<str>>(lane_ids: &[S]) -> MixerState {
    let mut lanes = HashMap::new();
    for id in lane_ids {
        lanes.insert(id.as_ref().to_string(), default_strip(Scope::Lane));
    }
    MixerState {
        master: default_strip(Scope::Master),
        lanes,
    }
}

pub fn no_proposals() -> Proposals {
    Proposals {
        master: HashMap::new(),
        lanes: HashMap::new(),
    }
}

impl MixerState {
    /// The entry of a control. `lane` is ignored for master controls. Missing entries are defaults.
    pub fn entry(&self, lane: &str, control: Control) -> Entry {
        let spec = control.spec();
        let fallback = Entry {
            value: spec.default,
            held: false,
            suggested: None,
        };
        if spec.scope == Scope::Master {
            return self.master.get(&spec.key).copied().unwrap_or(fallback);
        }
        if let Some(strip) = self.lanes.get(lane) {
            return strip.get(&spec.key).copied().unwrap_or(fallback);
        }
        fallback
    }

    pub fn value(&self, lane: &str, control: Control) -> f32 {
        control.spec().clamp(self.entry(lane, control).value)
    }

    fn put(&mut self, lane: &str, control: Control, e: Entry) {
        let spec = control.spec();
        if spec.scope == Scope::Master {
            self.master.insert(spec.key.clone(), e);
        } else {
            let mut strip = self
                .lanes
                .get(lane)
                .cloned()
                .unwrap_or_else(|| default_strip(Scope::Lane));
            strip.insert(spec.key.clone(), e);
            self.lanes.insert(lane.to_string(), strip);
        }
    }

    /// A person's touch: the value becomes held.
    pub fn set_by_hand(&mut self, lane: &str, control: Control, value: f32) {
        let v = control.spec().clamp(value);
        self.put(
            lane,
            control,
            Entry {
                value: v,
                held: true,
                suggested: None,
            },
        );
    }

    /// Double-click: not held any more, back to the song's default.
    pub fn release(&mut self, song_defaults: &MixerState, lane: &str, control: Control) {
        let v = song_defaults.value(lane, control);
        self.put(
            lane,
            control,
            Entry {
                value: v,
                held: false,
                suggested: None,
            },
        );
    }

    /// Click on the hollow handle. A person did it, so the value is held. No-op without a suggestion.
    pub fn accept(&mut self, lane: &str, control: Control) {
        let e = self.entry(lane, control);
        if let Some(v) = e.suggested {
            self.set_by_hand(lane, control, v);
        }
    }
}

fn apply_proposal(s: &mut MixerState, lane: &str, control: Control, proposed: f32) {
    if !proposed.is_finite() {
        return;
    }
    let v = control.spec().clamp(proposed);
    let e = s.entry(lane, control);
    if e.held {
        let suggested = if v == e.value { None } else { Some(v) };
        s.put(
            lane,
            control,
            Entry {
                value: e.value,
                held: true,
                suggested,
            },
        );
    } else {
        s.put(
            lane,
            control,
            Entry {
                value: v,
                held: false,
                suggested: None,
            },
        );
    }
}

/// The one way an agent changes the mixer. A held value never changes; a proposal for it
/// becomes `suggested`. Unknown keys and non-finite numbers are ignored.
pub fn merge(current: &MixerState, proposals: &Proposals) -> MixerState {
    let mut out = current.clone();
    for key in proposals.master.keys() {
        if let Some(c) = find_control(Scope::Master, key) {
            if let Some(&v) = proposals.master.get(key) {
                apply_proposal(&mut out, "", c, v);
            }
        }
    }
    for lane in proposals.lanes.keys() {
        if let Some(strip) = proposals.lanes.get(lane) {
            for key in strip.keys() {
                if let Some(c) = find_control(Scope::Lane, key) {
                    if let Some(&v) = strip.get(key) {
                        apply_proposal(&mut out, lane, c, v);
                    }
                }
            }
        }
    }
    out
}

pub fn parse_state(text: &str) -> Result<MixerState, serde_json::Error> {
    serde_json::from_str(text)
}

pub fn parse_proposals(text: &str) -> Result<Proposals, serde_json::Error> {
    serde_json::from_str(text)
}

fn atomic_write(path: &str, bytes: &[u8]) -> io::Result<()> {
    let dir = Path::new(path)
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_default();
    if !dir.as_os_str().is_empty() {
        fs::create_dir_all(&dir)?;
    }
    let tmp = format!("{path}.tmp");
    {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
    }
    fs::rename(&tmp, path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        e
    })?;
    Ok(())
}

pub fn load_state(path: &str) -> Result<MixerState, Box<dyn std::error::Error>> {
    let text = fs::read_to_string(path)?;
    Ok(parse_state(&text)?)
}

/// Temp file plus rename.
pub fn save_state(path: &str, state: &MixerState) -> io::Result<()> {
    let text = serde_json::to_string(state).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    atomic_write(path, text.as_bytes())
}

pub fn load_proposals(path: &str) -> Result<Proposals, Box<dyn std::error::Error>> {
    let text = fs::read_to_string(path)?;
    Ok(parse_proposals(&text)?)
}

pub fn save_proposals(path: &str, proposals: &Proposals) -> io::Result<()> {
    let text =
        serde_json::to_string(proposals).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    atomic_write(path, text.as_bytes())
}
