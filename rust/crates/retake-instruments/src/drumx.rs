#![allow(unused_mut, unused_variables, unused_assignments, dead_code, non_snake_case, unused_parens, unused_imports)]
use retake_engine::{Rng, Sound, Trigger};
use crate::*;

fn vec_filled<T: Clone>(n: u64, v: T) -> Vec<T> {
    vec![v; n as usize]
}


// Pure Blood port of NodeTool's DRUMX (Synthesized Multi-Voice Drum Machine):
// - Kick: 8-mode Bessel circular membrane with amplitude-dependent nonlinear tension
//   (f = f0 * sqrt(1 + k*E)), Helmholtz air cavity, resonant front head, maple shell modes & beater click
// - Snare: 8-mode batter membrane + punchy shell fundamental + ring/rimshot + 4-mode resonant head
//   + multi-band steel snare wire rattle + crisp wood stick crack
// - Clap: 5-hand micro-flammed palm-cavity & skin-slap stereo burst + diffused clap tail
// - Tom: 8-mode pitched nonlinear circular membrane + coupled resonant bottom head + shell wood modes
// - Closed & Open Hi-Hat: 10-mode inharmonic B20 bronze plate cluster + metallic sizzle + allpass wash
// - Ride & Crash Cymbal: 18-mode 3-tier B20 bronze plate with von Karman shimmer cascade + stick ping

/// Common per-voice shaping parameters (matching NodeTool DRUMX VoiceParams).
#[derive(Clone, Copy, Debug)]
pub struct VoicePatch {
    pub tune: f64,
    pub decay: f64,
    pub tone: f64,
    pub body: f64,
    pub snap: f64,
    pub pitch_env: f64,
    pub pan: f64,
    pub level: f64,
}
impl Default for VoicePatch {
    fn default() -> Self {
        Self {
            tune: 0.0,
            decay: 0.50,
            tone: 0.50,
            body: 0.60,
            snap: 0.55,
            pitch_env: 0.45,
            pan: 0.0,
            level: 0.42,
        }
    }
}


// --- Factory Drum Presets ---

pub fn kick_acoustic() -> VoicePatch { VoicePatch { tune: 0.0, decay: 0.48, tone: 0.46, body: 0.68, snap: 0.58, pitch_env: 0.42, level: 0.44, ..Default::default() } }

pub fn kick_punchy_808() -> VoicePatch { VoicePatch { tune: -3.0, decay: 0.78, tone: 0.20, body: 0.85, snap: 0.25, pitch_env: 0.62, level: 0.44, ..Default::default() } }

pub fn snare_maple() -> VoicePatch { VoicePatch { tune: 0.0, decay: 0.46, tone: 0.52, body: 0.74, snap: 0.60, pitch_env: 0.40, level: 0.40, ..Default::default() } }

pub fn snare_tight_funk() -> VoicePatch { VoicePatch { tune: 3.5, decay: 0.28, tone: 0.68, body: 0.62, snap: 0.78, pitch_env: 0.55, level: 0.40, ..Default::default() } }

pub fn clap_studio() -> VoicePatch { VoicePatch { tune: 0.0, decay: 0.44, tone: 0.56, body: 0.55, snap: 0.50, pitch_env: 0.55, level: 0.36, ..Default::default() } }

pub fn tom_floor() -> VoicePatch { VoicePatch { tune: -4.0, decay: 0.62, tone: 0.38, body: 0.72, snap: 0.45, pitch_env: 0.45, pan: 0.30, level: 0.40, ..Default::default() } }

pub fn tom_mid() -> VoicePatch { VoicePatch { tune: 2.0, decay: 0.50, tone: 0.46, body: 0.65, snap: 0.50, pitch_env: 0.42, pan: -0.15, level: 0.40, ..Default::default() } }

pub fn tom_high() -> VoicePatch { VoicePatch { tune: 7.0, decay: 0.42, tone: 0.54, body: 0.58, snap: 0.55, pitch_env: 0.40, pan: -0.35, level: 0.38, ..Default::default() } }

pub fn hat_closed_crisp() -> VoicePatch { VoicePatch { tune: 0.0, decay: 0.24, tone: 0.62, body: 0.40, snap: 0.65, pitch_env: 0.35, pan: -0.22, level: 0.30, ..Default::default() } }

pub fn hat_open_wash() -> VoicePatch { VoicePatch { tune: 0.0, decay: 0.65, tone: 0.66, body: 0.55, snap: 0.55, pitch_env: 0.50, pan: -0.22, level: 0.30, ..Default::default() } }

pub fn crash_bronze() -> VoicePatch { VoicePatch { tune: 0.0, decay: 0.72, tone: 0.64, body: 0.85, snap: 0.50, pitch_env: 0.65, pan: 0.28, level: 0.30, ..Default::default() } }

pub fn ride_ping() -> VoicePatch { VoicePatch { tune: 2.0, decay: 0.58, tone: 0.68, body: 0.22, snap: 0.78, pitch_env: 0.40, pan: 0.32, level: 0.30, ..Default::default() } }


// --- Shared Modal & Exciter Primitives ---

#[derive(Clone, Copy, Debug)]
pub struct Modal {
    pub re: f64,
    pub im: f64,
    pub r: f64,
    pub cos_w: f64,
    pub sin_w: f64,
    pub weight: f64,
}
impl Default for Modal {
    fn default() -> Self {
        Self {
            re: 0.0,
            im: 0.0,
            r: 0.999,
            cos_w: 1.0,
            sin_w: 0.0,
            weight: 1.0,
        }
    }
}


impl Modal {
    pub(crate) fn new(freq_hz: f64, decay_sec: f64, weight: f64) -> Modal {
    let mut f = (freq_hz).clamp(20.0f64, 18000.0f64);
    let mut w = crate::TAU * f * crate::INV_RATE;
    let mut r = (-6.907755 / ((decay_sec).max(0.004f64) * crate::RATE)).exp();
    Modal { re: 0.0, im: 0.0, r, cos_w: w.cos(), sin_w: w.sin(), weight, ..Default::default() }
}
}


impl Modal {
    #[inline]
    pub(crate) fn set_freq(&mut self, freq_hz: f64) {
        let mut m = self;
    let mut f = (freq_hz).clamp(20.0f64, 18000.0f64);
    let mut w = crate::TAU * f * crate::INV_RATE;
    m.cos_w = w.cos();
    m.sin_w = w.sin();
}
}


impl Modal {
    #[inline]
    pub(crate) fn tick(&mut self, drive: f64) -> f64 {
        let mut m = self;
    let mut x = m.re + drive;
    let mut next_re = m.r * (x * m.cos_w - m.im * m.sin_w);
    let mut next_im = m.r * (x * m.sin_w + m.im * m.cos_w);
    m.re = crate::flush_denormal(next_re);
    m.im = crate::flush_denormal(next_im);
    m.im * m.weight
}
}


impl Modal {
    #[inline]
    pub(crate) fn energy(&self) -> f64 {
        let mut m = self;
    m.re * m.re + m.im * m.im
}
}


/// Approximate Bessel J_m(x) for circular drumhead strike-position modal weights.
pub(crate) fn bessel_j(m: i64, x: f64) -> f64 {
    let mut hx = 0.5 * x;
    let mut term: f64 = 1.0;
    for k in 1..=m { term *= hx / k as f64 };
    let mut sum = term;
    let mut x2 = -hx * hx;
    for k in 1..=12i64 {
        term *= x2 / (k * (k + m)) as f64;
        sum += term;
        if term.abs() < 1.0e-5 { break }
    }
    sum
}


/// First-order allpass diffuser for snare wires and cymbal wash.
#[derive(Clone, Copy, Debug)]
pub struct Allpass1 {
    pub a: f64,
    pub z: f64,
}
impl Default for Allpass1 {
    fn default() -> Self {
        Self {
            a: 0.5,
            z: 0.0,
        }
    }
}


impl Allpass1 {
    #[inline]
    pub(crate) fn tick(&mut self, x: f64) -> f64 {
        let mut ap = self;
    let mut y = -ap.a * x + ap.z;
    ap.z = crate::flush_denormal(x + ap.a * y);
    y
}
}


pub(crate) fn pan_gains(pan: f64) -> (f64, f64) {
    let mut p = (pan).clamp(-1.0f64, 1.0f64);
    let mut ang = (p * 0.5 + 0.5) * (crate::PI * 0.5);
    (ang.cos() * 1.41421356, ang.sin() * 1.41421356)
}


// --- 1. KICK DRUM ---

pub fn kick(t: Trigger, p: VoicePatch) -> Sound {
    let mut rng = Rng::new(t.seed);
    let mut vel = (t.gain).clamp(0.15f64, 1.15f64);
    let mut decay_sec = ((0.15) + ((0.78) - (0.15)) * (p.decay * p.decay * 0.55 + p.decay * 0.45));
    let mut out = Sound::new_capped(decay_sec + 0.08, t.max_frames);
    let mut n_frames = out.frames();

    let mut base_f0 = if t.hz.is_empty() { 50.0 } else { t.hz[(0) as usize] };
    let mut f0 = (base_f0 * (p.tune / 12.0f64).exp2()).clamp(28.0f64, 118.0f64);
    let mut tension_k = ((1.2) + ((9.5) - (1.2)) * (p.pitch_env * p.pitch_env * 0.45 + p.pitch_env * 0.55));
    let mut strike_r = (((0.10) + ((0.30) - (0.10)) * (p.tone))).clamp(0.05f64, 0.48f64);

    // 8 circular Bessel modes
    let mut ratios: [f64; 8] = [1.0, 1.5933, 2.1355, 2.2954, 2.6531, 2.9173, 3.1555, 3.5001];
    let mut orders: [i64; 8] = [0, 1, 2, 0, 3, 1, 4, 2];
    let mut alphas: [f64; 8] = [2.4048, 3.8317, 5.1356, 5.5201, 6.3802, 7.0156, 7.5883, 8.4172];
    let mut damps: [f64; 8] = [1.0, 1.22, 1.48, 1.55, 1.80, 2.05, 2.30, 2.65];

    let mut base_freqs: [f64; 8] = [50.0; 8];
    let mut modes: [Modal; 8] = [Modal { ..Default::default() }; 8];
    let mut w_sum: f64 = 0.0;
    let mut weights: [f64; 8] = [0.0; 8];
    for k in 0..8u64 {
        let mut rt = ratios[(k) as usize] * (if k > 0 { (1.0 + 0.014 * ratios[(k) as usize] * ratios[(k) as usize]).sqrt() } else { 1.0 });
        base_freqs[(k) as usize] = (f0 * rt).clamp(22.0f64, 18000.0f64);
        let mut jv = bessel_j(orders[(k) as usize], alphas[(k) as usize] * strike_r);
        let mut bs = if k == 0 { 2.8 } else { 1.0 / (ratios[(k) as usize]).powf(0.72f64) };
        weights[(k) as usize] = jv * bs;
        w_sum += weights[(k) as usize].abs();
    }
    let mut norm = 1.0 / (1.25f64).max(w_sum * 0.52f64);
    for k in 0..8u64 {
        modes[(k) as usize] = Modal::new(base_freqs[(k) as usize], decay_sec / (damps[(k) as usize]).powf(1.12f64), weights[(k) as usize] * norm);
    }

    let mut res_f0 = (f0 * ((1.03) + ((1.08) - (1.03)) * (p.body))).clamp(30.0f64, 130.0f64);
    let mut res0 = Modal::new(res_f0, decay_sec * ((0.70) + ((1.10) - (0.70)) * (p.body)), 1.0);
    let mut cavity = Modal::new((f0 * 2.15f64).clamp(65.0f64, 320.0f64), ((0.055) + ((0.135) - (0.055)) * (p.body)), 0.46 + 0.40 * p.body);
    let mut shell1 = Modal::new((f0 * 2.92f64).clamp(90.0f64, 600.0f64), ((0.045) + ((0.11) - (0.045)) * (p.body)), 0.24 + 0.24 * p.body);

    let mut beater_ms = ((2.85) + ((0.85) - (2.85)) * (p.tone));
    let mut beater_len = (8.0f64).max(beater_ms * 0.001f64 * crate::RATE);
    let mut click_bp = crate::Biquad { ..Default::default() };
    click_bp.set_bandpass((((1150.0) + ((4400.0) - (1150.0)) * (p.tone))).clamp(600.0f64, 7500.0f64), 1.25);
    let mut noise_lp = crate::OnePole::new(9500.0);
    let mut sub_lp = crate::Biquad { ..Default::default() };
    sub_lp.set_lowpass((f0 * 4.2f64).clamp(140.0f64, 420.0f64), 0.707);

    let mut click_env = vel;
    let mut click_dec = (-1.0 / (((0.008) + ((0.0023) - (0.008)) * (p.tone)) * crate::RATE)).exp();
    let mut energy_smooth: f64 = 0.0;
    let mut e_coeff = (-1.0 / (0.0005 * crate::RATE)).exp();
    let mut cav_spring = crate::TAU * f0 * crate::INV_RATE * ((0.08) + ((0.20) - (0.08)) * (p.body));
    let mut pg = pan_gains(p.pan);

    for i in 0..n_frames {
        // Half-sine Hunt-Crossley-shaped beater pulse
        let mut beat_f = if (i as f64) < beater_len {
            let mut u = i as f64 / beater_len;
            let mut s = (crate::PI * u).sin();
            s * s * vel * (0.9 + 0.8 * p.tone)
        } else {
            0.0
        };
        let mut beat_imp = beat_f * (18.0 / beater_len);

        // Nonlinear tension stretch f = f0 * sqrt(1 + k * E) updated every 4 samples
        let mut inst_e = modes[(0) as usize].energy() + 0.45 * modes[(1) as usize].energy() + 0.30 * modes[(2) as usize].energy();
        energy_smooth = crate::flush_denormal(energy_smooth * e_coeff + (1.0 - e_coeff) * inst_e);
        let mut stretch = (3.8f64).min((1.0 + tension_k * (energy_smooth).min(5.0f64)).sqrt());
        if i % 4 == 0 && tension_k > 0.01 {
            for k in 0..8u64 {
                let mut ms = if k == 0 { stretch } else { 1.0 + (stretch - 1.0) / (1.0 + 0.12 * k as f64) };
                modes[(k) as usize].set_freq(base_freqs[(k) as usize] * ms)
            }
        }

        // Bidirectional air-cavity coupling between batter & resonant head
        let mut cav_diff = modes[(0) as usize].im - res0.im;
        let mut couple = cav_diff * cav_spring;
        modes[(0) as usize].re -= couple * 0.45;
        res0.re += couple * 0.85;

        let mut mem_sum: f64 = 0.0;
        for k in 0..8u64 { mem_sum += modes[(k) as usize].tick(beat_imp * 0.95) };
        let mut r_out = res0.tick(beat_imp * 0.14);
        let mut cav_out = cavity.tick(cav_diff * cav_spring * 1.6 + beat_imp * 0.55);
        let mut sh_out = shell1.tick(beat_imp * 0.48);

        let mut n = noise_lp.lp(rng.noise());
        let mut click_sig = click_bp.process(beat_f * 0.82 + n * click_env * 0.35) * (0.20 + 1.05 * p.snap);
        click_env = crate::flush_denormal(click_env * click_dec);

        let mut mono_low = sub_lp.process(modes[(0) as usize].im * 0.88 + res0.im * (0.26 + 0.36 * p.body));
        let mut mixed = (mono_low * (0.68 + 0.30 * p.body) + mem_sum * 0.34 + r_out * 0.16 + cav_out * 0.32 + sh_out * 0.24 + click_sig * 0.55) * 0.24;

        let mut raw = mixed * p.level * t.gain;
        let mut yl = crate::soft_knee_limit(raw * pg.0, 0.44, 0.58);
        let mut yr = crate::soft_knee_limit(raw * pg.1, 0.44, 0.58);
        out.set(i, yl, yr);
        out.trace("pitch", "Hz", i, f0 * stretch);
        out.trace("level", "", i, (1.0f64).min((inst_e.sqrt() + click_env * 0.4f64) * t.gain))
    }
    out
}


// --- 2. SNARE DRUM ---

pub fn snare(t: Trigger, p: VoicePatch) -> Sound {
    let mut rng = Rng::new(t.seed);
    let mut vel = (t.gain).clamp(0.15f64, 1.15f64);
    let mut decay_sec = ((0.11) + ((0.52) - (0.11)) * (p.decay));
    let mut out = Sound::new_capped(decay_sec + 0.10, t.max_frames);
    let mut n_frames = out.frames();

    let mut base_f0 = if t.hz.is_empty() { 185.0 } else { t.hz[(0) as usize] };
    let mut f0 = (base_f0 * (p.tune / 12.0f64).exp2()).clamp(85.0f64, 420.0f64);
    let mut strike_r = (((0.14) + ((0.65) - (0.14)) * (p.tone))).clamp(0.08f64, 0.86f64);

    let mut ratios: [f64; 8] = [1.0, 1.5933, 2.1355, 2.2954, 2.6531, 2.9173, 3.1555, 3.5001];
    let mut orders: [i64; 8] = [0, 1, 2, 0, 3, 1, 4, 2];
    let mut alphas: [f64; 8] = [2.4048, 3.8317, 5.1356, 5.5201, 6.3802, 7.0156, 7.5883, 8.4172];
    let mut damps: [f64; 8] = [1.0, 1.22, 1.48, 1.55, 1.80, 2.05, 2.30, 2.65];

    let mut modes: [Modal; 8] = [Modal { ..Default::default() }; 8];
    for k in 0..8u64 {
        let mut f = (f0 * ratios[(k) as usize] * (1.0f64 + 0.022f64 * ratios[(k) as usize] * ratios[(k) as usize]).sqrt()).clamp(80.0f64, 14000.0f64);
        let mut w = bessel_j(orders[(k) as usize], alphas[(k) as usize] * strike_r) / (ratios[(k) as usize]).powf(0.72f64);
        modes[(k) as usize] = Modal::new(f, decay_sec * 0.72 / damps[(k) as usize], w * 0.55);
    }
    let mut ring1 = Modal::new(f0 * 1.62, decay_sec * 0.75, 0.22 + 0.35 * p.pitch_env);
    let mut ring2 = Modal::new(f0 * 2.41, decay_sec * 0.55, 0.16 + 0.25 * p.pitch_env);
    let mut rim1 = Modal::new(1180.0 * (p.tune / 24.0f64).exp2(), 0.024, 0.28 * p.snap);
    let mut rim2 = Modal::new(1940.0 * (p.tune / 24.0f64).exp2(), 0.020, 0.22 * p.snap);

    // Snare wire filters (capped safely under 11 kHz for smooth top end)
    let mut wire_lp_l = crate::OnePole::new(10500.0);
    let mut wire_lp_r = crate::OnePole::new(10500.0);
    let mut wire_bp1 = crate::Biquad { ..Default::default() }; wire_bp1.set_bandpass(((1900.0) + ((3800.0) - (1900.0)) * (p.tone)), 0.78);
    let mut wire_bp2 = crate::Biquad { ..Default::default() }; wire_bp2.set_bandpass(((4200.0) + ((7800.0) - (4200.0)) * (p.tone)), 0.85);
    let mut wire_hp = crate::Biquad { ..Default::default() }; wire_hp.set_highpass(((1300.0) + ((2200.0) - (1300.0)) * (p.tone)), 0.707);
    let mut crack_bp = crate::Biquad { ..Default::default() }; crack_bp.set_bandpass(((1700.0) + ((4400.0) - (1700.0)) * (p.snap)), 1.10);
    let mut ap0 = Allpass1 { a: 0.58, ..Default::default() };
    let mut ap1 = Allpass1 { a: -0.51, ..Default::default() };
    let mut ap2 = Allpass1 { a: 0.43, ..Default::default() };

    let mut stick_len = (6.0f64).max(((1.2f64) + ((0.5f64) - (1.2f64)) * (p.tone)) * 0.001f64 * crate::RATE);
    let mut body_phase: f64 = 0.0;
    let mut body_env = vel;
    let mut body_dec = (-6.907755 / (((0.055) + ((0.18) - (0.055)) * (p.decay)) * crate::RATE)).exp();
    let mut body_p_env: f64 = 1.0;
    let mut body_p_dec = (-1.0 / (0.0085 * crate::RATE)).exp();
    let mut wire_env = vel;
    let mut wire_dec = (-6.907755 / (decay_sec * ((0.75) + ((1.15) - (0.75)) * (p.body)) * crate::RATE)).exp();
    let mut crack_env = vel;
    let mut crack_dec = (-1.0 / (((0.0052) + ((0.0019) - (0.0052)) * (p.snap)) * crate::RATE)).exp();
    let mut pg = pan_gains(p.pan);

    for i in 0..n_frames {
        let mut stick = if (i as f64) < stick_len {
            let mut u = i as f64 / stick_len;
            (crate::PI * u).sin() * vel
        } else {
            0.0
        };
        let mut imp = stick * (10.0 / stick_len);

        let mut mem: f64 = 0.0;
        for k in 0..8u64 { mem += modes[(k) as usize].tick(imp * 0.75) };
        let mut ring = ring1.tick(imp * 0.42) + ring2.tick(imp * 0.35);
        let mut rim = rim1.tick(imp * 0.80) + rim2.tick(imp * 0.70);

        let mut inst_bf = f0 * (1.0 + 0.24 * body_p_env);
        body_phase = crate::wrap_phase(body_phase + inst_bf * crate::INV_RATE);
        let mut thump = (crate::TAU * body_phase).sin() * body_env * 0.42;
        body_env = crate::flush_denormal(body_env * body_dec);
        body_p_env = crate::flush_denormal(body_p_env * body_p_dec);

        // Coiled steel snare wire rattle modulated by membrane energy + broadband noise
        let mut n_l = wire_lp_l.lp(rng.noise());
        let mut n_r = wire_lp_r.lp(rng.noise());
        let mut n_m = 0.5 * (n_l + n_r);
        let mut rattle_mod = 0.65 + 0.35 * (1.0f64).min((mem.abs() + thump.abs()) * 2.5f64);
        let mut w_raw = n_m * wire_env * rattle_mod;
        let mut w_diff = ap2.tick(ap1.tick(ap0.tick(w_raw)));
        let mut w_sig = (wire_bp1.process(w_diff) * 0.72 + wire_bp2.process(w_raw) * 0.80 + wire_hp.process(w_diff) * 0.45) * (0.14 + 0.82 * p.body);
        let mut w_side = (n_l - n_r) * wire_env * 0.08 * p.body;
        wire_env = crate::flush_denormal(wire_env * wire_dec);

        let mut crack = crack_bp.process(stick * 0.55 + n_m * crack_env * 0.35) * (0.25 + 0.75 * p.snap);
        crack_env = crate::flush_denormal(crack_env * crack_dec);

        let mut core = (mem * 0.52 + thump * 0.65 + ring * 0.26 + rim * 0.30 + crack * 0.42) * 0.42;
        let mut yl = crate::soft_knee_limit((core + w_sig * 0.40 + w_side) * p.level * t.gain * pg.0, 0.44, 0.58);
        let mut yr = crate::soft_knee_limit((core + w_sig * 0.40 - w_side) * p.level * t.gain * pg.1, 0.44, 0.58);
        out.set(i, yl, yr);
        out.trace("level", "", i, (1.0f64).min((body_env * 0.5f64 + wire_env * 0.5f64) * t.gain))
    }
    out
}


// --- 3. MULTI-HAND CLAP ---

pub fn clap(t: Trigger, p: VoicePatch) -> Sound {
    let mut rng = Rng::new(t.seed);
    let mut vel = (t.gain).clamp(0.15f64, 1.15f64);
    let mut tail_sec = ((0.09) + ((0.46) - (0.09)) * (p.decay));
    let mut spread_ms = ((4.5) + ((22.0) - (4.5)) * (p.snap));
    let mut out = Sound::new_capped(tail_sec + spread_ms * 0.002 + 0.04, t.max_frames);
    let mut n_frames = out.frames();

    let mut tune_r = (p.tune * 0.7f64 / 12.0f64).exp2();
    let mut offsets: [f64; 5] = [0.0, 0.34, 0.67, 0.96, 1.18];
    let mut pans: [f64; 5] = [-0.42, 0.36, -0.18, 0.48, 0.0];
    let mut ratios: [f64; 5] = [0.88, 1.08, 0.96, 1.15, 1.00];
    let mut delays: [u64; 5] = [0; 5];
    let mut h_env: [f64; 5] = [0.0; 5];
    let mut h_dec: [f64; 5] = [0.99; 5];
    let mut h_gain: [f64; 5] = [0.7; 5];
    let mut h_pan: [f64; 5] = [0.0; 5];
    let mut cav_bp: [crate::Biquad; 5] = [crate::Biquad { ..Default::default() }; 5];
    let mut skin_bp: [crate::Biquad; 5] = [crate::Biquad { ..Default::default() }; 5];

    for k in 0..5u64 {
        let mut jit = if k == 0 { 0.0 } else { rng.noise() * spread_ms * 0.16 };
        let mut off = (0.0f64).max(offsets[(k) as usize] * spread_ms + jit);
        delays[(k) as usize] = (off * 0.001 * crate::RATE) as u64;
        h_gain[(k) as usize] = if k == 4 { 0.92 } else { 0.55 + 0.22 * rng.unit() };
        h_pan[(k) as usize] = (pans[(k) as usize] * (0.35f64 + 0.55f64 * p.snap)).clamp(-0.85f64, 0.85f64);
        let mut palm_ms = ((7.5) + ((16.0) - (7.5)) * (p.body)) * (1.0 + 0.10 * rng.noise());
        h_dec[(k) as usize] = (-1.0 / (palm_ms * 0.001 * crate::RATE)).exp();
        let mut cav_hz = (((820.0) + ((1440.0) - (820.0)) * (p.tone)) * ratios[(k) as usize] * tune_r).clamp(450.0f64, 3200.0f64);
        let mut sk_hz = (((1800.0) + ((5200.0) - (1800.0)) * (p.tone)) * ratios[(k) as usize] * tune_r).clamp(1000.0f64, 9200.0f64);
        cav_bp[(k) as usize].set_bandpass(cav_hz, ((1.6) + ((3.0) - (1.6)) * (p.body)));
        skin_bp[(k) as usize].set_bandpass(sk_hz, 1.15)
    }

    let mut tail_delay = delays[(3) as usize];
    let mut tail_env: f64 = 0.0;
    let mut tail_dec = (-6.907755 / (tail_sec * crate::RATE)).exp();
    let mut tail_bp = crate::Biquad { ..Default::default() }; tail_bp.set_bandpass((((1050.0) + ((2600.0) - (1050.0)) * (p.tone)) * tune_r).clamp(600.0f64, 5500.0f64), 0.85);
    let mut tail_hp_l = crate::Biquad { ..Default::default() }; tail_hp_l.set_highpass(380.0, 0.707);
    let mut tail_hp_r = crate::Biquad { ..Default::default() }; tail_hp_r.set_highpass(380.0, 0.707);
    let mut hand_lp: [crate::OnePole; 5] = [crate::OnePole::new(10200.0); 5];
    let mut tail_lp_l = crate::OnePole::new(10200.0);
    let mut tail_lp_r = crate::OnePole::new(10200.0);
    let mut pg = pan_gains(p.pan);

    for i in 0..n_frames {
        let mut sum_l: f64 = 0.0;
        let mut sum_r: f64 = 0.0;
        let mut env_sum: f64 = 0.0;

        for k in 0..5u64 {
            if i == delays[(k) as usize] { h_env[(k) as usize] = vel * h_gain[(k) as usize] };
            if h_env[(k) as usize] > 1.0e-5 {
                let mut n = hand_lp[(k) as usize].lp(rng.noise());
                let mut sig = cav_bp[(k) as usize].process(n * h_env[(k) as usize]) * (1.25 + 1.35 * p.body) + skin_bp[(k) as usize].process(n * h_env[(k) as usize]) * (0.85 + 1.0 * p.tone);
                let mut pl = 0.5 * (1.0 - h_pan[(k) as usize]) * 1.45;
                let mut pr = 0.5 * (1.0 + h_pan[(k) as usize]) * 1.45;
                sum_l += sig * pl;
                sum_r += sig * pr;
                env_sum += h_env[(k) as usize] * 0.25;
                h_env[(k) as usize] = crate::flush_denormal(h_env[(k) as usize] * h_dec[(k) as usize]);
            }
        }
        if i == tail_delay { tail_env = vel * (0.68 + 0.52 * p.pitch_env) };
        if tail_env > 1.0e-5 {
            let mut nl = tail_lp_l.lp(rng.noise());
            let mut nr = tail_lp_r.lp(rng.noise());
            let mut tc = tail_bp.process(0.5 * (nl + nr) * tail_env);
            let mut ta_l = tail_hp_l.process(nl * tail_env);
            let mut ta_r = tail_hp_r.process(nr * tail_env);
            let mut sa = 0.55 + 0.70 * p.pitch_env;
            sum_l += (tc * 0.95 + ta_l * 0.25) * sa;
            sum_r += (tc * 0.95 + ta_r * 0.25) * sa;
            env_sum += tail_env * 0.6;
            tail_env = crate::flush_denormal(tail_env * tail_dec);
        }

        let mut yl = crate::soft_knee_limit(sum_l * 0.55 * p.level * t.gain * pg.0, 0.44, 0.58);
        let mut yr = crate::soft_knee_limit(sum_r * 0.55 * p.level * t.gain * pg.1, 0.44, 0.58);
        out.set(i, yl, yr);
        out.trace("level", "", i, (1.0f64).min(env_sum * t.gain))
    }
    out
}


// --- 4. PITCHED TOM ---

pub fn tom(t: Trigger, p: VoicePatch) -> Sound {
    let mut rng = Rng::new(t.seed);
    let mut vel = (t.gain).clamp(0.15f64, 1.15f64);
    let mut decay_sec = ((0.18) + ((0.85) - (0.18)) * (p.decay));
    let mut out = Sound::new_capped(decay_sec + 0.08, t.max_frames);
    let mut n_frames = out.frames();

    let mut base_f0 = if t.hz.is_empty() { 95.0 } else { t.hz[(0) as usize] };
    let mut f0 = (base_f0 * (p.tune / 12.0f64).exp2()).clamp(45.0f64, 340.0f64);
    let mut tension_k = ((0.25) + ((2.2) - (0.25)) * (p.pitch_env));
    let mut strike_r = (((0.15) + ((0.55) - (0.15)) * (p.tone))).clamp(0.08f64, 0.84f64);

    let mut ratios: [f64; 8] = [1.0, 1.5933, 2.1355, 2.2954, 2.6531, 2.9173, 3.1555, 3.5001];
    let mut orders: [i64; 8] = [0, 1, 2, 0, 3, 1, 4, 2];
    let mut alphas: [f64; 8] = [2.4048, 3.8317, 5.1356, 5.5201, 6.3802, 7.0156, 7.5883, 8.4172];
    let mut damps: [f64; 8] = [1.0, 1.22, 1.48, 1.55, 1.80, 2.05, 2.30, 2.65];

    let mut base_freqs: [f64; 8] = [95.0; 8];
    let mut modes: [Modal; 8] = [Modal { ..Default::default() }; 8];
    for k in 0..8u64 {
        base_freqs[(k) as usize] = (f0 * ratios[(k) as usize] * (1.0f64 + 0.018f64 * ratios[(k) as usize] * ratios[(k) as usize]).sqrt()).clamp(40.0f64, 16000.0f64);
        let mut w = bessel_j(orders[(k) as usize], alphas[(k) as usize] * strike_r) * (if k == 0 { 1.85 } else { 1.0 / (ratios[(k) as usize]).powf(0.72f64) });
        modes[(k) as usize] = Modal::new(base_freqs[(k) as usize], decay_sec / (damps[(k) as usize]).powf(1.1f64), w * 0.45);
    }
    let mut res0 = Modal::new(f0 * ((1.02) + ((1.07) - (1.02)) * (p.body)), decay_sec * ((0.85) + ((1.15) - (0.85)) * (p.body)), 0.65);
    let mut shell = Modal::new(f0 * 2.28, decay_sec * 0.30, 0.22 + 0.22 * p.body);

    let mut stick_len = (6.0f64).max(((1.55f64) + ((0.62f64) - (1.55f64)) * (p.snap)) * 0.001f64 * crate::RATE);
    let mut stick_bp = crate::Biquad { ..Default::default() }; stick_bp.set_bandpass((f0 * 8.5f64 + 950.0f64).clamp(850.0f64, 6500.0f64), 1.25);
    let mut noise_lp = crate::OnePole::new(9500.0);
    let mut stick_env = vel;
    let mut stick_dec = (-1.0 / (0.0052 * crate::RATE)).exp();
    let mut e_smooth: f64 = 0.0;
    let mut e_coeff = (-1.0 / (0.0005 * crate::RATE)).exp();
    let mut pg = pan_gains(p.pan);

    for i in 0..n_frames {
        let mut sf = if (i as f64) < stick_len {
            let mut u = i as f64 / stick_len;
            let mut s = (crate::PI * u).sin();
            s * s * vel
        } else {
            0.0
        };
        let mut imp = sf * (14.0 / stick_len);

        let mut ie = modes[(0) as usize].energy() + 0.45 * modes[(1) as usize].energy();
        e_smooth = crate::flush_denormal(e_smooth * e_coeff + (1.0 - e_coeff) * ie);
        let mut stretch = (2.4f64).min((1.0 + tension_k * (e_smooth).min(4.0f64)).sqrt());
        if i % 4 == 0 && tension_k > 0.01 {
            for k in 0..8u64 {
                let mut ms = if k == 0 { stretch } else { 1.0 + (stretch - 1.0) / (1.0 + 0.12 * k as f64) };
                modes[(k) as usize].set_freq(base_freqs[(k) as usize] * ms)
            }
        }

        let mut mem: f64 = 0.0;
        for k in 0..8u64 { mem += modes[(k) as usize].tick(imp * 0.95) };
        let mut ro = res0.tick(imp * 0.25 + (modes[(0) as usize].im - res0.im) * 0.018);
        let mut sh = shell.tick(imp * 0.45);
        let mut st = stick_bp.process(sf * 0.65 + noise_lp.lp(rng.noise()) * stick_env * 0.28) * (0.20 + 0.75 * p.snap);
        stick_env = crate::flush_denormal(stick_env * stick_dec);

        let mut mixed = (mem * 0.62 + modes[(0) as usize].im * 0.35 + ro * (0.26 + 0.28 * p.body) + sh * 0.28 + st * 0.48) * 0.56;
        let mut raw = mixed * p.level * t.gain;
        let mut yl = crate::soft_knee_limit(raw * pg.0, 0.44, 0.58);
        let mut yr = crate::soft_knee_limit(raw * pg.1, 0.44, 0.58);
        out.set(i, yl, yr);
        out.trace("pitch", "Hz", i, f0 * stretch);
        out.trace("level", "", i, (1.0f64).min((ie.sqrt() + stick_env * 0.3f64) * t.gain))
    }
    out
}


// --- 5. HI-HAT (CLOSED / OPEN) & CYMBALS (CRASH / RIDE) ---

pub(crate) fn render_cymbal(t: Trigger, p: VoicePatch, is_open: bool, is_crash: bool, is_ride: bool) -> Sound {
    let mut rng = Rng::new(t.seed);
    let mut vel = (t.gain).clamp(0.15f64, 1.15f64);
    let mut snap = (p.snap).clamp(0.0f64, 1.0f64);
    let mut decay_sec = if is_crash {
        ((0.60) + ((2.20) - (0.60)) * (p.decay))
    } else if is_ride {
        ((0.55) + ((1.85) - (0.55)) * (p.decay))
    } else if is_open {
        ((0.22) + ((0.95) - (0.22)) * (p.decay))
    } else {
        ((0.035) + ((0.12) - (0.035)) * (p.decay))
    };
    let mut out = Sound::new_capped(decay_sec + 0.05, t.max_frames);
    let mut n_frames = out.frames();

    let mut tune_r = (p.tune / 12.0f64).exp2();
    // 12 inharmonic B20 bronze plate modes spanning 318 Hz .. 10.6 kHz (below 11 kHz harshness ceiling)
    let mut freqs: [f64; 12] = if is_crash {
        [318.0, 492.0, 714.0, 1180.0, 1695.0, 2380.0, 3180.0, 4190.0, 5270.0, 6540.0, 8120.0, 9940.0]
    } else if is_ride {
        [412.0, 628.0, 940.0, 1480.0, 2120.0, 2890.0, 3760.0, 4680.0, 5690.0, 6920.0, 8340.0, 10120.0]
    } else {
        [1420.0, 1980.0, 2610.0, 3340.0, 4120.0, 4980.0, 5860.0, 6720.0, 7610.0, 8480.0, 9320.0, 10250.0]
    };
    let mut modes: [Modal; 12] = [Modal { ..Default::default() }; 12];
    for k in 0..12u64 {
        let mut f = (freqs[(k) as usize] * tune_r * (1.0f64 + 0.01f64 * rng.noise())).clamp(200.0f64, 10800.0f64);
        let mut md = decay_sec * (1.05 - 0.04 * k as f64);
        let mut w = if is_crash || is_ride {
            if k < 4 { ((0.25) + ((1.25) - (0.25)) * (p.body)) }
            else if k < 8 { ((1.25) + ((0.72) - (1.25)) * (p.body)) }
            else { ((0.80) + ((0.45) - (0.80)) * (p.body)) }
        } else {
            0.75 + 0.25 * (k as f64 / 11.0)
        };
        modes[(k) as usize] = Modal::new(f, (0.025f64).max(md), w * 0.22);
    }
    let mut ride_ping = Modal::new((2950.0f64 * tune_r).clamp(1200.0f64, 9000.0f64), 0.045, 0.35 + 0.65 * snap);

    // 6-oscillator classic metallic square cluster for crisp hi-hat sizzle
    let mut m_freqs: [f64; 6] = [205.3, 304.4, 369.6, 522.7, 540.0, 800.0];
    let mut m_phase: [f64; 6] = [rng.unit(), rng.unit(), rng.unit(), rng.unit(), rng.unit(), rng.unit()];

    let mut hp_hz = if is_crash {
        ((620.0) + ((1650.0) - (620.0)) * (p.tone))
    } else if is_ride {
        ((900.0) + ((2200.0) - (900.0)) * (p.tone))
    } else {
        ((3600.0) + ((6200.0) - (3600.0)) * (p.tone))
    };
    let mut hp_l = crate::Biquad { ..Default::default() }; hp_l.set_highpass(hp_hz, 0.72);
    let mut hp_r = crate::Biquad { ..Default::default() }; hp_r.set_highpass(hp_hz, 0.72);
    let mut lp_l = crate::OnePole::new(10600.0);
    let mut lp_r = crate::OnePole::new(10600.0);
    let mut shimmer_bp = crate::Biquad { ..Default::default() }; shimmer_bp.set_bandpass(((5600.0) + ((9200.0) - (5600.0)) * (p.tone)), 0.70);
    let mut ap_l = Allpass1 { a: 0.62, ..Default::default() };
    let mut ap_r = Allpass1 { a: -0.57, ..Default::default() };

    let mut stick_len = (4.0f64).max((if is_crash { 0.26f64 } else if is_ride { 0.20f64 } else { 0.16f64 }) * 0.001f64 * crate::RATE);
    let mut stick_gain = ((0.50) + ((1.60) - (0.50)) * (snap));
    let mut wash_env = vel;
    let mut wash_dec = (-6.907755 / (decay_sec * crate::RATE)).exp();
    let mut bloom: f64 = if is_crash { 0.35 } else { 1.0 };
    let mut bloom_c = (-1.0 / (0.065 * crate::RATE)).exp();
    let mut pg = pan_gains(p.pan);

    for i in 0..n_frames {
        let mut stick = if (i as f64) < stick_len {
            let mut u = i as f64 / stick_len;
            (crate::PI * u).sin() * vel
        } else {
            0.0
        };
        let mut imp = stick * (6.0 / stick_len) * stick_gain;

        let mut low_sum: f64 = 0.0;
        let mut hi_sum: f64 = 0.0;
        for k in 0..12u64 {
            // Feed-forward von Karman shimmer cascade on crash: low modes energize upper modes
            let mut casc = if is_crash && k >= 6 { low_sum * low_sum * 0.06 * p.pitch_env } else { 0.0 };
            let mut m_out = modes[(k) as usize].tick(imp + casc);
            if k < 5 { low_sum += m_out } else { hi_sum += m_out };
        }
        let mut ping_sig = if is_ride { ride_ping.tick(stick * (1.2 + 2.0 * snap)) * 0.55 } else { 0.0 };

        // PolyBLEP band-limited 6-oscillator metallic square cluster + independent L/R sizzle noise
        let mut metal: f64 = 0.0;
        for m in 0..6u64 {
            let mut dt_m = (m_freqs[(m) as usize] * tune_r * crate::INV_RATE).clamp(0.0f64, 0.45f64);
            m_phase[(m) as usize] = crate::wrap_phase(m_phase[(m) as usize] + dt_m);
            let mut pm = m_phase[(m) as usize];
            let mut raw_sq = if pm < 0.5 { 1.0 } else { -1.0 };
            let mut bl_sq = raw_sq + crate::poly_blep(pm, dt_m) - crate::poly_blep(crate::wrap_phase(pm - 0.5), dt_m);
            metal += bl_sq * 0.16;
        }
        let mut nl = rng.noise();
        let mut nr = rng.noise();
        if is_crash {
            bloom = bloom * bloom_c + (1.0 - bloom_c) * 1.0;
        }
        let mut shiz = shimmer_bp.process((metal * 0.45 + 0.5 * (nl + nr) * 0.55) * wash_env * bloom);
        wash_env = crate::flush_denormal(wash_env * wash_dec);

        let mut raw_l = (low_sum * 0.48 + hi_sum * 0.62 + shiz * 0.65 + nl * wash_env * 0.18 + ping_sig);
        let mut raw_r = (low_sum * 0.48 - hi_sum * 0.58 + shiz * 0.65 + nr * wash_env * 0.18 + ping_sig);
        let mut fl = lp_l.lp(hp_l.process(ap_l.tick(raw_l)));
        let mut fr = lp_r.lp(hp_r.process(ap_r.tick(raw_r)));

        let mut yl = crate::soft_knee_limit(fl * p.level * t.gain * pg.0, 0.42, 0.56);
        let mut yr = crate::soft_knee_limit(fr * p.level * t.gain * pg.1, 0.42, 0.56);
        out.set(i, yl, yr);
        out.trace("level", "", i, (1.0f64).min(wash_env * t.gain))
    }
    out
}


pub fn hat_closed(t: Trigger, p: VoicePatch) -> Sound { render_cymbal(t, p, false, false, false) }

pub fn hat_open(t: Trigger, p: VoicePatch) -> Sound { render_cymbal(t, p, true, false, false) }

pub fn crash(t: Trigger, p: VoicePatch) -> Sound { render_cymbal(t, p, true, true, false) }

pub fn ride(t: Trigger, p: VoicePatch) -> Sound { render_cymbal(t, p, true, false, true) }

