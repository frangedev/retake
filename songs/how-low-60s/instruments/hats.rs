#![allow(unused_mut, unused_variables, unused_assignments, dead_code, non_snake_case, unused_parens, unused_imports)]
use crate::synth::*;
use retake_engine::{Sound, Trigger};

/// Loudness of the lane: a note at 0 dB plays at this factor.
pub(crate) const HATS_GAIN: f32 = 0.36;

/// A closed hat. Each hit has its own place between left and right.
pub fn hat(t: Trigger) -> Sound {
    let mut e = start(t.clone(), 0.1, HATS_GAIN);
    let mut pan = rnd(&mut e.seed) * 0.4;
    metal(&mut e, 0.0, 0.018, 1.0, pan);
    finish(e)
}


pub fn hat_open(t: Trigger) -> Sound {
    let mut e = start(t.clone(), 0.36, HATS_GAIN);
    metal(&mut e, 0.0, 0.072, 1.0, 0.18);
    finish(e)
}


/// A crash. It rings as long as the note.
pub fn crash(t: Trigger) -> Sound {
    let mut e = start(t.clone(), t.gate as f32, HATS_GAIN);
    metal(&mut e, 0.0, 0.78, 1.0, 0.0);
    finish(e)
}


pub(crate) const METAL: [f32; 6] = [205.3, 304.4, 369.6, 522.7, 540.0, 800.0];

/// Hats, rides and crashes: six inharmonic squares plus noise through a high pass.
pub(crate) fn metal(e: &mut Eng, t: f32, dec: f32, vel: f32, pan: f32) {
    let mut i0 = at(t);
    let mut n = (at(dec * 5.0)).min(e.snd.frames() - i0);
    let mut ph: [f32; 6] = [0.0; 6];
    let mut s = Svf { ..Default::default() };
    let mut s2 = Svf { ..Default::default() };
    // Tiny differences in strike position and damping, repeatable from the note seed.
    let mut spread = rnd(&mut e.seed);
    let mut tuning = 1.9 + 0.045 * spread;
    let mut decay = dec * (0.94 + 0.055 * rnd(&mut e.seed));
    for k in 0..6u64 { ph[(k) as usize] = rnd(&mut e.seed) * 0.5 + 0.5 };
    let mut stick = Svf { ..Default::default() };
    let mut edge = Svf { ..Default::default() };
    let mut rim = Svf { ..Default::default() };
    let mut gs = svg(3860.0 + spread * 360.0);
    let mut ge = svg(5890.0 + spread * 190.0);
    let mut grt = svg(6720.0 - spread * 220.0);
    let mut g = svg(7100.0 + spread * 370.0);
    let mut width: f32 = if dec > 0.1 { 0.36 } else if dec > 0.04 { 0.15 } else { 0.0 };
    let mut gl = ((pan + 1.0f32) * 0.785398f32).cos();
    let mut gr = ((pan + 1.0f32) * 0.785398f32).sin();
    for i in 0..n {
        let mut m: f32 = 0.0;
        for k in 0..6u64 {
            let mut dt = METAL[(k) as usize] * tuning / SR;
            ph[(k) as usize] = wrap1(ph[(k) as usize] + dt);
            m += pulse(ph[(k) as usize], dt, 0.5) * 0.18;
        }
        let mut x = i as f32 / SR;
        let mut noise = rnd(&mut e.seed);
        let mut tip = (-x / 0.0045f32).exp();
        stick.tick(noise, gs, 0.52);
        edge.tick(m + noise * 0.26, ge, 0.43);
        s.tick(m + noise * (0.51 + 0.16 * tip), g, 0.9);
        s2.tick(s.hp, g, 1.2);
        let mut amp = (-x / decay).exp() * vel;
        { let vel = e.vel; show(e, "level", "", i0 + i, amp * vel) };
        let mut ring = edge.bp * (0.12 + 0.13 * tip);
        let mut v = (s2.hp + stick.bp * tip * 0.45) * amp * 0.5;
        rim.tick(m - noise * 0.35, grt, 0.48);
        let mut side = width * rim.bp * 0.24;
        e.put(i0 + i, (v + (ring + side) * amp) * gl, (v + (ring - side) * amp) * gr)
    }
}
