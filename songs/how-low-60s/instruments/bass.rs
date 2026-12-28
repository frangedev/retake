#![allow(unused_mut, unused_variables, unused_assignments, dead_code, non_snake_case, unused_parens, unused_imports)]
use crate::synth::*;
use retake_engine::{Sound, Trigger};

/// Loudness of the lane: a note at 0 dB plays at this factor.
pub(crate) const BASS_GAIN: f32 = 0.88;

/// MIDI number of the note.
pub(crate) fn midi(t: Trigger) -> f32 { hz_midi(t.frequency(43.65)) }

pub(crate) fn hz_midi(hz: f64) -> f32 { 69.0 + 12.0 * (hz as f32 / 440.0).log2() }


/// The rubbery garage bass: an FM organ with a soft knock at the front.
pub fn organ(t: Trigger) -> Sound {
    let mut dur = t.gate as f32;
    let mut e = start(t.clone(), dur + 0.09, BASS_GAIN);
    let mut m = midi(t.clone());
    tone(&mut e, Patch { wave: 0, d: 0.25, s: 0.7, a: 0.003, r: 0.018, g: 0.50, draw: true, ..Default::default() }, 0.0, m, dur, 1.0);
    tone(&mut e, Patch { wave: 4, ratio: 2.0, index: 1.5, fd: 0.09, d: 0.16, s: 0.35, a: 0.002, r: 0.018, g: 0.34, cut: 2600.0, ..Default::default() }, 0.0, m + 12.0, dur, 1.0);
    tone(&mut e, Patch { wave: 4, ratio: 3.0, index: 1.0, fd: 0.02, d: 0.02, s: 0.0, a: 0.0005, r: 0.01, g: 0.22, ..Default::default() }, 0.0, m + 24.0, 0.05, 1.0);
    bands(&mut e, 0.45, false);
    let mut ladder = retake_instruments::moogx::play(t.clone(), retake_instruments::moogx::funky_worm_bass());
    layer(finish(e), ladder, 0.94, 1.24)
}


/// Phaser bass. The three differ in how fast the phaser moves: sweeps per beat.
pub fn sweep(t: Trigger) -> Sound { phaser(t, 0.55) }

pub fn sweep_slow(t: Trigger) -> Sound { phaser(t, 0.27) }

pub fn sweep_fast(t: Trigger) -> Sound { phaser(t, 1.5) }

pub(crate) fn phaser(t: Trigger, cyc: f32) -> Sound {
    play_bass(t, Bass { cyc, start: 0.5, lo: 90.0, hi: 7000.0, fb: 0.70, gate: 0.15, ..Default::default() })
}


/// Growls with 1.5, 2 and 3 wobbles per beat.
pub fn growl(t: Trigger) -> Sound { growls(t, 1.5) }

pub fn growl2(t: Trigger) -> Sound { growls(t, 2.0) }

pub fn growl3(t: Trigger) -> Sound { growls(t, 3.0) }

pub(crate) fn growls(t: Trigger, cyc: f32) -> Sound { play_bass(t, Bass { kind: 1, cyc, gate: 0.75, fb: 0.4, ..Default::default() }) }


/// A bass that says "yoi": the mouth opens once per note.
pub fn yoi(t: Trigger) -> Sound { play_bass(t, Bass { kind: 2, cyc: 0.5, gate: 0.0, fb: 0.4, ..Default::default() }) }


pub(crate) fn play_bass(t: Trigger, b: Bass) -> Sound {
    let mut dur = t.gate as f32;
    let mut e = start(t.clone(), dur, BASS_GAIN);
    let mut mine = b;
    mine.m = midi(t.clone());
    bass(&mut e, 0.0, dur, mine);
    bands(&mut e, 0.45, false);
    finish(e)
}


/// An 808. With `from`, it starts there and slides to `pitch` in the middle of the note.
pub fn eight(t: Trigger) -> Sound {
    let mut dur = t.gate as f32;
    let mut e = start(t.clone(), dur, BASS_GAIN);
    let mut to = midi(t.clone());
    slide808(&mut e, 0.0, dur, if t.from_hz > 0.0 { hz_midi(t.from_hz) } else { to }, to, dur * 0.54);
    bands(&mut e, 0.45, false);
    finish(e)
}


/// A centred fundamental under the octave, with a short third harmonic at the attack.
pub fn floor(t: Trigger) -> Sound {
    let mut dur = t.gate as f32;
    let mut e = start(t.clone(), dur + 0.1, BASS_GAIN);
    let mut m = midi(t.clone());
    tone(&mut e, Patch { wave: 0, a: 0.008, d: 0.5, s: 0.8, r: 0.02, g: 0.37, draw: true, ..Default::default() }, 0.0, m, dur, 1.0);
    tone(&mut e, Patch { wave: 0, a: 0.004, d: 0.33, s: 0.62, r: 0.02, g: 0.29, ..Default::default() }, 0.0, m + 12.0, dur, 1.0);
    tone(&mut e, Patch { wave: 0, a: 0.002, d: 0.085, s: 0.12, r: 0.02, g: 0.115, ..Default::default() }, 0.0, m + 19.02, dur, 1.0);
    bands(&mut e, 0.45, false);
    finish(e)
}


/// `cyc`: phaser sweeps per beat. `kind`: 0 phaser reese, 1 growl, 2 yoi, 3 screech.
#[derive(Clone, Copy, Debug)]
pub struct Bass {
    pub kind: u64,
    pub m: f32,
    pub cyc: f32,
    pub lo: f32,
    pub hi: f32,
    pub fb: f32,
    pub start: f32,
    pub gate: f32,
    pub bend: f32,
    pub g: f32,
    pub sub: f32,
}
impl Default for Bass {
    fn default() -> Self {
        Self {
            kind: 0,
            m: 29.0,
            cyc: 1.0,
            lo: 130.0,
            hi: 3600.0,
            fb: 0.62,
            start: 0.0,
            gate: 0.5,
            bend: 0.0,
            g: 1.0,
            sub: 1.0,
        }
    }
}


/// A swept all-pass phaser, twelve stages a side. Each side sweeps slightly out of step.
#[derive(Clone, Copy, Debug)]
pub struct Phaser {
    pub z: [f32; 12],
    pub last: f32,
}
impl Default for Phaser {
    fn default() -> Self {
        Self {
            z: [0.0; 12],
            last: 0.0,
        }
    }
}

impl Phaser {
    #[inline]
    pub(crate) fn tick(&mut self, x: f32, a: f32, fb: f32) -> f32 {
        let mut p = self;
    // Sum after the feedback joins, or the notches never reach zero.
    let mut d = x + sat(p.last * fb);
    let mut v = d;
    for k in 0..12u64 {
        let mut y = a * v + p.z[(k) as usize];
        p.z[(k) as usize] = v - a * y;
        v = y;
    }
    p.last = v;
    (d + v) * 0.42
}
}


pub(crate) fn bass(e: &mut Eng, t: f32, dur: f32, b: Bass) {
    let mut i0 = at(t);
    let mut n = at(dur);
    let mut ph: [f32; 7] = [0.0; 7];
    let mut rt: [f32; 7] = [1.0; 7];
    for k in 0..7u64 {
        ph[(k) as usize] = hash7(k);
        rt[(k) as usize] = ((k as f32 - 1.0) * 0.07 / 12.0).exp2();
    }
    let mut up: f32 = if b.kind == 3 { 36.0 } else { 12.0 };
    let mut f = mtof(b.m + up);
    let mut sp: f32 = 0.0;
    let mut fm: f32 = 0.0;
    let mut mouth: f32 = 0.0;
    let mut l = Phaser { ..Default::default() };
    let mut r = Phaser { ..Default::default() };
    let mut al: f32 = 0.0;
    let mut ar: f32 = 0.0;
    let mut v1 = Svf { ..Default::default() };
    let mut v2 = Svf { ..Default::default() };
    let mut v1r = Svf { ..Default::default() };
    let mut v2r = Svf { ..Default::default() };
    let mut lpl = Svf { ..Default::default() };
    let mut lpr = Svf { ..Default::default() };
    let mut hpl = Svf { ..Default::default() };
    let mut hpr = Svf { ..Default::default() };
    let mut g1: f32 = 0.1;
    let mut g2: f32 = 0.1;
    let mut gc: f32 = 0.1;
    let mut ghp = svg(105.0);
    let mut w: f32 = 0.0;
    let mut u: f32 = 0.0;
    let mut kl = Clip { ..Default::default() };
    let mut kr = Clip { ..Default::default() };
    let mut dt = f / SR;
    let mut sdt = mtof(b.m) / SR;
    for i in 0..n {
        let mut x = i as f32 / SR;
        if i % 16 == 0 {
            u = x / dur;
            let mut c = b.start + x / BEAT * b.cyc;
            w = 0.5 - 0.5 * (TAU * c).cos();
            let mut wr = 0.5 - 0.5 * (TAU * (c + 0.07f32)).cos();
            let mut tl = (3.14159265 * (b.lo * (b.hi / b.lo).powf(w)).min(12000.0f32) / SR).tan();
            let mut tr = (3.14159265 * (b.lo * (b.hi / b.lo).powf(wr)).min(12000.0f32) / SR).tan();
            al = (tl - 1.0) / (tl + 1.0);
            ar = (tr - 1.0) / (tr + 1.0);
            let mut bend = ((b.bend * u + 5.0 * (-x / 0.012f32).exp()) / 12.0).exp2();
            dt = f * bend / SR;
            sdt = mtof(b.m) * (12.0 * (-x / 0.010f32).exp() / 12.0).exp2() / SR;
            // Mouth: "oo" to "ee" and back for the yoi, along the wobble for the growl.
            mouth = if b.kind == 2 { (3.14159 * (u).powf(0.7f32)).sin() } else { w };
            let mut mo = mouth;
            g1 = svg(300.0 + 520.0 * mo);
            g2 = svg(720.0 + 1900.0 * mo);
            gc = svg(if b.kind == 0 { 2600.0 * (w * 1.7f32).exp2() } else if b.kind == 3 { 9000.0 } else { 420.0 * (mo * 4.4f32).exp2() });
        }
        let mut sl: f32 = 0.0;
        let mut sr: f32 = 0.0;
        for k in 0..3u64 {
            ph[(k) as usize] = wrap1(ph[(k) as usize] + dt * rt[(k) as usize]);
            let mut y = saw(ph[(k) as usize], dt);
            if k != 2 { sl += y };
            if k != 0 { sr += y };
        }
        let mut mid = (sl + sr) * 0.25;
        sl = sl * 0.22 + mid * 0.45;
        sr = sr * 0.22 + mid * 0.45;
        if b.kind == 1 || b.kind == 2 {
            // FM grit from an operator two octaves up, driven harder as the mouth opens.
            fm = wrap1(fm + dt * 0.5);
            // Let the upper partials bite on the opening of each vowel.
            let mut modulator = (TAU * fm * 4.0 + 0.82 * mouth * (TAU * fm * 3.0f32).sin()).sin();
            let mut q = (TAU * fm + (0.42f32 + 2.65f32 * mouth) * modulator).sin();
            sl = sl * 0.6 + q * 0.35;
            sr = sr * 0.6 + q * 0.35;
        }
        sl = l.tick(sl, al, b.fb);
        sr = r.tick(sr, ar, b.fb);
        lpl.tick(sl, gc, 0.8);
        lpr.tick(sr, gc, 0.8);
        sl = lpl.lp;
        sr = lpr.lp;
        if b.kind == 1 || b.kind == 2 {
            v1.tick(sl, g1, 0.30);
            v2.tick(sl, g2, 0.24);
            v1r.tick(sr, g1, 0.30);
            v2r.tick(sr, g2, 0.24);
            sl = sl * 0.40 + v1.bp * 0.34 + v2.bp * 0.30;
            sr = sr * 0.40 + v1r.bp * 0.34 + v2r.bp * 0.30;
        }
        // Clip the reese gently here: hard clipping would fill the notches back in.
        let mut dr: f32 = if b.kind == 0 { 0.6 } else { 1.0 };
        sl = kl.tick(sl * dr);
        sr = kr.tick(sr * dr);
        hpl.tick(sl, ghp, 1.4);
        hpr.tick(sr, ghp, 1.4);
        let mut am = 1.0 - b.gate + b.gate * w;
        let mut en = (1.0f32).min((x / 0.003f32).min((dur - x) / 0.010f32));
        show(e, "pitch", "Hz", i, sdt * SR);
        { let vel = e.vel; show(e, "level", "", i, am * en * vel) };
        show(e, "cutoff", "Hz", i, (gc).atan() * SR / 3.14159265);
        show(e, "wobble", "", i, w);
        sp = wrap1(sp + sdt);
        // One clean mono sine holds the floor while everything above it moves.
        let mut sub = (TAU * sp).sin() * 0.315 * b.sub * (0.78 + 0.22 * am);
        let mut o = en * b.g;
        e.put(i0 + i, (hpl.hp * am * 0.80 + sub) * o, (hpr.hp * am * 0.80 + sub) * o)
    }
}


pub(crate) fn hash7(k: u64) -> f32 { [0.0f32, 0.31, 0.72, 0.13, 0.55, 0.88, 0.42][(k) as usize] }


/// An 808 that slides. The clipped copy gives it a voice on phone speakers.
pub(crate) fn slide808(e: &mut Eng, t: f32, dur: f32, m: f32, to: f32, when: f32) {
    let mut i0 = at(t);
    let mut n = at(dur);
    let mut p: f32 = 0.0;
    let mut c = Clip { ..Default::default() };
    let mut h = Svf { ..Default::default() };
    let mut gh = svg(140.0);
    for i in 0..n {
        let mut x = i as f32 / SR;
        let mut travel = ss(when, when + 0.09, x);
        let mut f = mtof(m + (to - m) * travel + 12.0 * (-x / 0.014f32).exp());
        p = wrap1(p + f / SR);
        let mut y = (TAU * p).sin();
        // A second burst of harmonics follows the slide without bending the sub twice.
        let mut accent = 4.0 * travel * (1.0 - travel) * (1.0f32).min((to - m).abs() * 0.5f32);
        let mut bite = (-x / 0.12f32).exp() + accent;
        let mut drive = 2.4 + 2.6 * bite;
        let mut edge = (TAU * p * 3.0 + 1.6 * bite * (TAU * p * 2.0f32).sin()).sin();
        h.tick(c.tick(y * drive + edge * (0.28 + 0.64 * bite) + 0.18), gh, 1.4);
        show(e, "drive", "", i, drive);
        let mut en = (1.0f32).min((x / 0.003f32).min((dur - x) / 0.018f32)) * (-x / 1.3f32).exp();
        show(e, "pitch", "Hz", i, f);
        { let vel = e.vel; show(e, "level", "", i, en * vel) };
        let mut o = (y * 0.52 + h.hp * 0.42) * en;
        e.put(i0 + i, o, o)
    }
}




