#![allow(unused_mut, unused_variables, unused_assignments, dead_code, non_snake_case, unused_parens, unused_imports)]
use crate::synth::*;
use crate::kick::{drum, Kick};
use retake_engine::{Sound, Trigger};

/// Loudness of the lane: a note at 0 dB plays at this factor.
pub(crate) const SNARE_GAIN: f32 = 0.36;

/// The big snare of five layers.
pub fn snare(t: Trigger) -> Sound {
    let mut e = start(t.clone(), 0.55, SNARE_GAIN);
    bigsnare(&mut e, 0.0, 1.0);
    snap(&mut e, 0.41);
    finish(e)
}


/// The garage snare: short, high, dry, with a clap.
pub fn crack(t: Trigger) -> Sound {
    let mut e = start(t.clone(), 0.4, SNARE_GAIN);
    crack_hit(&mut e, 0.0, 1.0);
    snap(&mut e, 0.34);
    let mut shell = retake_instruments::drumx::snare(t.clone(), retake_instruments::drumx::snare_tight_funk());
    layer(finish(e), shell, 0.84, 0.40)
}


/// The garage snare behind a high pass. The note's pitch is the filter frequency.
pub fn crack_far(t: Trigger) -> Sound {
    let mut e = start(t.clone(), 0.4, SNARE_GAIN);
    crack_hit(&mut e, 0.0, 1.0);
    let mut hz = t.frequency(1000.0) as f32;
    lift(&mut e, hz, hz * 0.85);
    finish(e)
}


/// The soft snare of the intro.
pub fn snare_soft(t: Trigger) -> Sound {
    let mut e = start(t.clone(), 0.4, SNARE_GAIN);
    hit(&mut e, Snare { f: 224.0, tone: 0.67, nd: 0.043, g: 0.38, bright: 3000.0, drive: 1.0, ..Default::default() }, 0.0, 1.0);
    finish(e)
}


/// The fast hits of the build. The note's pitch is the pitch of the body.
pub fn roll(t: Trigger) -> Sound {
    let mut e = start(t.clone(), 0.22, SNARE_GAIN);
    hit(&mut e, Snare { f: t.frequency(230.0) as f32, nd: 0.03, td: 0.03, g: 0.40, bright: 3800.0, ..Default::default() }, 0.0, 1.0);
    finish(e)
}


pub fn rim(t: Trigger) -> Sound {
    let mut e = start(t.clone(), 0.12, SNARE_GAIN);
    hit(&mut e, Snare { f: 430.0, td: 0.016, nd: 0.014, noise: 0.25, tone: 0.8, bright: 3800.0, g: 0.42, ..Default::default() }, 0.0, 1.0);
    finish(e)
}


/// The clap on its own, on top of the trap snare.
pub fn clap(t: Trigger) -> Sound {
    let mut e = start(t.clone(), 0.3, SNARE_GAIN);
    claps(&mut e, 0.0, 1.0, true);
    let mut hands = retake_instruments::drumx::clap(t.clone(), retake_instruments::drumx::clap_studio());
    layer(finish(e), hands, 0.55, 0.42)
}


pub fn tom(t: Trigger) -> Sound {
    let mut e = start(t.clone(), 0.4, SNARE_GAIN);
    drum(&mut e, Kick { f: t.frequency(110.0) as f32, up: 1.9, pd: 0.045, ad: 0.12, drive: 1.3, click: 0.35, g: 0.70, len: 0.4, ..Default::default() }, 0.0, 1.0);
    finish(e)
}


#[derive(Clone, Copy, Debug)]
pub struct Snare {
    pub f: f32,
    pub tone: f32,
    pub noise: f32,
    pub nd: f32,
    pub td: f32,
    pub bright: f32,
    pub drive: f32,
    pub g: f32,
    pub rv: f32,
    pub gate: f32,
}
impl Default for Snare {
    fn default() -> Self {
        Self {
            f: 185.0,
            tone: 0.5,
            noise: 0.6,
            nd: 0.11,
            td: 0.07,
            bright: 3200.0,
            drive: 1.2,
            g: 0.6,
            rv: 0.1,
            gate: 0.5,
        }
    }
}


pub(crate) fn hit(e: &mut Eng, k: Snare, t: f32, vel: f32) {
    let mut i0 = at(t);
    let mut n = at((k.gate).min(k.nd * 7.0f32));
    let mut p: f32 = 0.0;
    let mut ring: f32 = 0.0;
    let mut a = Svf { ..Default::default() };
    let mut b = Svf { ..Default::default() };
    let mut g = svg(k.bright);
    for i in 0..n {
        let mut x = i as f32 / SR;
        let mut f = k.f * (1.0 + 0.9 * (-x / 0.012f32).exp());
        p = wrap1(p + f / SR);
        // The shell mode must keep its own phase across each wrap of the head.
        ring = wrap1(ring + 1.83 * f / SR);
        let mut shell = 0.54 * (TAU * ring).sin() * (-x / 0.041f32).exp();
        let mut tone = ((TAU * p).sin() + shell) * (-x / k.td).exp() * k.tone;
        a.tick(rnd(&mut e.seed), g, 0.9);
        b.tick(rnd(&mut e.seed), g, 0.9);
        let mut en = (-x / k.nd).exp() * k.noise;
        { let vel = e.vel; show(e, "level", "", i0 + i, (en).max((-x / k.td).exp() * k.tone) * vel * vel) };
        show(e, "body pitch", "Hz", i0 + i, f);
        show(e, "noise", "", i0 + i, en);
        let mut on: f32 = if n - i < 300 { (n - i) as f32 / 300.0 } else { 1.0 };
        let mut l = sat((tone + (a.bp + a.hp * 0.7) * en) * k.drive) * k.g * vel * on;
        let mut r = sat((tone + (b.bp + b.hp * 0.7) * en) * k.drive) * k.g * vel * on;
        e.put(i0 + i, l, r)
    }
}


pub(crate) fn claps(e: &mut Eng, t: f32, vel: f32, draw: bool) {
    let mut i0 = at(t);
    let mut a = Svf { ..Default::default() };
    let mut b = Svf { ..Default::default() };
    let mut g = svg(1500.0);
    for i in 0..14000u64 {
        let mut x = i as f32 / SR;
        let mut en: f32 = if x < 0.030 { (-wrap1(x / 0.010f32) * 4.0f32).exp() } else { (-(x - 0.030f32) / 0.075f32).exp() };
        if draw { { let vel = e.vel; show(e, "level", "", i0 + i, en * vel * vel) } }
        a.tick(rnd(&mut e.seed), g, 0.75);
        b.tick(rnd(&mut e.seed), g, 0.75);
        let mut l = (a.bp + a.hp * 0.3) * en * vel * 0.62;
        let mut r = (b.bp + b.hp * 0.3) * en * vel * 0.62;
        e.put(i0 + i, l, r)
    }
}


// Accentuate the stick and first few cycles of the shell, then tuck the wires back.
pub(crate) fn snap(e: &mut Eng, amount: f32) {
    for i in 0..e.snd.frames() {
        let mut x = i as f32 / SR;
        let mut gain = 1.0 + amount * (1.0 - ss(0.008, 0.035, x)) - 0.14 * ss(0.042, 0.102, x);
        for c in 0..2u64 { e.snd.samples[(i * 2 + c) as usize] *= gain };
    }
}


/// Five layers: a 200 Hz body, a crack, a short wire tail, a clap, and a metal ring.
pub(crate) fn bigsnare(e: &mut Eng, t: f32, vel: f32) {
    hit(e, Snare { f: 196.0, tone: 1.16, td: 0.060, noise: 0.45, nd: 0.05, bright: 2600.0, drive: 1.2, g: 0.66, rv: 0.08, ..Default::default() }, t, vel);
    tone(e, Patch { wave: 5, ftype: 1, cut: 2150.0, q: 0.92, d: 0.026, s: 0.0, a: 0.0003, g: 0.50, rv: 0.20, ..Default::default() }, t, 60.0, 0.12, vel);
    tone(e, Patch { wave: 5, uni: 2, wide: 1.0, ftype: 2, cut: 3700.0, d: 0.061, s: 0.0, a: 0.0006, g: 0.46, rv: 0.40, ..Default::default() }, t, 60.0, 0.5, vel);
    claps(e, t + 0.004, vel * 0.68, false);
    for m in [83.3f32, 90.7, 97.2] { tone(e, Patch { wave: 0, d: 0.05, s: 0.0, a: 0.0004, g: 0.075, rv: 0.3, ..Default::default() }, t, m, 0.12, vel) }
}


/// Garage snare: short, high, dry.
pub(crate) fn crack_hit(e: &mut Eng, t: f32, vel: f32) {
    hit(e, Snare { f: 232.0, tone: 0.71, td: 0.042, nd: 0.043, noise: 0.7, bright: 3900.0, drive: 1.1, g: 0.58, rv: 0.10, ..Default::default() }, t, vel);
    claps(e, t + 0.006, vel * 0.5, false);
}




