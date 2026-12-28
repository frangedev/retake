//! Live MIDI monitor: prepared instrument keys when they exist, otherwise a sine fallback.

use retake_engine::PrepMeta;
use retake_song::read_f32;

const VOICES: usize = 8;
const RATE: f32 = 48000.0;

#[derive(Clone)]
pub struct PreparedBank {
    pub meta: Option<PrepMeta>,
    pub slots: Vec<Vec<f32>>,
}

impl PreparedBank {
    pub fn empty() -> Self {
        Self {
            meta: None,
            slots: vec![Vec::new(); 128],
        }
    }

    pub fn load_dir(dir: &str) -> Self {
        let mut bank = Self::empty();
        let meta_path = std::path::Path::new(dir).join("meta.json");
        if let Ok(text) = std::fs::read_to_string(&meta_path) {
            bank.meta = serde_json::from_str(&text).ok();
        }
        for midi in 0..128u64 {
            let path = std::path::Path::new(dir).join(format!("{midi}.f32"));
            if path.is_file() {
                if let Ok(samples) = read_f32(&path.to_string_lossy()) {
                    bank.slots[midi as usize] = samples;
                }
            }
        }
        bank
    }

    fn has_key(&self, midi: u8) -> bool {
        self.slots
            .get(midi as usize)
            .map(|s| s.len() >= 4)
            .unwrap_or(false)
    }
}

#[derive(Clone, Copy)]
struct Voice {
    active: bool,
    held: bool,
    note: u8,
    raw_note: u8,
    phase: f32,
    play_pos: f32,
    amp: f32,
    target: f32,
    use_prep: bool,
}

impl Voice {
    const fn idle() -> Self {
        Self {
            active: false,
            held: false,
            note: 0,
            raw_note: 0,
            phase: 0.0,
            play_pos: 0.0,
            amp: 0.0,
            target: 0.0,
            use_prep: false,
        }
    }
}

pub struct MonitorSynth {
    voices: [Voice; VOICES],
    bank: PreparedBank,
    sustain: bool,
    bend: f32,
}

impl MonitorSynth {
    pub fn new() -> Self {
        Self {
            voices: [Voice::idle(); VOICES],
            bank: PreparedBank::empty(),
            sustain: false,
            bend: 0.0,
        }
    }

    pub fn put_bank(&mut self, bank: PreparedBank) -> PreparedBank {
        std::mem::replace(&mut self.bank, bank)
    }

    pub fn set_sustain(&mut self, on: bool) {
        self.sustain = on;
        if !on {
            for v in &mut self.voices {
                if v.active && !v.held {
                    v.target = 0.0;
                }
            }
        }
    }

    pub fn set_bend(&mut self, bend: f32) {
        self.bend = bend.clamp(-1.0, 1.0);
    }

    fn slot_for(&self, midi: u8) -> u8 {
        let Some(meta) = &self.bank.meta else {
            return midi;
        };
        if meta.pitched || meta.drum_sounds.is_empty() {
            return midi;
        }
        let n = meta.drum_sounds.len() as u8;
        if n == 0 {
            midi
        } else {
            36 + (midi.saturating_sub(36) % n)
        }
    }

    pub fn note_on(&mut self, note: u8, vel: u8) {
        let slot_note = self.slot_for(note);
        let mut slot = 0usize;
        let mut oldest = 0usize;
        let mut found_idle = false;
        for (i, v) in self.voices.iter().enumerate() {
            if !v.active {
                slot = i;
                found_idle = true;
                break;
            }
            if v.amp < self.voices[oldest].amp {
                oldest = i;
            }
        }
        if !found_idle {
            slot = oldest;
        }
        let use_prep = self.bank.has_key(slot_note);
        let v = &mut self.voices[slot];
        v.active = true;
        v.held = true;
        v.note = slot_note;
        v.raw_note = note;
        v.phase = 0.0;
        v.play_pos = 0.0;
        v.use_prep = use_prep;
        v.target = (vel as f32 / 127.0) * 0.22;
        if v.amp < 0.001 {
            v.amp = 0.0;
        }
    }

    pub fn note_off(&mut self, note: u8) {
        for v in &mut self.voices {
            if v.active && v.raw_note == note {
                v.held = false;
                if !self.sustain {
                    v.target = 0.0;
                }
            }
        }
    }

    pub fn all_off(&mut self) {
        self.sustain = false;
        for v in &mut self.voices {
            v.held = false;
            v.target = 0.0;
        }
    }

    /// Adds the monitor into `out` (interleaved stereo). Does not allocate.
    pub fn mix_into(&mut self, out: &mut [f32]) {
        let frames = out.len() / 2;
        let bend_ratio = (2.0f32).powf(self.bend * 2.0 / 12.0);
        for i in 0..frames {
            let mut left = 0.0f32;
            let mut right = 0.0f32;
            for v in &mut self.voices {
                if !v.active && v.amp <= 0.0001 {
                    continue;
                }
                v.amp += (v.target - v.amp) * 0.02;
                if v.target == 0.0 && v.amp < 0.0001 {
                    v.active = false;
                    v.amp = 0.0;
                    continue;
                }
                if v.use_prep {
                    let samples = &self.bank.slots[v.note as usize];
                    let frames_in = samples.len() / 2;
                    if frames_in < 2 {
                        v.target = 0.0;
                        continue;
                    }
                    let pos = v.play_pos;
                    let i0 = pos.floor() as usize;
                    if i0 + 1 >= frames_in {
                        v.target = 0.0;
                        continue;
                    }
                    let frac = pos - i0 as f32;
                    let l = samples[i0 * 2] * (1.0 - frac) + samples[(i0 + 1) * 2] * frac;
                    let r = samples[i0 * 2 + 1] * (1.0 - frac) + samples[(i0 + 1) * 2 + 1] * frac;
                    left += l * v.amp;
                    right += r * v.amp;
                    v.play_pos += bend_ratio;
                } else {
                    let hz = 440.0 * (2.0f32).powf((v.note as f32 - 69.0) / 12.0) * bend_ratio;
                    v.phase += hz / RATE;
                    if v.phase >= 1.0 {
                        v.phase -= 1.0;
                    }
                    let s = (v.phase * std::f32::consts::TAU).sin() * v.amp;
                    left += s;
                    right += s;
                }
            }
            out[i * 2] += left;
            out[i * 2 + 1] += right;
        }
    }
}
