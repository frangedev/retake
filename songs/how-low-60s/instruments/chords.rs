#![allow(unused_mut, unused_variables, unused_assignments, dead_code, non_snake_case, unused_parens, unused_imports)]
use crate::synth::*;
use crate::bass::hz_midi;
use retake_engine::{Sound, Trigger};

/// Loudness of the lane: a note at 0 dB plays at this factor.
pub(crate) const CHORDS_GAIN: f32 = 0.55;

pub(crate) fn notes_of(t: Trigger) -> Vec<f32> { t.hz.iter().copied().map(|hz| hz_midi(hz)).collect::<Vec<_>>() }


/// Draws the notes of the chord.
pub(crate) fn show_chord(e: &mut Eng, t: Trigger) {
    let mut n = e.snd.frames();
    for k in 0..t.hz.len() as u64 {
        for i in 0..n { e.snd.trace_note(k, "pitch", "Hz", i, t.hz[(k) as usize]) }
    }
}


/// A warm saw bed with a slower, brighter pulse layer above it.
pub fn pad(t: Trigger) -> Sound {
    let mut dur = t.gate as f32;
    let mut e = start(t.clone(), dur + 0.5, CHORDS_GAIN);
    for m in notes_of(t.clone()) {
        tone(&mut e, Patch { wave: 1, uni: 3, det: 0.12, wide: 1.0, cut: 820.0, lfo: 0.5 / BEAT, lfod: 0.48, a: 0.06, s: 1.0, r: 0.10, g: 0.13, ..Default::default() }, 0.0, m, dur, 1.0);
        tone(&mut e, Patch { wave: 2, pw: 0.32, uni: 2, det: 0.055, wide: 0.85, cut: 1650.0, env: -2.0, ed: 0.18, a: 0.17, s: 0.72, r: 0.10, g: 0.039, ..Default::default() }, 0.0, m + 12.0, dur, 1.0)
    }
    show_chord(&mut e, t.clone());
    for i in 0..e.snd.frames() {
        let mut x = i as f32 / SR;
        let mut amp = (x / 0.06f32).min(1.0f32) * (if x > dur { (-(x - dur) / 0.10f32).exp() } else { 1.0 });
        { let vel = e.vel; show(&mut e, "level", "", i, amp * vel) }
    }
    bands(&mut e, 0.45, true);
    let mut strings = retake_instruments::junox::play(t.clone(), retake_instruments::junox::warm_strings());
    let mut glass = retake_instruments::grainy::play(t.clone(), retake_instruments::grainy::Patch {
        env_attack: 0.21, env_release: 0.36, sub_level: 0.0, ..retake_instruments::grainy::glass_cathedral()
    });
    let mut bed = layer(finish(e), strings, 0.55, 0.39);
    layer(bed, glass, 1.0, 0.45)
}


/// Electric piano chord.
pub fn keys(t: Trigger) -> Sound {
    let mut dur = t.gate as f32;
    let mut e = start(t.clone(), dur + 0.3, CHORDS_GAIN);
    let mut notes = notes_of(t.clone());
    for k in 0..notes.len() as u64 {
        let mut pan = k as f32 * 0.35 - 0.55;
        tone(&mut e, Patch { wave: 4, ratio: 1.0, index: 1.1, fd: 0.25, d: 0.5, s: 0.35, a: 0.002, r: 0.06, g: 0.15, pan, ..Default::default() }, 0.0, notes[(k) as usize], dur, 1.0);
        // Harder strikes excite more of the tine. The pickup rings on after the click.
        let mut bite = e.vel * e.vel;
        tone(&mut e, Patch { wave: 4, ratio: 6.93, index: 0.4 + bite, fd: 0.034, d: 0.066, s: 0.0, a: 0.0007, r: 0.02, g: 0.052, cut: 5400.0, pan: -pan, ..Default::default() }, 0.0, notes[(k) as usize], 0.1, 1.0);
        tone(&mut e, Patch { wave: 0, d: 0.17, s: 0.08, a: 0.009, r: 0.048, g: 0.042, pan: -pan, ..Default::default() }, 0.0, notes[(k) as usize] + 12.07, dur, 1.0)
    }
    show_chord(&mut e, t.clone());
    for i in 0..e.snd.frames() {
        let mut x = i as f32 / SR;
        let mut amp = (0.35 + 0.65 * (-x / 0.5f32).exp()) * (if x > dur { (-(x - dur) / 0.06f32).exp() } else { 1.0 });
        { let vel = e.vel; show(&mut e, "level", "", i, amp * vel) };
        show(&mut e, "brightness", "", i, 1.1 * (-x / 0.25f32).exp())
    }
    bands(&mut e, 0.45, true);
    let mut piano = retake_instruments::dxxx::play(t.clone(), retake_instruments::dxxx::epiano1());
    let mut organ = retake_instruments::hammondx::play(t.clone(), retake_instruments::hammondx::funky_click_stabs());
    let mut tine = layer(finish(e), piano, 0.44, 0.61);
    layer(tine, organ, 1.0, 0.20)
}


/// Glass bell. Two close modes beat against each other while the higher ones die away.
pub fn bell(t: Trigger) -> Sound {
    let mut dur = t.gate as f32;
    let mut e = start(t.clone(), dur + 0.5, CHORDS_GAIN);
    let mut m = hz_midi(t.frequency(523.25));
    tone(&mut e, Patch { wave: 4, ratio: 2.71, index: 1.24, fd: 0.052, d: 0.46, s: 0.08, a: 0.001, r: 0.10, g: 0.34, draw: true, ..Default::default() }, 0.0, m, dur, 1.0);
    let mut ratios = [1.006f32, 2.01, 2.72, 4.13, 6.79];
    let mut decay = [0.39f32, 0.26, 0.18, 0.095, 0.038];
    let mut gains = [0.105f32, 0.104, 0.088, 0.062, 0.038];
    for k in 0..ratios.len() as u64 {
        let mut pitch = m + 12.0 * (ratios[(k) as usize]).log2();
        let mut pan: f32 = if k % 2 == 0 { -0.48 } else { 0.48 };
        tone(&mut e, Patch { wave: 0, a: 0.002, d: decay[(k) as usize], s: 0.0, r: 0.085, g: gains[(k) as usize], pan, ..Default::default() }, 0.0, pitch, dur, 1.0)
    }
    bands(&mut e, 0.45, true);
    let mut strike = retake_instruments::prophetx::play(t.clone(), retake_instruments::prophetx::Patch {
        amp_release: 0.22, ..retake_instruments::prophetx::poly_mod_bell()
    });
    layer(finish(e), strike, 0.84, 0.89)
}


/// Saw walls that breathe. `rate` is the swells per beat; the filter moves between two cutoffs.
pub fn swell(t: Trigger) -> Sound { wall(t, 1.5, 650.0, 10000.0, 0.80, 0.0, 0.0) }

pub fn swell_short(t: Trigger) -> Sound { wall(t, 0.75, 700.0, 10000.0, 0.80, 0.0, 0.0) }

pub fn swell_fast(t: Trigger) -> Sound { wall(t, 3.0, 600.0, 11600.0, 0.80, 0.0, 0.0) }

pub fn swell_even(t: Trigger) -> Sound { wall(t, 1.0, 700.0, 9000.0, 0.85, 0.0, 0.0) }

pub fn swell_soft(t: Trigger) -> Sound { wall(t, 0.25, 500.0, 1700.0, 0.40, 0.0, 0.0) }

pub fn swell_last(t: Trigger) -> Sound { wall(t, 0.12, 400.0, 2600.0, 0.55, 0.0, 0.0) }

/// The two walls of the build lose their floor before the drop.
pub fn build1(t: Trigger) -> Sound { wall(t, 0.25, 300.0, 2200.0, 0.55, 90.0, 460.0) }

pub fn build2(t: Trigger) -> Sound { wall(t, 0.5, 700.0, 6000.0, 0.60, 460.0, 1300.0) }


pub(crate) fn wall(t: Trigger, rate: f32, lo: f32, hi: f32, g: f32, cut0: f32, cut1: f32) -> Sound {
    let mut dur = t.gate as f32;
    let mut e = start(t.clone(), dur, CHORDS_GAIN);
    let mut notes = notes_of(t.clone());
    saws(&mut e, 0.0, dur, &notes, rate, lo, hi, g);
    show_chord(&mut e, t.clone());
    if cut0 > 0.0 { lift(&mut e, cut0, cut1) }
    bands(&mut e, 0.45, true);
    finish(e)
}


/// Noise that rises through the note.
pub fn riser(t: Trigger) -> Sound {
    let mut dur = t.gate as f32;
    let mut e = start(t.clone(), dur, CHORDS_GAIN);
    noise_sweep(&mut e, 0.0, dur, 500.0, 10000.0, 0.22, true);
    finish(e)
}


/// A wall of saws that breathes: level and filter follow one tempo-locked swell.
pub(crate) fn saws(e: &mut Eng, t: f32, dur: f32, notes: &[f32], rate: f32, lo: f32, hi: f32, g: f32) {
    let mut i0 = at(t);
    let mut n = at(dur);
    let mut v = notes.len() as u64 * 7;
    let mut ph: Vec<f32> = vec_filled::<f32>(v, 0.0);
    let mut dt: Vec<f32> = vec_filled::<f32>(v, 0.0);
    let mut gl: Vec<f32> = vec_filled::<f32>(v, 0.0);
    let mut gr: Vec<f32> = vec_filled::<f32>(v, 0.0);
    for k in 0..v {
        let mut u = (k % 7) as f32 / 3.0 - 1.0;
        ph[(k) as usize] = rnd(&mut e.seed) * 0.5 + 0.5;
        dt[(k) as usize] = mtof(notes[(k / 7) as usize] + u * 0.15) / SR;
        let mut pan = u * (if (k % 7) % 2 == 0 { 0.95 } else { -0.95 });
        // The middle saw of each note carries the pitch, dead centre.
        let mut a: f32 = if k % 7 == 3 { 1.3 } else { 0.75 };
        gl[(k) as usize] = a * ((pan + 1.0f32) * 0.785398f32).cos();
        gr[(k) as usize] = a * ((pan + 1.0f32) * 0.785398f32).sin();
    }
    let mut a = Svf { ..Default::default() };
    let mut b = Svf { ..Default::default() };
    let mut ha = Svf { ..Default::default() };
    let mut hb = Svf { ..Default::default() };
    let mut ca = Clip { ..Default::default() };
    let mut cb = Clip { ..Default::default() };
    let mut gh = svg(210.0);
    let mut gc: f32 = 0.1;
    let mut am: f32 = 0.0;
    let mut w: f32 = 0.0;
    let mut nr = g / (v as f32).sqrt();
    for i in 0..n {
        let mut x = i as f32 / SR;
        if i % 16 == 0 {
            w = 0.5 - 0.5 * (TAU * (x / BEAT * rate + 0.18f32)).cos();
            let mut top = (hi).min(8200.0f32);
            gc = svg(lo * (top / lo).powf(w));
            am = 0.22 + 0.78 * w;
        }
        let mut l: f32 = 0.0;
        let mut r: f32 = 0.0;
        for k in 0..v {
            let mut q = ph[(k) as usize] + dt[(k) as usize];
            if q >= 1.0 { q -= 1.0 };
            ph[(k) as usize] = q;
            // Keep the centre solid. The two outside voices bloom an octave up.
            let mut y = saw(q, dt[(k) as usize]);
            if k % 7 == 0 || k % 7 == 6 {
                let mut shimmer = 0.36 * w * w;
                y = y * (1.0 - shimmer) + saw(wrap1(q * 2.0), dt[(k) as usize] * 2.0) * shimmer;
            }
            l += y * gl[(k) as usize];
            r += y * gr[(k) as usize];
        }
        a.tick(l * nr, gc, 0.9);
        b.tick(r * nr, gc, 0.9);
        ha.tick(ca.tick(a.lp * 1.3), gh, 1.4);
        hb.tick(cb.tick(b.lp * 1.3), gh, 1.4);
        let mut en = am * (1.0f32).min((x / 0.004f32).min((dur - x) / 0.025f32));
        { let vel = e.vel; show(e, "level", "", i, en * vel) };
        show(e, "cutoff", "Hz", i, (gc).atan() * SR / 3.14159265);
        show(e, "swell", "", i, w);
        e.put(i0 + i, ha.hp * en, hb.hp * en)
    }
}

/// Filtered noise that rises (or falls) between two cutoffs.
pub(crate) fn noise_sweep(e: &mut Eng, t: f32, dur: f32, f0: f32, f1: f32, g: f32, up: bool) {
    let mut i0 = at(t);
    let mut n = at(dur);
    let mut a = Svf { ..Default::default() };
    let mut b = Svf { ..Default::default() };
    let mut c: f32 = 0.1;
    for i in 0..n {
        let mut u = i as f32 / n as f32;
        if i % 32 == 0 { c = svg(f0 * (f1 / f0).powf(u)) };
        a.tick(rnd(&mut e.seed), c, 0.5);
        b.tick(rnd(&mut e.seed), c, 0.5);
        let mut en = if up { u * u } else { (1.0 - u) * (1.0 - u) };
        { let vel = e.vel; show(e, "level", "", i, en * vel) };
        show(e, "cutoff", "Hz", i, (c).atan() * SR / 3.14159265);
        e.put(i0 + i, a.bp * en * g, b.bp * en * g)
    }
}




