/// One recorded MIDI controller curve in note-local seconds (0.0 at note onset).
/// When `repeated` is true, `times` and `values` store a single pattern cycle (in beats)
/// and the note-local timeline across clip repetitions is evaluated on demand without
/// materializing duplicated repeat points.
#[derive(Clone, Debug)]
pub struct ControlLane {
    pub name: String,
    pub cc: Option<u64>,
    pub times: Vec<f64>,
    pub values: Vec<f64>,
    pub repeated: bool,
    pub onset_beat: f64,
    pub rep0_start: f64,
    pub pat_beats: f64,
    pub spb: f64,
    pub onset_val: f64,
    pub first_flat: u64,
    pub interior_count: u64,
    pub has_end: bool,
    pub end_t: f64,
    pub end_val: f64,
}

impl Default for ControlLane {
    fn default() -> Self {
        Self {
            name: String::new(),
            cc: None,
            times: Vec::new(),
            values: Vec::new(),
            repeated: false,
            onset_beat: 0.0,
            rep0_start: 0.0,
            pat_beats: 0.0,
            spb: 0.0,
            onset_val: 0.0,
            first_flat: 0,
            interior_count: 0,
            has_end: false,
            end_t: 0.0,
            end_val: 0.0,
        }
    }
}

impl ControlLane {
    /// Number of virtual breakpoints in this controller lane.
    pub fn point_count(&self) -> u64 {
        if !self.repeated {
            self.times.len() as u64
        } else if self.times.is_empty() {
            0
        } else {
            1 + self.interior_count + if self.has_end { 1 } else { 0 }
        }
    }

    /// Returns `(time_s, value)` of virtual breakpoint `idx` (in `0..c.point_count()`).
    pub fn point_at(&self, idx: u64) -> (f64, f64) {
        if !self.repeated {
            return (self.times[idx as usize], self.values[idx as usize]);
        }
        if idx == 0 {
            return (0.0, self.onset_val);
        }
        if idx <= self.interior_count {
            let p = self.times.len() as u64;
            let flat = self.first_flat + (idx - 1);
            let rep = flat / p;
            let j = (flat % p) as usize;
            let song_b = self.rep0_start + rep as f64 * self.pat_beats + self.times[j];
            return ((song_b - self.onset_beat) * self.spb, self.values[j]);
        }
        (self.end_t, self.end_val)
    }

    /// Piecewise-linear value of this controller at `t_s` seconds from note onset.
    pub fn at(&self, t_s: f64) -> f64 {
        let n = self.point_count();
        if n == 0 {
            return 0.0;
        }
        let (t0, v0) = self.point_at(0);
        if t_s <= t0 {
            return v0;
        }
        let (tn, vn) = self.point_at(n - 1);
        if t_s >= tn {
            return vn;
        }
        let mut lo = 0u64;
        let mut hi = n - 1;
        while lo + 1 < hi {
            let mid = (lo + hi) / 2;
            if self.point_at(mid).0 <= t_s {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        let (t_lo, v_lo) = self.point_at(lo);
        let (t_hi, v_hi) = self.point_at(hi);
        let dt = t_hi - t_lo;
        if dt <= 0.0000001 {
            return v_hi;
        }
        let f = (t_s - t_lo) / dt;
        v_lo + (v_hi - v_lo) * f
    }
}

/// Monotonic sequential cursor for `ControlLane`.
#[derive(Clone, Copy, Debug, Default)]
pub struct ControlCursor {
    pub idx: u64,
    pub n: u64,
    pub t0: f64,
    pub v0: f64,
    pub t1: f64,
    pub v1: f64,
}

impl ControlCursor {
    pub fn new(c: &ControlLane) -> ControlCursor {
        let n = c.point_count();
        if n == 0 {
            return ControlCursor::default();
        }
        let (t0, v0) = c.point_at(0);
        if n == 1 {
            return ControlCursor {
                idx: 0,
                n: 1,
                t0,
                v0,
                t1: t0,
                v1: v0,
            };
        }
        let (t1, v1) = c.point_at(1);
        ControlCursor {
            idx: 0,
            n,
            t0,
            v0,
            t1,
            v1,
        }
    }

    /// Samples `c` at `t_s` seconds, advancing the cursor monotonically in O(1) amortized time.
    pub fn sample(&mut self, c: &ControlLane, t_s: f64) -> f64 {
        if self.n == 0 {
            return 0.0;
        }
        if self.n == 1 {
            return self.v0;
        }
        if self.idx == 0 && t_s <= self.t0 {
            return self.v0;
        }
        if t_s < self.t0 {
            return c.at(t_s);
        }
        while t_s >= self.t1 {
            if self.idx + 2 >= self.n {
                return self.v1;
            }
            self.idx += 1;
            self.t0 = self.t1;
            self.v0 = self.v1;
            let (nt, nv) = c.point_at(self.idx + 1);
            self.t1 = nt;
            self.v1 = nv;
        }
        let dt = self.t1 - self.t0;
        if dt <= 0.0000001 {
            return self.v1;
        }
        let f = (t_s - self.t0) / dt;
        self.v0 + (self.v1 - self.v0) * f
    }
}

/// What an instrument gets for one note. It knows nothing of the rest of the song, so its
/// sound depends only on these values.
#[derive(Clone, Debug)]
pub struct Trigger {
    pub sound: String,
    /// Seconds until the note is released. The tail may be longer.
    pub gate: f64,
    /// One frequency per note of a chord; empty for drums without a pitch.
    pub hz: Vec<f64>,
    /// The frequency a glide starts from, or 0.
    pub from_hz: f64,
    /// Linear gain of the note's `level`.
    pub gain: f64,
    pub vowel: String,
    pub seed: u64,
    /// Seconds per beat, for sounds that move with the tempo.
    pub beat: f64,
    /// Recorded MIDI controllers overlapping this note, in note-local seconds.
    pub controls: Vec<ControlLane>,
    /// Optional hard cap on frames the caller will keep (`0` = uncapped).
    pub max_frames: u64,
}

impl Trigger {
    pub fn frequency(&self, fallback: f64) -> f64 {
        if self.hz.is_empty() {
            fallback
        } else {
            self.hz[0]
        }
    }

    /// Value of a named controller ("mod", "cutoff", "pitch_bend", ...) at `at_s` seconds from onset.
    pub fn control(&self, name: &str, at_s: f64) -> Option<f64> {
        for c in &self.controls {
            if c.name == name {
                return Some(c.at(at_s));
            }
        }
        None
    }

    /// Value of MIDI CC `num` (0..127) at `at_s` seconds from onset.
    pub fn cc(&self, num: u64, at_s: f64) -> Option<f64> {
        for c in &self.controls {
            if c.cc == Some(num) {
                return Some(c.at(at_s));
            }
        }
        None
    }

    /// Recorded pitch bend (-1..1) at `at_s` seconds from onset, or 0 when none was recorded.
    pub fn pitch_bend(&self, at_s: f64) -> f64 {
        self.control("pitch_bend", at_s).unwrap_or(0.0)
    }
}

/// Interleaved stereo being written by one note. Index 0 is the note's onset.
#[derive(Clone, Debug, Default)]
pub struct Sound {
    pub samples: Vec<f32>,
    /// What the instrument recorded with `trace`.
    pub traces: Vec<Trace>,
}

impl Sound {
    /// Silence of the given length in seconds.
    pub fn new(seconds: f64) -> Sound {
        let n = (seconds.max(0.0) * 48000.0).round() as u64;
        Sound {
            samples: vec![0.0; (n * 2) as usize],
            traces: Vec::new(),
        }
    }

    /// Silence of the given length in seconds, capped to `max_frames` when `max_frames > 0`.
    pub fn new_capped(seconds: f64, max_frames: u64) -> Sound {
        let n = (seconds.max(0.0) * 48000.0).round() as u64;
        let capped = if max_frames > 0 { n.min(max_frames) } else { n };
        Sound {
            samples: vec![0.0; (capped * 2) as usize],
            traces: Vec::new(),
        }
    }

    pub fn frames(&self) -> u64 {
        (self.samples.len() / 2) as u64
    }

    pub fn set(&mut self, i: u64, left: f64, right: f64) {
        let i = i as usize;
        self.samples[i * 2] = left as f32;
        self.samples[i * 2 + 1] = right as f32;
    }

    /// Records `value` of a parameter at sample `i`, for the picture.
    pub fn trace(&mut self, name: &str, unit: &str, i: u64, value: f64) {
        if i % 48 == 0 || i + 1 == self.frames() {
            self.record(name, unit, None, i, value);
        }
    }

    /// `trace` for one note of a chord, counted from 0 as in `t.hz`.
    pub fn trace_note(&mut self, chord_note: u64, name: &str, unit: &str, i: u64, value: f64) {
        if i % 48 == 0 || i + 1 == self.frames() {
            self.record(name, unit, Some(chord_note), i, value);
        }
    }

    fn record(&mut self, name: &str, unit: &str, chord_note: Option<u64>, i: u64, value: f64) {
        let mut at = 0usize;
        while at < self.traces.len()
            && !(self.traces[at].name == name && self.traces[at].chord_note == chord_note)
        {
            at += 1;
        }
        if at == self.traces.len() {
            let room = (self.frames() / 48 + 2) as usize;
            self.traces.push(Trace {
                name: name.to_string(),
                unit: unit.to_string(),
                chord_note,
                frames: Vec::with_capacity(room),
                values: Vec::with_capacity(room),
            });
        }
        self.traces[at].frames.push(i as u32);
        self.traces[at].values.push(value as f32);
    }
}

/// A recorded parameter is sampled every this many frames (1 ms), and at the last frame.
pub const TRACE_EVERY: u64 = 48;

/// The samples of one parameter of one note.
#[derive(Clone, Debug)]
pub struct Trace {
    pub name: String,
    pub unit: String,
    pub chord_note: Option<u64>,
    pub frames: Vec<u32>,
    pub values: Vec<f32>,
}

/// Which instrument makes a sound, and where its code is.
#[derive(Clone, Debug)]
pub struct SoundInfo {
    pub sound: String,
    /// Path inside the song folder, such as "instruments/kick.rs".
    pub file: String,
    /// The function in that file.
    pub symbol: String,
    /// A mono sound is cut off when the next note of its lane starts.
    pub mono: bool,
}

/// The instruments of a song.
pub trait Kit: Send + Sync {
    fn sounds(&self) -> Vec<SoundInfo>;
    /// Renders one note as interleaved stereo.
    fn play(&self, t: Trigger) -> Sound;
}
