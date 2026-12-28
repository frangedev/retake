#![allow(unused_mut, unused_variables, unused_assignments, dead_code, non_snake_case, unused_parens, unused_imports)]
use crate::synth::*;
use retake_engine::{Sound, Trigger};

/// Loudness of the lane: a note at 0 dB plays at this factor.
pub(crate) const KICK_GAIN: f32 = 0.36;

/// The big kick: sub thump, chest punch, beater click.
pub fn kick(t: Trigger) -> Sound {
    let mut e = start(t.clone(), 0.55, KICK_GAIN);
    bigkick(&mut e, 0.0, 1.0);
    finish(e)
}


/// The soft kick of the intro.
pub fn kick_soft(t: Trigger) -> Sound {
    let mut e = start(t.clone(), 0.6, KICK_GAIN);
    drum(&mut e, Kick { f: 48.0, ad: 0.14, drive: 1.2, g: 0.6, ..Default::default() }, 0.0, 1.0);
    finish(e)
}


/// The big kick behind a high pass. The note's pitch is the filter frequency.
pub fn kick_far(t: Trigger) -> Sound {
    let mut e = start(t.clone(), 0.55, KICK_GAIN);
    bigkick(&mut e, 0.0, 1.0);
    let mut hz = t.frequency(1000.0) as f32;
    lift(&mut e, hz, hz * 0.85);
    finish(e)
}


/// `f` settles from `f * up`; `drive` above 4 turns it into a hardcore kick.
#[derive(Clone, Copy, Debug)]
pub struct Kick {
    pub f: f32,
    pub up: f32,
    pub pd: f32,
    pub ad: f32,
    pub hold: f32,
    pub drive: f32,
    pub click: f32,
    pub g: f32,
    pub rv: f32,
    pub len: f32,
}
impl Default for Kick {
    fn default() -> Self {
        Self {
            f: 48.0,
            up: 5.0,
            pd: 0.028,
            ad: 0.22,
            hold: 0.0,
            drive: 1.4,
            click: 0.3,
            g: 0.9,
            rv: 0.0,
            len: 0.6,
        }
    }
}


pub(crate) fn drum(e: &mut Eng, k: Kick, t: f32, vel: f32) {
    let mut i0 = at(t);
    let mut n = at(k.len);
    let mut p: f32 = 0.0;
    let mut s = Svf { ..Default::default() };
    let mut mid = Svf { ..Default::default() };
    let mut gc = svg(2500.0);
    let mut gm = svg(1100.0);
    let mut nrm = 1.0 / sat(k.drive);
    for i in 0..n {
        let mut x = i as f32 / SR;
        let mut f = k.f * (1.0 + (k.up - 1.0) * (-x / k.pd).exp() + k.up * 1.6 * (-x / 0.004f32).exp());
        p = wrap1(p + f / SR);
        let mut a = if x < k.hold { 1.0 } else { (-(x - k.hold) / k.ad).exp() };
        { let vel = e.vel; show(e, "level", "", i0 + i, a * vel * vel) };
        show(e, "drop", "Hz", i0 + i, f);
        let mut y = (TAU * p).sin();
        if k.drive > 4.0 {
            // Boost the mids between two clippers, which is where the bark comes from.
            y = sat(y * k.drive * 0.5 * a);
            mid.tick(y, gm, 0.9);
            y = sat((y + mid.bp * 1.7) * 1.8);
        } else {
            y = sat(y * k.drive * a) * nrm;
        }
        s.tick(rnd(&mut e.seed), gc, 0.8);
        y += s.bp * k.click * (-x / 0.0035f32).exp();
        let mut on = if i < 24 { i as f32 / 24.0 } else if n - i < 480 { (n - i) as f32 / 480.0 } else { 1.0 };
        y *= k.g * vel * on;
        e.put(i0 + i, y, y)
    }
}


/// Sub thump, chest punch, beater click.
pub(crate) fn bigkick(e: &mut Eng, t: f32, vel: f32) {
    drum(e, Kick { f: 47.0, up: 6.5, pd: 0.022, ad: 0.15, hold: 0.03, drive: 1.5, click: 0.55, g: 0.92, len: 0.55, ..Default::default() }, t, vel);
    tone(e, Patch { wave: 0, glide: 26.0, gt: 0.014, d: 0.035, s: 0.0, a: 0.0004, g: 0.30, ..Default::default() }, t, 44.0, 0.09, vel);
    // A pitched beater cuts through the sub, then dies before the drum settles.
    tone(e, Patch { wave: 4, ratio: 2.37, index: 1.8, fd: 0.006, glide: 12.0, gt: 0.008, cut: 2400.0, d: 0.021, s: 0.0, a: 0.0006, g: 0.24, ..Default::default() }, t, 54.0, 0.065, vel);
    tone(e, Patch { wave: 5, ftype: 2, cut: 4600.0, d: 0.005, s: 0.0, a: 0.0002, g: 0.29, ..Default::default() }, t, 60.0, 0.03, vel);
}




