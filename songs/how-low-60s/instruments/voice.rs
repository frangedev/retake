#![allow(unused_mut, unused_variables, unused_assignments, dead_code, non_snake_case, unused_parens, unused_imports)]
use crate::synth::*;
use crate::bass::hz_midi;
use retake_engine::{Sound, Trigger};

/// Loudness of the lane: a note at 0 dB plays at this factor.
pub(crate) const VOICE_GAIN: f32 = 1.05;

/// Loudness of breath and friction in the consonants. Higher is clearer and sharper.
pub(crate) const CONSONANT: f32 = 0.7;

// A sound is a word and a style, such as `go` or `go_chop`. The words are: all, we, know, is,
// how, low, can, go. The note starts with the consonant; the vowel comes up to 0.12 s later.

/// A single centred voice leaves space for the consonants in the opening phrase.
pub fn close(t: Trigger) -> Sound {
    let mut e = start(t.clone(), t.gate as f32 + 0.12, VOICE_GAIN);
    sing(&mut e, sung(t.clone()), Take { g: 0.76, breath: 0.045, shift: 1.055, dirt: 0.49, vib: 0.16, from: slide_from(t.clone()), draw: true, ..Default::default() });
    finish(e)
}


/// The singer: one take in the middle, two quieter ones at the sides.
pub fn lead(t: Trigger) -> Sound {
    let mut e = start(t.clone(), t.gate as f32 + 0.15, VOICE_GAIN);
    let mut s = sung(t.clone());
    sing(&mut e, s.clone(), Take { g: 0.55, breath: 0.085, dirt: 0.47, shift: 1.055, from: slide_from(t.clone()), draw: true, ..Default::default() });
    sing(&mut e, s.clone(), Take { g: 0.13, breath: 0.095, shift: 1.11, tune: 0.07, late: 0.014, pan: -0.9, from: slide_from(t.clone()), ..Default::default() });
    sing(&mut e, s.clone(), Take { g: 0.13, breath: 0.095, shift: 1.01, tune: -0.07, late: 0.021, pan: 0.9, from: slide_from(t.clone()), ..Default::default() });
    // The choir enters after the consonant. Match the first vowel of each word.
    let mut vowel = if t.sound == "we" || t.sound == "is" { "i".to_string() } else if t.sound == "how" || t.sound == "can" { "a".to_string() } else { "o".to_string() };
    let mut onset: f32 = 0.0;
    for seg in s {
        if seg.ph == AO || seg.ph == IY || seg.ph == IH || seg.ph == AA || seg.ph == AE || seg.ph == OA {
            onset = seg.t;
            break;
        }
    }
    let mut note = Trigger { vowel, gate: t.gate - onset as f64, ..t.clone() };
    let mut choir = retake_instruments::choirx::play(note.clone(), retake_instruments::choirx::Patch {
        attack: 0.115, release: 0.080, breath: 0.015, whisper: 0.0, softness: 0.58,
        vibrato_depth: 0.24, vowel_morph: 0.04, ..retake_instruments::choirx::cathedral_satb_aah()
    });
    let mut offset = at(onset);
    let mut dry = finish(e);
    for i in 0..(choir.frames()).min(dry.frames() - offset) {
        let mut weight = ss(0.0, 0.04, i as f32 / SR);
        for c in 0..2u64 {
            let mut j = (offset + i) * 2 + c;
            dry.samples[(j) as usize] = dry.samples[(j) as usize] * (1.0 - 0.09 * weight) + choir.samples[(i * 2 + c) as usize] * 0.27;
        }
    }
    dry
}


/// A second voice under or over the lead.
pub fn harm(t: Trigger) -> Sound {
    let mut e = start(t.clone(), t.gate as f32 + 0.15, VOICE_GAIN);
    sing(&mut e, sung(t.clone()), Take { g: 0.20, shift: 1.06, pan: 0.5, late: 0.010, from: slide_from(t.clone()), draw: true, ..Default::default() });
    finish(e)
}


/// Garage chops: hard-tuned, small mouth, sung an instant and cut.
pub fn chop(t: Trigger) -> Sound {
    let mut e = start(t.clone(), t.gate as f32 + 0.12, VOICE_GAIN);
    chops(&mut e, t);
    finish(e)
}

pub(crate) fn chops(e: &mut Eng, t: Trigger) {
    let mut s = sung(t.clone());
    sing(e, s.clone(), Take { g: 0.55, shift: 1.20, robot: 1.0, draw: true, ..Default::default() });
    sing(e, s.clone(), Take { g: 0.165, shift: 1.14, tune: -12.0, robot: 1.0, ..Default::default() });
}


/// A chop that you can understand: hard-tuned, with a natural mouth, less dirt and no octave below.
pub fn clear(t: Trigger) -> Sound {
    let mut e = start(t.clone(), t.gate as f32 + 0.12, VOICE_GAIN);
    sing(&mut e, sung(t.clone()), Take { g: 0.60, shift: 1.08, robot: 1.0, dirt: 0.35, breath: 0.03, draw: true, ..Default::default() });
    finish(e)
}


/// A chop on a tape machine that stops: it slows down to nothing.
pub fn stop(t: Trigger) -> Sound {
    let mut e = start(t.clone(), t.gate as f32 + 0.12, VOICE_GAIN);
    chops(&mut e, t);
    let mut src = e.snd.samples.clone();
    let mut n = e.snd.frames();
    for i in 0..n {
        let mut u = i as f32 / n as f32;
        let mut x = n as f32 * 0.8 * (u - 0.5 * u * u);
        let mut k = x as u64;
        let mut fr = x - k as f32;
        for c in 0..2u64 { e.snd.samples[(i * 2 + c) as usize] = (src[(k * 2 + c) as usize] * (1.0 - fr) + src[(k * 2 + 2 + c) as usize] * fr) * (1.0 - u * u * u) };
    }
    finish(e)
}


/// The low robot.
pub fn monster(t: Trigger) -> Sound {
    let mut e = start(t.clone(), t.gate as f32 + 0.12, VOICE_GAIN);
    let mut s = sung(t.clone());
    sing(&mut e, s.clone(), Take { g: 0.75, growl: 0.34, shift: 0.88, robot: 1.0, dirt: 1.0, breath: 0.08, draw: true, ..Default::default() });
    sing(&mut e, s.clone(), Take { g: 0.30, shift: 0.80, tune: -12.0, robot: 1.0, dirt: 0.8, ..Default::default() });
    finish(e)
}


/// The trap flow: dry and close, with an octave below.
pub fn flow(t: Trigger) -> Sound {
    let mut e = start(t.clone(), t.gate as f32 + 0.12, VOICE_GAIN);
    let mut s = sung(t.clone());
    sing(&mut e, s.clone(), Take { g: 0.62, shift: 1.02, vib: 0.0, breath: 0.09, draw: true, ..Default::default() });
    sing(&mut e, s.clone(), Take { g: 0.24, shift: 0.92, tune: -12.0, vib: 0.0, ..Default::default() });
    finish(e)
}


/// The lead backwards. It grows into the word that follows.
pub fn reverse(t: Trigger) -> Sound {
    let mut e = start(t.clone(), t.gate as f32, VOICE_GAIN);
    sing(&mut e, sung(t.clone()), Take { g: 0.40, shift: 1.12, draw: true, ..Default::default() });
    let mut src = e.snd.samples.clone();
    let mut n = e.snd.frames();
    for i in 0..n {
        let mut u = i as f32 / n as f32;
        for c in 0..2u64 { e.snd.samples[(i * 2 + c) as usize] = src[((n - 1 - i) * 2 + c) as usize] * u * u };
    }
    finish(e)
}


pub(crate) fn slide_from(t: Trigger) -> f32 { if t.from_hz > 0.0 { hz_midi(t.from_hz) } else { 0.0 } }


/// The phonemes of the word in the name of the sound, at the pitch of the note.
pub(crate) fn sung(t: Trigger) -> Vec<Seg> {
    let mut s: Vec<Seg> = Vec::new();
    let mut m = hz_midi(t.frequency(261.63));
    let mut w = t.sound.split('_').next().unwrap_or("").to_string();
    let mut d = t.gate as f32;
    if w == "all" { word(&mut s, d, m, &[], &[AO], &[L]) }
    else if w == "we" { word(&mut s, d, m, &[WW], &[IY], &[]) }
    else if w == "know" { word(&mut s, d, m, &[N], &[OA, OB], &[]) }
    else if w == "is" { word(&mut s, d, m, &[], &[IH], &[Z]) }
    else if w == "how" { word(&mut s, d, m, &[HH], &[AA, UH], &[]) }
    else if w == "low" { word(&mut s, d, m, &[L], &[OA, OB], &[]) }
    else if w == "can" { word(&mut s, d, m, &[KC, KR], &[AE], &[N]) }
    else { word(&mut s, d, m, &[GC, GR], &[OA, OB], &[]) }
    s
}


/// Formants in Hz, then levels of voicing, breath and friction, and the friction's pitch.
#[derive(Clone, Copy, Debug)]
pub struct Phone {
    pub f1: f32,
    pub f2: f32,
    pub f3: f32,
    pub av: f32,
    pub ah: f32,
    pub af: f32,
    pub ff: f32,
    pub len: f32,
    pub b1: f32,
}
impl Default for Phone {
    fn default() -> Self {
        Self {
            f1: 0.0,
            f2: 0.0,
            f3: 0.0,
            av: 1.0,
            ah: 0.0,
            af: 0.0,
            ff: 4000.0,
            len: 0.07,
            b1: 70.0,
        }
    }
}


pub const AO: u64 = 0;
pub const L: u64 = 1;
pub const WW: u64 = 2;
pub const IY: u64 = 3;
pub const N: u64 = 4;
pub const OA: u64 = 5;
pub const OB: u64 = 6;
pub const IH: u64 = 7;
pub const Z: u64 = 8;
pub const HH: u64 = 9;
pub const AA: u64 = 10;
pub const UH: u64 = 11;
pub const KC: u64 = 12;
pub const KR: u64 = 13;
pub const AE: u64 = 14;
pub const GC: u64 = 15;
pub const GR: u64 = 16;
pub const REST: u64 = 17;

pub(crate) const PH: [Phone; 18] = [
    Phone { f1: 590.0, f2: 880.0, f3: 2540.0, av: 1.0, ah: 0.0, af: 0.0, ff: 4000.0, len: 0.07, b1: 70.0 },
    Phone { f1: 375.0, f2: 1280.0, f3: 2690.0, av: 0.40, len: 0.083, ah: 0.0, af: 0.0, ff: 4000.0, b1: 70.0 },
    Phone { f1: 290.0, f2: 640.0, f3: 2250.0, av: 0.52, len: 0.070, ah: 0.0, af: 0.0, ff: 4000.0, b1: 70.0 },
    Phone { f1: 300.0, f2: 2350.0, f3: 3000.0, av: 1.0, ah: 0.0, af: 0.0, ff: 4000.0, len: 0.07, b1: 70.0 },
    Phone { f1: 260.0, f2: 1500.0, f3: 2600.0, av: 0.49, len: 0.078, b1: 160.0, ah: 0.0, af: 0.0, ff: 4000.0 },
    Phone { f1: 585.0, f2: 985.0, f3: 2500.0, av: 1.0, ah: 0.0, af: 0.0, ff: 4000.0, len: 0.07, b1: 70.0 },
    Phone { f1: 325.0, f2: 700.0, f3: 2400.0, av: 0.9, ah: 0.0, af: 0.0, ff: 4000.0, len: 0.07, b1: 70.0 },
    Phone { f1: 410.0, f2: 2050.0, f3: 2650.0, av: 1.0, ah: 0.0, af: 0.0, ff: 4000.0, len: 0.07, b1: 70.0 },
    Phone { f1: 280.0, f2: 1700.0, f3: 2600.0, av: 0.5, af: 0.085, ff: 4950.0, len: 0.070, ah: 0.0, b1: 70.0 },
    Phone { f1: 700.0, f2: 1250.0, f3: 2550.0, av: 0.0, ah: 0.46, len: 0.068, b1: 220.0, af: 0.0, ff: 4000.0 },
    Phone { f1: 790.0, f2: 1300.0, f3: 2550.0, av: 1.0, ah: 0.0, af: 0.0, ff: 4000.0, len: 0.07, b1: 70.0 },
    Phone { f1: 430.0, f2: 880.0, f3: 2400.0, av: 0.9, ah: 0.0, af: 0.0, ff: 4000.0, len: 0.07, b1: 70.0 },
    Phone { f1: 300.0, f2: 1900.0, f3: 2500.0, av: 0.0, len: 0.032, ah: 0.0, af: 0.0, ff: 4000.0, b1: 70.0 },
    Phone { f1: 500.0, f2: 1850.0, f3: 2500.0, av: 0.0, ah: 0.43, af: 0.48, ff: 2100.0, len: 0.041, b1: 70.0 },
    Phone { f1: 740.0, f2: 1680.0, f3: 2550.0, av: 1.0, ah: 0.0, af: 0.0, ff: 4000.0, len: 0.07, b1: 70.0 },
    Phone { f1: 230.0, f2: 1250.0, f3: 2300.0, av: 0.12, len: 0.024, b1: 150.0, ah: 0.0, af: 0.0, ff: 4000.0 },
    Phone { f1: 350.0, f2: 1740.0, f3: 2240.0, av: 0.46, ah: 0.18, af: 0.55, ff: 1610.0, len: 0.022, b1: 70.0 },
    Phone { f1: 400.0, f2: 1100.0, f3: 2500.0, av: 0.0, len: 0.05, ah: 0.0, af: 0.0, ff: 4000.0, b1: 70.0 }
];

#[derive(Clone, Copy, Debug)]
pub struct Seg {
    pub t: f32,
    pub ph: u64,
    pub m: f32,
}
impl Default for Seg {
    fn default() -> Self {
        Self {
            t: 0.0,
            ph: 0,
            m: 0.0,
        }
    }
}


/// Adds one word of `len` seconds, consonants included.
pub(crate) fn word(s: &mut Vec<Seg>, len: f32, m: f32, on: &[u64], v: &[u64], coda: &[u64]) {
    // Reserve at least half the gate for the vowel, even in a rapid chop.
    let mut edges: f32 = 0.0;
    for p in on.iter().copied() { edges += PH[(p) as usize].len };
    for p in coda.iter().copied() { edges += PH[(p) as usize].len };
    let mut scale = (1.0f32).min(len * 0.48 / (edges).max(0.001f32));
    let mut x: f32 = 0.0;
    for p in on.iter().copied() {
        s.push(Seg { t: x, ph: p, m, ..Default::default() });
        x += PH[(p) as usize].len * scale;
    }
    let mut nucleus = len - edges * scale;
    s.push(Seg { t: x, ph: v[(0) as usize], m, ..Default::default() });
    x += nucleus;
    if v.len() as u64 > 1 {
        let mut glide = (0.26f32).min(nucleus * (if v[(0) as usize] == AA { 0.51f32 } else { 0.39f32 }));
        s.push(Seg { t: x - glide, ph: v[(1) as usize], m, ..Default::default() })
    }
    for p in coda.iter().copied() {
        s.push(Seg { t: x, ph: p, m, ..Default::default() });
        x += PH[(p) as usize].len * scale;
    }
    s.push(Seg { t: len, ph: REST, m, ..Default::default() });
}


#[derive(Clone, Copy, Debug)]
pub struct Take {
    pub shift: f32,
    pub tune: f32,
    pub late: f32,
    pub pan: f32,
    pub g: f32,
    pub breath: f32,
    pub from: f32,
    pub draw: bool,
    pub dirt: f32,
    pub vib: f32,
    pub robot: f32,
    pub growl: f32,
}
impl Default for Take {
    fn default() -> Self {
        Self {
            shift: 1.0,
            tune: 0.0,
            late: 0.0,
            pan: 0.0,
            g: 0.5,
            breath: 0.05,
            from: 0.0,
            draw: false,
            dirt: 0.55,
            vib: 0.25,
            robot: 0.0,
            growl: 0.0,
        }
    }
}


// A parallel tract keeps the upper vowels audible when a harmonic lines up with F1.
#[derive(Clone, Copy, Debug)]
pub struct Mode {
    pub filter: Svf,
    pub g: f32,
    pub damping: f32,
    pub gain: f32,
}
impl Default for Mode {
    fn default() -> Self {
        Self {
            filter: Svf::default(),
            g: 0.1,
            damping: 0.2,
            gain: 0.0,
        }
    }
}

impl Mode {
    pub(crate) fn set(&mut self, hz: f32, width: f32, weight: f32) {
        let mut r = self;
    r.g = svg(hz);
    r.damping = width / hz;
    r.gain = weight * r.damping;
}
}

impl Mode {
    #[inline]
    pub(crate) fn tick(&mut self, source: f32) -> f32 {
        let mut r = self;
    r.filter.tick(source, r.g, r.damping);
    r.filter.bp * r.gain
}
}


// Derivative of a smooth opening followed by a much quicker return to closure.
pub(crate) fn pulse_flow(p: f32, open: f32, close: f32) -> f32 {
    if p < open { return 0.42 * (0.5f32 * TAU * p / open).sin() }
    if p < open + close { return -0.42 * open / close * (0.5f32 * TAU * (p - open) / close).sin() }
    0.0
}


pub(crate) fn sing(e: &mut Eng, s: Vec<Seg>, k: Take) {
    if s.len() as u64 == 0 { return }
    let mut i0 = at(k.late);
    let mut n = at(s[(s.len() as u64 - 1) as usize].t + 0.12);
    let mut out: Vec<f32> = vec_filled::<f32>(n, 0.0);
    let mut r: [Mode; 5] = [Mode { ..Default::default() }; 5];
    let mut length = s[(s.len() as u64 - 1) as usize].t;
    let mut phase = rnd(&mut e.seed);
    let mut speed = 5.25 + 0.38 * rnd(&mut e.seed);
    let mut depth = 1.0 - k.robot;
    let mut open: f32 = 0.47;
    let mut close: f32 = 0.17;
    let mut pressure: f32 = 0.8;
    let mut nasal: f32 = if s[(0) as usize].ph == N { 1.0 } else { 0.0 };
    let mut tongue: f32 = if s[(0) as usize].ph == L || s[(0) as usize].ph == WW { 1.0 } else { 0.0 };
    let mut actual_f1: f32 = 400.0;
    // Let the main voice articulate the word once. Doubles carry mostly vowel.
    let mut articulation: f32 = if k.late > 0.0 || k.tune < -6.0 { 0.19 } else { 1.0 };
    let mut fr = Svf { ..Default::default() };
    let mut palate = Svf { ..Default::default() };
    let mut gp = svg(3350.0);
    let mut noise = Svf { ..Default::default() };
    let mut gn = svg(6200.0);
    let mut hp = Svf { ..Default::default() };
    let mut ghp = svg(86.0);
    let mut air = Svf { ..Default::default() };
    let mut throat = Svf { ..Default::default() };
    let mut hiss = Svf { ..Default::default() };
    let mut ghiss = svg(4700.0);
    let mut tilt: f32 = 0.2;
    // Breath follows the ends of words and stays below the voiced harmonics.
    let mut breath_filter = Svf { ..Default::default() };
    let mut breath_cut = svg(2400.0);
    let mut leak: f32 = 0.0;
    let mut gair = svg(3000.0);
    let mut gf: f32 = 0.1;
    let mut f1 = PH[(s[(0) as usize].ph) as usize].f1;
    let mut f2 = PH[(s[(0) as usize].ph) as usize].f2;
    let mut f3 = PH[(s[(0) as usize].ph) as usize].f3;
    let mut b1: f32 = 80.0;
    let mut av: f32 = 0.0;
    let mut ah: f32 = 0.0;
    let mut af: f32 = 0.0;
    // With a glide the note starts on the pitch before it and leans into its own.
    let mut m = if k.from > 0.0 { k.from } else { s[(0) as usize].m };
    let mut p: f32 = 0.0;
    let mut dt: f32 = 0.003;
    let mut j: u64 = 0;
    let mut since: f32 = 0.0;
    let mut wob: f32 = 0.0;
    let mut shim: f32 = 1.0;
    let mut cycle: f32 = 1.0;
    for i in 0..n {
        let mut x = i as f32 / SR;
        while j + 1 < s.len() as u64 && s[(j + 1) as usize].t <= x {
            if s[(j + 1) as usize].m != s[(j) as usize].m || s[(j) as usize].ph == REST { since = 0.0 };
            j += 1;
        }
        let mut ph = s[(j) as usize].ph;
        let mut q = PH[(ph) as usize];
        let mut age = x - s[(j) as usize].t;
        let mut span = if j + 1 < s.len() as u64 { s[(j + 1) as usize].t - s[(j) as usize].t } else { 0.05 };
        let mut u = age / (span).max(0.0001f32);
        let mut next = PH[(if j + 1 < s.len() as u64 { s[(j + 1) as usize].ph } else { REST }) as usize];
        // Open the mouth towards the next vowel before voicing it fully.
        let mut glide = ph == L || ph == WW || ph == N;
        let mut stop = ph == KR || ph == GR;
        let mut blend = if ph == WW { ss(0.15, 1.04, u) } else if glide { ss(0.62, 1.12, u) } else if ph == HH || stop { ss(0.16, 1.02, u) } else { 0.0 };
        if i % 16 == 0 {
            let mut slow = ph == OB || ph == UH;
            let mut tau = (span * 0.28f32).clamp(0.003f32, if slow { 0.066f32 } else { 0.019f32 });
            let mut c = 1.0 - (-16.0f32 / SR / tau).exp();
            f1 += (q.f1 + blend * (next.f1 - q.f1) - f1) * c;
            f2 += (q.f2 + blend * (next.f2 - q.f2) - f2) * c;
            f3 += (q.f3 + blend * (next.f3 - q.f3) - f3) * c;
            b1 += (q.b1 - b1) * c;
            nasal += ((if ph == N { 1.0 } else { 0.0 }) - nasal) * c;
            tongue += ((if ph == L || ph == WW { 1.0 } else { 0.0 }) - tongue) * c;
            // The centre and doubles have independent vibrato, approach and release.
            m += (s[(j) as usize].m - m) * (1.0 - (-16.0f32 / SR / (0.003f32 + depth * 0.029f32)).exp());
            since += 16.0 / SR;
            wob += (rnd(&mut e.seed) * 0.28 - wob) * 0.027;
            let mut wave = (TAU * speed * x + phase + 0.34 * (TAU * 1.7f32 * x).sin()).sin();
            let mut vb = k.vib * ss(0.13, 0.39, since) * wave;
            let mut release = 1.0 - ss(0.0, (0.125f32).min(length * 0.3f32), length - x);
            let mut scoop = (0.48 + 0.22 * phase) * (-x / 0.046f32).exp();
            dt = mtof(m + k.tune + depth * (vb + wob - scoop - 0.31 * release)) / SR;
            pressure = 0.84 + depth * (0.18 * ss(0.0, 0.14, x) + 0.045 * wave - 0.32 * release);
            let mut f0 = dt * SR;
            // Less high-frequency energy at the soft edges of a syllable.
            tilt = svg(1250.0 + 1520.0 * pressure + 850.0 * k.robot);
            leak = 0.10 + depth * (0.20 * release + 0.08 * (-x / 0.055f32).exp());
            actual_f1 = (f1 * k.shift).max(f0 * 1.015f32);
            let mut shade = 1.0 - 0.68 * nasal - 0.42 * tongue;
            r[(0) as usize].set(actual_f1, b1 + 0.32 * f0, 1.0);
            r[(1) as usize].set(f2 * k.shift, 145.0 + 0.35 * f0, 0.59 * shade);
            r[(2) as usize].set(f3 * k.shift, 190.0 + 0.32 * f0, 0.39 * shade);
            r[(3) as usize].set(3510.0 * k.shift, 360.0, 0.32 * shade);
            r[(4) as usize].set(4680.0 * k.shift, 540.0, 0.18 * shade);
            gf = svg(q.ff * (k.shift).sqrt() * (1.0 - 0.14 * blend));
        }
        if k.draw {
            show(e, "pressure", "", i, pressure);
            show(e, "pitch", "Hz", i, dt * SR);
            show(e, "level", "", i, (av).max((ah).max(af)) * k.g * 1.8 * { let vel = e.vel; vel.min(1.0f32) });
            show(e, "formant 1", "Hz", i, actual_f1);
            show(e, "formant 2", "Hz", i, f2 * k.shift)
        }
        // A brief release for stops, a breath into H, and a voiced, tapered Z.
        let mut jet: f32 = if stop {
            ss(0.0, 0.002, age) * (-age / 0.009f32).exp()
        } else if ph == Z {
            ss(0.0, 0.36, u) * (1.0 - ss(0.52, 1.0, u))
        } else { 0.0 };
        let mut puff = ss(0.0, if stop { 0.16 } else { 0.43 }, u) * (1.0 - ss(0.48, 1.0, u));
        let mut voiced = q.av + blend * (next.av - q.av) * (if ph == HH { 0.58 } else { 0.82 });
        av += (voiced - av) * 0.0026;
        ah += (q.ah * CONSONANT * puff * articulation - ah) * 0.006;
        af += (q.af * CONSONANT * jet * articulation - af) * 0.012;
        p += dt;
        if p >= 1.0 {
            p -= 1.0;
            // Alternating strong and weak pulses add a subharmonic to the monster voice.
            cycle = -cycle;
            shim = 1.0 + depth * rnd(&mut e.seed) * 0.014 + cycle * k.growl;
            open = 0.46 + 0.035 * (1.0 - pressure) + 0.002 * depth * rnd(&mut e.seed);
            close = 0.148 + 0.18 * (1.05 - pressure) + k.breath * 0.37;
        }
        let mut nz = rnd(&mut e.seed);
        let mut gl = pulse_flow(p, open, close);
        breath_filter.tick(nz, breath_cut, 1.4);
        let mut aspiration = k.breath * av * leak * (0.65 - 0.35 * (TAU * p).cos());
        if k.draw { show(e, "breath", "", i, (aspiration).max((ah).max(af))) }
        throat.tick(gl, tilt, 1.33);
        let mut src = throat.lp * av * shim * pressure + nz * ah * 0.52 + breath_filter.lp * aspiration;
        let mut body = r[(0) as usize].tick(src) - r[(1) as usize].tick(src) + r[(2) as usize].tick(src);
        let mut edge = r[(3) as usize].tick(src) - r[(4) as usize].tick(src);
        noise.tick(nz, gn, 1.45);
        fr.tick(noise.lp, gf, 0.85);
        palate.tick(noise.lp, gp, 0.98);
        // The nasal murmur keeps a voiced fundamental while the mouth closes.
        let mut hum = (TAU * p).sin() * av * (0.135 + 0.55 * nasal + 0.09 * tongue);
        // Turbulence at the lips bypasses the throat. G releases lower and earlier than K.
        hiss.tick(nz, ghiss, 1.12);
        let mut wind = hiss.bp * ah * 0.035;
        let mut friction = (fr.bp * 0.43 + palate.bp * 0.15) * af;
        hp.tick((body + edge) * (1.0 - 0.62 * nasal) + hum + friction + wind, ghp, 1.4);
        air.tick(hp.hp, gair, 1.0);
        out[(i) as usize] = hp.hp + air.bp * 0.12 + air.hp * 0.04;
    }
    // Set every take to the same level, then squeeze it.
    let mut sum: f32 = 0.0;
    let mut cnt: f32 = 1.0;
    for v in &out { if (v).abs() > 0.001 { sum += v * v; cnt += 1.0 } };
    let mut nrm = 0.30 / (sum / cnt + 0.0000001f32).sqrt();
    let mut gl = ((k.pan + 1.0f32) * 0.785398f32).cos();
    let mut gr = ((k.pan + 1.0f32) * 0.785398f32).sin();
    let mut env: f32 = 0.135;
    for i in 0..n {
        let mut v = out[(i) as usize] * nrm;
        env += ((v).abs() - env) * (if (v).abs() > env { 0.01 } else { 0.0004 });
        v *= 1.0 / (0.46 + 1.22 * env);
        v = sat(v * k.dirt) / (k.dirt).sqrt() * k.g;
        let mut time = i as f32 / SR;
        let mut taper = ss(0.0, 0.004, time) * (1.0 - ss(length * 0.82, length + 0.024, time) * 0.42 * depth);
        e.put(i0 + i, v * gl * taper, v * gr * taper)
    }
}

