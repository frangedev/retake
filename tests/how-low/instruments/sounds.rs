#![allow(unused_mut, unused_variables, unused_assignments, dead_code, non_snake_case, unused_parens, unused_imports)]
use retake_engine::{Rng, Sound, Trigger};

fn vec_filled<T: Clone>(n: u64, v: T) -> Vec<T> {
    vec![v; n as usize]
}

use retake_instruments::*;


// A synthesized singer: a buzzing source through three resonances (formants) that make
// the vowel. No samples.

/// A held note with vibrato.
pub fn sing(t: Trigger) -> Sound {
    voiced(t, retake_engine::Adsr { attack: 0.035, decay: 0.5, sustain: 0.85, release: 0.12, ..Default::default() }, 0.16, 0.14)
}


/// A clipped, bouncy syllable for the garage chops.
pub fn chop(t: Trigger) -> Sound {
    voiced(t, retake_engine::Adsr { attack: 0.006, decay: 0.2, sustain: 0.55, release: 0.05, ..Default::default() }, 0.0, 0.05)
}


/// The three formant frequencies of a vowel.
pub(crate) fn formants(vowel: &str) -> (f64, f64, f64) {
    if vowel == "e" { (480.0, 1850.0, 2600.0) }
    else if vowel == "i" { (320.0, 2200.0, 2900.0) }
    else if vowel == "o" { (500.0, 920.0, 2500.0) }
    else if vowel == "u" { (360.0, 750.0, 2400.0) }
    else { (800.0, 1180.0, 2700.0) }
}


pub(crate) fn voiced(t: Trigger, env: retake_engine::Adsr, vibrato: f64, slide: f64) -> Sound {
    let mut out = Sound::new(t.gate + env.release);
    let mut rng = Rng::new(t.seed);
    let mut source = retake_engine::Osc { ..Default::default() };
    let mut body = retake_engine::Osc { ..Default::default() };
    let mut lfo = retake_engine::Osc { ..Default::default() };
    let mut tilt = retake_engine::Svf::new(3200.0, 0.6);
    let mut f = formants(&t.vowel);
    let mut first = retake_engine::Svf::new(f.0, 5.0);
    let mut second = retake_engine::Svf::new(f.1, 8.0);
    let mut third = retake_engine::Svf::new(f.2, 9.0);
    let mut target = t.frequency(261.63);
    for i in 0..out.frames() {
        let mut s = i as f64 / 48000.0;
        let mut hz = if t.from_hz > 0.0 && s < slide {
            t.from_hz * (target / t.from_hz).powf(s / slide)
        } else {
            target
        };
        // Vibrato comes in after the attack, as a singer's does.
        let mut depth = vibrato * ((s - 0.18f64) / 0.3f64).clamp(0.0f64, 1.0f64);
        let mut shake = depth * retake_engine::sine(lfo.step(5.3));
        let mut bent = hz * (2.0f64).powf(shake / 12.0f64);
        let mut buzz = tilt.run(source.saw(bent)).low + rng.noise() * 0.025;
        let mut shaped = first.run(buzz).band * first.k * 1.5
            + second.run(buzz).band * second.k * 1.2
            + third.run(buzz).band * third.k * 0.8;
        let mut amp = env.at(s, t.gate);
        out.trace("pitch", "Hz", i, bent);
        out.trace("level", "", i, amp * t.gain);
        out.trace("vibrato", "semitones", i, shake);
        out.trace("formant 1", "Hz", i, f.0);
        out.trace("formant 2", "Hz", i, f.1);
        out.trace("formant 3", "Hz", i, f.2);
        let mut y = (shaped + retake_engine::sine(body.step(bent)) * 0.16) * amp * 0.26 * t.gain;
        out.set(i, y, y)
    }
    out
}




/// Short garage stab: two detuned saws per note, the filter snapping shut.
pub fn stab(t: Trigger) -> Sound {
    saw_chord(t, retake_engine::Adsr { attack: 0.004, decay: 0.18, sustain: 0.3, release: 0.09, ..Default::default() }, 600.0, 2600.0, 0.11, 0.07)
}


/// Slow, dark bed.
pub fn pad(t: Trigger) -> Sound {
    saw_chord(t, retake_engine::Adsr { attack: 0.18, decay: 0.8, sustain: 0.8, release: 0.3, ..Default::default() }, 1100.0, 500.0, 0.9, 0.048)
}


pub(crate) fn saw_chord(t: Trigger, env: retake_engine::Adsr, base: f64, open: f64, close: f64, level: f64) -> Sound {
    let mut out = Sound::new(t.gate + env.release);
    let mut rng = Rng::new(t.seed);
    let mut n = t.hz.len() as u64;
    let mut left: Vec<retake_engine::Osc> = (0..n).map(|_| retake_engine::Osc { phase: rng.unit(), ..Default::default() }).collect::<Vec<_>>();
    let mut right: Vec<retake_engine::Osc> = (0..n).map(|_| retake_engine::Osc { phase: rng.unit(), ..Default::default() }).collect::<Vec<_>>();
    let mut filter_left = retake_engine::Svf { ..Default::default() };
    let mut filter_right = retake_engine::Svf { ..Default::default() };
    let mut scale = level / ((n as f64).sqrt()).max(1.0f64);
    for i in 0..out.frames() {
        let mut s = i as f64 / 48000.0;
        let mut a: f64 = 0.0;
        let mut b: f64 = 0.0;
        for k in 0..n {
            a += left[(k) as usize].saw(t.hz[(k) as usize] * 0.9954);
            b += right[(k) as usize].saw(t.hz[(k) as usize] * 1.0046);
        }
        let mut cutoff = base + open * retake_engine::fall(s, close);
        filter_left.set(cutoff, 0.8);
        filter_right.set(cutoff, 0.8);
        let mut amp = env.at(s, t.gate);
        for k in 0..n { out.trace_note(k, "pitch", "Hz", i, t.hz[(k) as usize]) }
        out.trace("level", "", i, amp * t.gain);
        out.trace("cutoff", "Hz", i, cutoff);
        let mut g = amp * scale * t.gain;
        out.set(i, filter_left.run(a).low * g, filter_right.run(b).low * g)
    }
    out
}


/// Soft bell: a sine bent by a second sine one octave up that fades fast.
pub fn pluck(t: Trigger) -> Sound {
    let mut env = retake_engine::Adsr { attack: 0.003, decay: 0.7, sustain: 0.0, release: 0.2, ..Default::default() };
    let mut out = Sound::new(t.gate + env.release);
    let mut n = t.hz.len() as u64;
    let mut osc: Vec<retake_engine::Osc> = (0..n).map(|_| retake_engine::Osc { ..Default::default() }).collect::<Vec<_>>();
    let mut scale = 0.085 / ((n as f64).sqrt()).max(1.0f64);
    for i in 0..out.frames() {
        let mut s = i as f64 / 48000.0;
        let mut y: f64 = 0.0;
        let mut bend = 0.18 * retake_engine::fall(s, 0.09);
        for k in 0..n {
            let mut p = osc[(k) as usize].step(t.hz[(k) as usize]);
            y += retake_engine::sine(p + bend * retake_engine::sine(p * 2.0));
            out.trace_note(k, "pitch", "Hz", i, t.hz[(k) as usize])
        }
        let mut amp = env.at(s, t.gate);
        out.trace("level", "", i, amp * t.gain);
        out.trace("bend", "", i, bend);
        y = y * amp * scale * t.gain;
        out.set(i, y, y)
    }
    out
}




/// Round sub with a little second harmonic, for the garage bounce.
pub fn sub(t: Trigger) -> Sound {
    let mut env = retake_engine::Adsr { attack: 0.006, decay: 0.3, sustain: 0.75, release: 0.04, ..Default::default() };
    let mut out = Sound::new(t.gate + env.release);
    let mut osc = retake_engine::Osc { ..Default::default() };
    let mut target = t.frequency(43.65);
    for i in 0..out.frames() {
        let mut s = i as f64 / 48000.0;
        let mut hz = glide(t.from_hz, target, s, 0.09);
        let mut p = osc.step(hz);
        let mut wave = retake_engine::sine(p) + retake_engine::sine(p * 2.0) * 0.22;
        let mut amp = env.at(s, t.gate);
        out.trace("pitch", "Hz", i, hz);
        out.trace("level", "", i, amp * t.gain);
        let mut y = retake_engine::soft(wave, 1.3) * amp * 0.2 * t.gain;
        out.set(i, y, y)
    }
    out
}


/// Wobble at eighth notes, triplets and sixteenths.
pub fn wob2(t: Trigger) -> Sound { wobble(t, 0.5) }

pub fn wob3(t: Trigger) -> Sound { wobble(t, 0.3333333333333333) }

pub fn wob4(t: Trigger) -> Sound { wobble(t, 0.25) }


/// A saw and a pulse through a low-pass that opens once every `beats`, over a clean sub.
pub(crate) fn wobble(t: Trigger, beats: f64) -> Sound {
    let mut env = retake_engine::Adsr { attack: 0.005, decay: 0.2, sustain: 0.9, release: 0.025, ..Default::default() };
    let mut out = Sound::new(t.gate + env.release);
    let mut saw = retake_engine::Osc { ..Default::default() };
    let mut pulse = retake_engine::Osc { phase: 0.25, ..Default::default() };
    let mut low = retake_engine::Osc { ..Default::default() };
    let mut filter = retake_engine::Svf { ..Default::default() };
    let mut target = t.frequency(43.65);
    let mut period = beats * t.beat;
    for i in 0..out.frames() {
        let mut s = i as f64 / 48000.0;
        let mut hz = glide(t.from_hz, target, s, 0.12);
        let mut lfo = 0.5 - 0.5 * (std::f64::consts::TAU * s / period).cos();
        let mut cutoff = 110.0 * (2.0f64).powf(3.8f64 * lfo);
        filter.set(cutoff, 2.2);
        let mut buzz = saw.saw(hz * 2.0) * 0.6 + pulse.pulse(hz * 2.008, 0.5) * 0.35;
        let mut growl = retake_engine::soft(filter.run(buzz).low, 2.0);
        let mut amp = env.at(s, t.gate);
        out.trace("pitch", "Hz", i, hz);
        out.trace("level", "", i, amp * t.gain);
        out.trace("cutoff", "Hz", i, cutoff);
        out.trace("wobble", "", i, lfo);
        let mut y = (growl * 0.55 + retake_engine::sine(low.step(hz)) * 0.6) * amp * 0.215 * t.gain;
        out.set(i, y, y)
    }
    out
}


/// A long sine with a fast pitch drop at the start and soft saturation.
pub fn eight08(t: Trigger) -> Sound {
    let mut env = retake_engine::Adsr { attack: 0.003, decay: 2.4, sustain: 0.0, release: 0.06, ..Default::default() };
    let mut out = Sound::new(t.gate + env.release);
    let mut osc = retake_engine::Osc { ..Default::default() };
    let mut target = t.frequency(43.65);
    for i in 0..out.frames() {
        let mut s = i as f64 / 48000.0;
        let mut hz = glide(t.from_hz, target, s, 0.11) * (1.0 + 1.2 * retake_engine::fall(s, 0.012));
        let mut amp = env.at(s, t.gate);
        out.trace("pitch", "Hz", i, hz);
        out.trace("level", "", i, amp * t.gain);
        let mut y = retake_engine::soft(retake_engine::sine(osc.step(hz)), 1.8) * amp * 0.22 * t.gain;
        out.set(i, y, y)
    }
    out
}


/// Moves in pitch from `from` to `to` over `over` seconds; `from` 0 means no glide.
pub(crate) fn glide(from: f64, to: f64, s: f64, over: f64) -> f64 {
    if from <= 0.0 || s >= over { to } else { from * (to / from).powf(s / over) }
}




/// A sine that falls from 160 to 47 Hz with a soft click.
pub fn kick(t: Trigger) -> Sound {
    let mut out = Sound::new(0.42);
    let mut osc = retake_engine::Osc { ..Default::default() };
    let mut rng = Rng::new(t.seed);
    let mut tone = retake_engine::Svf::new(3000.0, 0.7);
    for i in 0..out.frames() {
        let mut s = i as f64 / 48000.0;
        let mut hz = 47.0 + 115.0 * retake_engine::fall(s, 0.028);
        let mut amp = retake_engine::fall(s, 0.15);
        let mut body = retake_engine::sine(osc.step(hz)) * amp;
        let mut snap = retake_engine::fall(s, 0.003);
        let mut click = tone.run(rng.noise()).low * snap * 0.25;
        let mut attack = (s / 0.001f64).min(1.0f64);
        out.trace("pitch", "Hz", i, hz);
        out.trace("level", "", i, amp * attack * t.gain);
        out.trace("click", "", i, snap);
        let mut y = retake_engine::soft(body + click, 1.4) * attack * 0.33 * t.gain;
        out.set(i, y, y)
    }
    out
}




/// A tuned body at 190 Hz under band-passed noise.
pub fn snare(t: Trigger) -> Sound {
    let mut out = Sound::new(0.26);
    let mut osc = retake_engine::Osc { ..Default::default() };
    let mut rng = Rng::new(t.seed);
    let mut band = retake_engine::Svf::new(2100.0, 0.6);
    let mut top = retake_engine::Svf::new(8000.0, 0.7);
    for i in 0..out.frames() {
        let mut s = i as f64 / 48000.0;
        let mut hz = 188.0 + 70.0 * retake_engine::fall(s, 0.012);
        let mut ring = retake_engine::fall(s, 0.038);
        let mut body = retake_engine::sine(osc.step(hz)) * ring;
        let mut hiss = retake_engine::fall(s, 0.05);
        let mut noise = top.run(band.run(rng.noise()).band).low * hiss;
        let mut attack = (s / 0.0008f64).min(1.0f64);
        out.trace("level", "", i, (ring * 0.6 + hiss * 0.75) / 1.35 * attack * t.gain);
        out.trace("body pitch", "Hz", i, hz);
        out.trace("body", "", i, ring);
        out.trace("noise", "", i, hiss);
        let mut y = (body * 0.6 + noise * 0.75) * attack * 0.36 * t.gain;
        out.set(i, y, y)
    }
    out
}


/// Three quick bursts of noise around 1.3 kHz, then a short room-less tail.
pub fn clap(t: Trigger) -> Sound {
    let mut out = Sound::new(0.3);
    let mut left = Rng::new(t.seed);
    let mut right = Rng::new(t.seed + 1);
    let mut band_left = retake_engine::Svf::new(1350.0, 1.1);
    let mut band_right = retake_engine::Svf::new(1450.0, 1.1);
    for i in 0..out.frames() {
        let mut s = i as f64 / 48000.0;
        let mut env = if s < 0.02 {
            retake_engine::fall(s - (s / 0.01).floor() * 0.01, 0.004)
        } else {
            retake_engine::fall(s - 0.02, 0.07)
        };
        let mut attack = (s / 0.0005f64).min(1.0f64);
        out.trace("level", "", i, env * attack * t.gain);
        let mut g = env * attack * 0.42 * t.gain;
        out.set(i, band_left.run(left.noise()).band * g, band_right.run(right.noise()).band * g)
    }
    out
}


pub fn hat(t: Trigger) -> Sound { metal(t, 0.09, 0.022) }


pub fn openhat(t: Trigger) -> Sound { metal(t, 0.45, 0.13) }


/// High noise, rolled off above 11 kHz so it does not bite.
pub(crate) fn metal(t: Trigger, seconds: f64, decay: f64) -> Sound {
    let mut out = Sound::new(seconds);
    let mut rng = Rng::new(t.seed);
    let mut high = retake_engine::Svf::new(7600.0, 0.8);
    let mut low = retake_engine::Svf::new(11000.0, 0.7);
    for i in 0..out.frames() {
        let mut s = i as f64 / 48000.0;
        let mut amp = retake_engine::fall(s, decay);
        let mut attack = (s / 0.0005f64).min(1.0f64);
        out.trace("level", "", i, amp * attack * t.gain);
        let mut y = low.run(high.run(rng.noise()).high).low * amp
            * attack * 0.24 * t.gain;
        out.set(i, y * 0.92, y)
    }
    out
}


pub fn rim(t: Trigger) -> Sound {
    let mut out = Sound::new(0.08);
    let mut osc = retake_engine::Osc { ..Default::default() };
    for i in 0..out.frames() {
        let mut s = i as f64 / 48000.0;
        let mut amp = retake_engine::fall(s, 0.008);
        let mut attack = (s / 0.0005f64).min(1.0f64);
        out.trace("level", "", i, amp * attack * t.gain);
        let mut y = retake_engine::sine(osc.step(1650.0)) * amp
            * attack * 0.15 * t.gain;
        out.set(i, y, y)
    }
    out
}

