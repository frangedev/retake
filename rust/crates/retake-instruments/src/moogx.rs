#![allow(unused_mut, unused_variables, unused_assignments, dead_code, non_snake_case, unused_parens, unused_imports)]
use retake_engine::{Rng, Sound, Trigger};
use crate::*;

fn vec_filled<T: Clone>(n: u64, v: T) -> Vec<T> {
    vec![v; n as usize]
}


// Pure Blood port of NodeTool's MOOGX D (Circuit-modeled Minimoog Model D):
// - 3 discrete VCOs (Triangle, Sharktooth/RevSaw, Sawtooth, Square, Wide/Narrow Pulse)
//   with PolyBLEP + PolyBLAMP anti-aliasing
// - White + Paul Kellet 7-pole Pink noise generator
// - CP3 discrete transistor asymmetric mixer + post-VCA Overload feedback loop
// - 4x-oversampled ZDF nonlinear 24 dB/oct Moog transistor ladder filter (Newton-Raphson
//   across all 4 differential stages + 4th-order Butterworth decimation)
// - Dual Minimoog ADS Contour generators (filter + loudness) with Decay release switch
// - Audio-rate Osc 3 / LFO / Noise modulation of Osc pitch and Filter cutoff

/// Patch parameters for MOOGX D (matching NodeTool SynthParams).
#[derive(Clone, Copy, Debug)]
pub struct Patch {
    pub osc1_range: i64,
    pub osc1_wave: i64,
    pub osc2_range: i64,
    pub osc2_wave: i64,
    pub osc2_freq: f64,
    pub osc3_range: i64,
    pub osc3_wave: i64,
    pub osc3_freq: f64,
    pub osc3_kbd_ctrl: bool,
    pub mix_osc1_vol: f64,
    pub mix_osc1_on: bool,
    pub mix_osc2_vol: f64,
    pub mix_osc2_on: bool,
    pub mix_osc3_vol: f64,
    pub mix_osc3_on: bool,
    pub mix_noise_vol: f64,
    pub mix_noise_on: bool,
    pub noise_pink: bool,
    pub mix_overload_vol: f64,
    pub mix_overload_on: bool,
    pub filter_cutoff: f64,
    pub filter_emphasis: f64,
    pub filter_contour: f64,
    pub filter_kbd1: bool,
    pub filter_kbd2: bool,
    pub filter_bass_comp: bool,
    pub f_env_attack: f64,
    pub f_env_decay: f64,
    pub f_env_sustain: f64,
    pub a_env_attack: f64,
    pub a_env_decay: f64,
    pub a_env_sustain: f64,
    pub decay_switch: bool,
    pub glide_on: bool,
    pub glide_time: f64,
    pub mod_mix: f64,
    pub mod_alt_noise: bool,
    pub lfo_rate: f64,
    pub osc_mod_on: bool,
    pub filter_mod_on: bool,
    pub mod_wheel: f64,
    pub output_gain: f64,
}
impl Default for Patch {
    fn default() -> Self {
        Self {
            osc1_range: 3,
            osc1_wave: 2,
            osc2_range: 3,
            osc2_wave: 2,
            osc2_freq: 0.08,
            osc3_range: 2,
            osc3_wave: 3,
            osc3_freq: -0.06,
            osc3_kbd_ctrl: true,
            mix_osc1_vol: 0.80,
            mix_osc1_on: true,
            mix_osc2_vol: 0.70,
            mix_osc2_on: true,
            mix_osc3_vol: 0.55,
            mix_osc3_on: true,
            mix_noise_vol: 0.0,
            mix_noise_on: false,
            noise_pink: true,
            mix_overload_vol: 0.25,
            mix_overload_on: true,
            filter_cutoff: 800.0,
            filter_emphasis: 0.35,
            filter_contour: 0.50,
            filter_kbd1: true,
            filter_kbd2: false,
            filter_bass_comp: true,
            f_env_attack: 0.005,
            f_env_decay: 0.35,
            f_env_sustain: 0.20,
            a_env_attack: 0.003,
            a_env_decay: 0.35,
            a_env_sustain: 0.82,
            decay_switch: true,
            glide_on: false,
            glide_time: 0.18,
            mod_mix: 1.0,
            mod_alt_noise: false,
            lfo_rate: 5.2,
            osc_mod_on: false,
            filter_mod_on: false,
            mod_wheel: 0.0,
            output_gain: 0.36,
        }
    }
}


// --- Factory Presets (ported from MoogPresets.h) ---

pub fn lucky_man_lead() -> Patch {
    Patch {
        glide_on: true, glide_time: 0.24, decay_switch: true,
        osc1_range: 3, osc1_wave: 2,
        osc2_range: 3, osc2_wave: 2, osc2_freq: 0.09,
        osc3_range: 2, osc3_wave: 3, osc3_freq: -0.08, osc3_kbd_ctrl: true,
        mix_osc1_vol: 0.80, mix_osc1_on: true,
        mix_osc2_vol: 0.78, mix_osc2_on: true,
        mix_osc3_vol: 0.65, mix_osc3_on: true,
        mix_overload_vol: 0.28, mix_overload_on: true,
        filter_cutoff: 1150.0, filter_emphasis: 0.34, filter_contour: 0.48,
        filter_kbd1: true, filter_kbd2: true,
        f_env_attack: 0.025, f_env_decay: 0.65, f_env_sustain: 0.42,
        a_env_attack: 0.008, a_env_decay: 0.55, a_env_sustain: 0.85,
        mod_mix: 1.0, lfo_rate: 5.4, osc_mod_on: true, mod_wheel: 0.08, ..Default::default() }
}


pub fn funky_worm_bass() -> Patch {
    Patch {
        glide_on: true, glide_time: 0.18, decay_switch: false,
        osc1_range: 2, osc1_wave: 2,
        osc2_range: 2, osc2_wave: 3, osc2_freq: 0.06,
        osc3_range: 1, osc3_wave: 0, osc3_freq: 0.0, osc3_kbd_ctrl: true,
        mix_osc1_vol: 0.86, mix_osc1_on: true,
        mix_osc2_vol: 0.66, mix_osc2_on: true,
        mix_osc3_vol: 0.48, mix_osc3_on: true,
        mix_overload_vol: 0.32, mix_overload_on: true,
        filter_cutoff: 320.0, filter_emphasis: 0.62, filter_contour: 0.64,
        filter_kbd1: true, filter_kbd2: false,
        f_env_attack: 0.002, f_env_decay: 0.24, f_env_sustain: 0.12,
        a_env_attack: 0.002, a_env_decay: 0.28, a_env_sustain: 0.78, ..Default::default() }
}


pub fn sub_bass_1971() -> Patch {
    Patch {
        glide_on: false, decay_switch: true,
        osc1_range: 1, osc1_wave: 0,
        osc2_range: 2, osc2_wave: 2, osc2_freq: 0.05,
        osc3_range: 1, osc3_wave: 3, osc3_freq: -0.04, osc3_kbd_ctrl: true,
        mix_osc1_vol: 0.90, mix_osc1_on: true,
        mix_osc2_vol: 0.58, mix_osc2_on: true,
        mix_osc3_vol: 0.42, mix_osc3_on: true,
        mix_overload_vol: 0.38, mix_overload_on: true,
        filter_cutoff: 210.0, filter_emphasis: 0.22, filter_contour: 0.36,
        filter_kbd1: true, filter_kbd2: false, filter_bass_comp: true,
        f_env_attack: 0.002, f_env_decay: 0.32, f_env_sustain: 0.08,
        a_env_attack: 0.002, a_env_decay: 0.30, a_env_sustain: 0.88, ..Default::default() }
}


pub fn cp3_overload_growl() -> Patch {
    Patch {
        glide_on: true, glide_time: 0.14, decay_switch: true,
        osc1_range: 2, osc1_wave: 2,
        osc2_range: 2, osc2_wave: 3, osc2_freq: 0.13,
        osc3_range: 1, osc3_wave: 2, osc3_freq: -0.10, osc3_kbd_ctrl: true,
        mix_osc1_vol: 0.94, mix_osc1_on: true,
        mix_osc2_vol: 0.90, mix_osc2_on: true,
        mix_osc3_vol: 0.76, mix_osc3_on: true,
        mix_overload_vol: 0.85, mix_overload_on: true,
        filter_cutoff: 680.0, filter_emphasis: 0.56, filter_contour: 0.55,
        filter_kbd1: true, filter_kbd2: false,
        f_env_attack: 0.002, f_env_decay: 0.42, f_env_sustain: 0.35,
        a_env_attack: 0.002, a_env_decay: 0.38, a_env_sustain: 0.90, ..Default::default() }
}


pub fn berlin_sequence() -> Patch {
    Patch {
        glide_on: false, decay_switch: true,
        osc1_range: 2, osc1_wave: 2,
        osc2_range: 3, osc2_wave: 3, osc2_freq: 0.06,
        osc3_range: 2, osc3_wave: 2, osc3_freq: -0.06, osc3_kbd_ctrl: true,
        mix_osc1_vol: 0.82, mix_osc1_on: true,
        mix_osc2_vol: 0.62, mix_osc2_on: true,
        mix_osc3_vol: 0.54, mix_osc3_on: true,
        mix_overload_vol: 0.30, mix_overload_on: true,
        filter_cutoff: 260.0, filter_emphasis: 0.54, filter_contour: 0.66,
        filter_kbd1: true, filter_kbd2: false,
        f_env_attack: 0.001, f_env_decay: 0.18, f_env_sustain: 0.02,
        a_env_attack: 0.001, a_env_decay: 0.24, a_env_sustain: 0.06, ..Default::default() }
}


pub fn acid_ladder() -> Patch {
    Patch {
        glide_on: true, glide_time: 0.15, decay_switch: false,
        osc1_range: 2, osc1_wave: 2,
        osc2_range: 2, osc2_wave: 2, osc2_freq: 0.03,
        mix_osc1_vol: 0.88, mix_osc1_on: true,
        mix_osc2_vol: 0.32, mix_osc2_on: true,
        mix_osc3_vol: 0.0, mix_osc3_on: false,
        mix_overload_vol: 0.56, mix_overload_on: true,
        filter_cutoff: 230.0, filter_emphasis: 0.80, filter_contour: 0.76,
        filter_kbd1: true, filter_kbd2: false,
        f_env_attack: 0.001, f_env_decay: 0.21, f_env_sustain: 0.04,
        a_env_attack: 0.001, a_env_decay: 0.25, a_env_sustain: 0.72, ..Default::default() }
}


pub fn filter_fm_bell() -> Patch {
    Patch {
        glide_on: false, decay_switch: true,
        osc1_range: 3, osc1_wave: 0,
        osc2_range: 4, osc2_wave: 0, osc2_freq: 0.02,
        osc3_range: 4, osc3_wave: 0, osc3_freq: 4.02, osc3_kbd_ctrl: true,
        mix_osc1_vol: 0.72, mix_osc1_on: true,
        mix_osc2_vol: 0.36, mix_osc2_on: true,
        mix_osc3_vol: 0.0, mix_osc3_on: false,
        mix_overload_vol: 0.0, mix_overload_on: false,
        mod_mix: 0.0, filter_mod_on: true, osc_mod_on: false, mod_wheel: 0.62,
        filter_cutoff: 880.0, filter_emphasis: 0.78, filter_contour: 0.38,
        filter_kbd1: true, filter_kbd2: true,
        f_env_attack: 0.001, f_env_decay: 1.35, f_env_sustain: 0.10,
        a_env_attack: 0.001, a_env_decay: 1.50, a_env_sustain: 0.05, ..Default::default() }
}


// --- Internal DSP Components ---

pub(crate) fn range_mult(r: i64) -> f64 {
    if r == 0 { 0.015625 }
    else if r == 1 { 0.25 }
    else if r == 2 { 0.5 }
    else if r == 3 { 1.0 }
    else if r == 4 { 2.0 }
    else { 4.0 }
}


#[derive(Clone, Copy, Debug)]
pub struct MoogVco {
    pub phase: f64,
    pub is_osc3: bool,
    pub lp_state: f64,
    pub lp_coeff: f64,
}
impl Default for MoogVco {
    fn default() -> Self {
        Self {
            phase: 0.0,
            is_osc3: false,
            lp_state: 0.0,
            lp_coeff: 0.92,
        }
    }
}


impl MoogVco {
    pub(crate) fn new(is_osc3: bool, phase: f64) -> MoogVco {
    let mut c = 1.0 - (-crate::TAU * 19500.0 * crate::INV_RATE).exp();
    MoogVco { phase, is_osc3, lp_coeff: c, ..Default::default() }
}
}


#[inline]
pub(crate) fn gen_pulse(t: f64, dt: f64, pw: f64) -> f64 {
    let mut raw = if t < pw { 1.0 } else { -1.0 };
    let mut p = raw + crate::poly_blep(t, dt) - crate::poly_blep(crate::wrap_phase(t - pw), dt);
    (p - (2.0 * pw - 1.0)) * 0.92
}


impl MoogVco {
    #[inline]
    pub(crate) fn tick(&mut self, freq_hz: f64, wave: i64) -> f64 {
        let mut o = self;
    let mut dt = (freq_hz * crate::INV_RATE).clamp(1.0e-7f64, 0.47f64);
    let mut t = o.phase;
    let mut out: f64 = if wave == 0 {
        let mut tri = if t < 0.5 { 4.0 * t - 1.0 } else { 3.0 - 4.0 * t };
        let mut b_tri = tri + 4.0 * dt * crate::poly_blamp(t, dt) - 4.0 * dt * crate::poly_blamp(crate::wrap_phase(t - 0.5), dt);
        b_tri - 0.032 * b_tri * b_tri * b_tri
    } else if wave == 1 {
        if o.is_osc3 {
            let mut rs = 1.0 - 2.0 * t + crate::poly_blep(t, dt);
            rs + 0.045 * (rs * rs - 0.3333333)
        } else {
            let mut tri = if t < 0.5 { 4.0 * t - 1.0 } else { 3.0 - 4.0 * t };
            let mut saw = 2.0 * t - 1.0 - crate::poly_blep(t, dt);
            0.62 * saw + 0.58 * tri
        }
    } else if wave == 2 {
        let mut saw = 2.0 * t - 1.0 - crate::poly_blep(t, dt);
        saw - 0.045 * (saw * saw - 0.3333333)
    } else if wave == 3 {
        gen_pulse(t, dt, 0.50)
    } else if wave == 4 {
        gen_pulse(t, dt, 0.30)
    } else {
        gen_pulse(t, dt, 0.15)
    };

    o.phase += dt;
    if o.phase >= 1.0 { o.phase -= 1.0 };
    o.lp_state = crate::flush_denormal(o.lp_state + o.lp_coeff * (out - o.lp_state));
    o.lp_state
}
}


#[derive(Clone, Copy, Debug)]
pub struct MoogNoise {
    pub pink: crate::PinkNoise,
    pub lp: crate::OnePole,
}
impl Default for MoogNoise {
    fn default() -> Self {
        Self {
            pink: Default::default(),
            lp: Default::default(),
        }
    }
}


impl MoogNoise {
    pub(crate) fn new(seed: u64) -> MoogNoise {
    MoogNoise { pink: crate::PinkNoise::new(seed), lp: crate::OnePole::new(10500.0), ..Default::default() }
}
}


impl MoogNoise {
    #[inline]
    pub(crate) fn tick(&mut self, pink_mode: bool) -> f64 {
        let mut n = self;
    if !pink_mode {
        n.lp.lp(n.pink.next_white()) * 0.85
    } else {
        (n.lp.lp(n.pink.next_pink())).clamp(-1.5f64, 1.5f64)
    }
}
}


#[inline]
pub(crate) fn mixer_taper(v: f64) -> f64 {
    let mut c = (v).clamp(0.0f64, 1.0f64);
    c * (0.65 + 1.15 * c)
}


/// 4x-oversampled ZDF nonlinear 24 dB/oct Moog transistor ladder filter.
#[derive(Clone, Copy, Debug)]
pub struct MoogLadder {
    pub s1: f64,
    pub s2: f64,
    pub s3: f64,
    pub s4: f64,
    pub y1: f64,
    pub y2: f64,
    pub y3: f64,
    pub y4: f64,
    pub prev_in: f64,
    pub dec0: crate::Biquad,
    pub dec1: crate::Biquad,
    pub rng: Rng,
}
impl Default for MoogLadder {
    fn default() -> Self {
        Self {
            s1: 0.0,
            s2: 0.0,
            s3: 0.0,
            s4: 0.0,
            y1: 0.0,
            y2: 0.0,
            y3: 0.0,
            y4: 0.0,
            prev_in: 0.0,
            dec0: Default::default(),
            dec1: Default::default(),
            rng: Default::default(),
        }
    }
}


impl MoogLadder {
    pub(crate) fn new(seed: u64) -> MoogLadder {
    // 4th-order Butterworth decimation filter at 0.43 * RATE in 4x domain
    let mut os_rate = 4.0 * crate::RATE;
    let mut fc = 0.43 * crate::RATE;
    let mut w0 = crate::TAU * fc / os_rate;
    let mut cosw = w0.cos();
    let mut sinw = w0.sin();

    let mut alpha0 = sinw / (2.0 * 0.541196100146197);
    let mut a0_0 = 1.0 + alpha0;
    let mut d0 = crate::Biquad {
        b0: ((1.0 - cosw) * 0.5) / a0_0,
        b1: (1.0 - cosw) / a0_0,
        b2: ((1.0 - cosw) * 0.5) / a0_0,
        a1: (-2.0 * cosw) / a0_0,
        a2: (1.0 - alpha0) / a0_0, ..Default::default() };
    let mut alpha1 = sinw / (2.0 * 1.3065629648763766);
    let mut a0_1 = 1.0 + alpha1;
    let mut d1 = crate::Biquad {
        b0: ((1.0 - cosw) * 0.5) / a0_1,
        b1: (1.0 - cosw) / a0_1,
        b2: ((1.0 - cosw) * 0.5) / a0_1,
        a1: (-2.0 * cosw) / a0_1,
        a2: (1.0 - alpha1) / a0_1, ..Default::default() };
    MoogLadder { dec0: d0, dec1: d1, rng: Rng::new(seed), ..Default::default() }
}
}


impl MoogLadder {
    #[inline]
    pub(crate) fn tick_sub(&mut self, x: f64, g: f64, k: f64) -> f64 {
        let mut f = self;
    let mut y1 = f.y1;
    let mut y2 = f.y2;
    let mut y3 = f.y3;
    let mut y4 = f.y4;

    for _ in 0..3u64 {
        let mut u1 = x - k * y4;
        let mut th_u1 = crate::fast_tanh(0.5 * u1);
        let mut du1 = (1.0e-6f64).max(1.0f64 - th_u1 * th_u1);
        let mut tu1 = 2.0 * th_u1;

        let mut ty1 = crate::fast_tanh(y1);
        let mut dy1_s = (1.0e-6f64).max(1.0f64 - ty1 * ty1);
        let mut ty2 = crate::fast_tanh(y2);
        let mut dy2_s = (1.0e-6f64).max(1.0f64 - ty2 * ty2);
        let mut ty3 = crate::fast_tanh(y3);
        let mut dy3_s = (1.0e-6f64).max(1.0f64 - ty3 * ty3);
        let mut ty4 = crate::fast_tanh(y4);
        let mut dy4_s = (1.0e-6f64).max(1.0f64 - ty4 * ty4);

        let mut f1 = y1 - f.s1 - g * (tu1 - ty1);
        let mut f2 = y2 - f.s2 - g * (ty1 - ty2);
        let mut f3 = y3 - f.s3 - g * (ty2 - ty3);
        let mut f4 = y4 - f.s4 - g * (ty3 - ty4);

        let mut d1 = 1.0 + g * dy1_s;
        let mut d2 = 1.0 + g * dy2_s;
        let mut d3 = 1.0 + g * dy3_s;
        let mut d4 = 1.0 + g * dy4_s;

        let mut b1 = g * dy1_s;
        let mut b2 = g * dy2_s;
        let mut b3 = g * dy3_s;
        let mut c1 = g * k * du1;

        let mut inv_d1 = 1.0 / d1;
        let mut p1 = -f1 * inv_d1;
        let mut q1 = c1 * inv_d1;

        let mut inv_d2 = 1.0 / d2;
        let mut p2 = (-f2 + b1 * p1) * inv_d2;
        let mut q2 = (b1 * q1) * inv_d2;

        let mut inv_d3 = 1.0 / d3;
        let mut p3 = (-f3 + b2 * p2) * inv_d3;
        let mut q3 = (b2 * q2) * inv_d3;

        let mut dy4 = (-f4 + b3 * p3) / (d4 + b3 * q3);
        let mut dy3 = p3 - q3 * dy4;
        let mut dy2 = p2 - q2 * dy4;
        let mut dy1 = p1 - q1 * dy4;

        y1 += dy1;
        y2 += dy2;
        y3 += dy3;
        y4 += dy4;
        if dy4.abs() < 1.0e-7 && dy1.abs() < 1.0e-7 { break }
    }

    f.s1 = crate::flush_denormal(2.0 * y1 - f.s1);
    f.s2 = crate::flush_denormal(2.0 * y2 - f.s2);
    f.s3 = crate::flush_denormal(2.0 * y3 - f.s3);
    f.s4 = crate::flush_denormal(2.0 * y4 - f.s4);
    f.y1 = crate::flush_denormal(y1);
    f.y2 = crate::flush_denormal(y2);
    f.y3 = crate::flush_denormal(y3);
    f.y4 = crate::flush_denormal(y4);
    f.y4
}
}


impl MoogLadder {
    #[inline]
    pub(crate) fn tick(&mut self, x: f64, cutoff_hz: f64, emphasis: f64, bass_comp: f64) -> f64 {
        let mut f = self;
    let mut emp = (emphasis).clamp(0.0f64, 1.0f64);
    let mut k = emp * (3.76 + 0.66 * emp * emp);
    let mut self_comp = if k > 4.0 { 1.0 + 0.60 * (k - 4.0) / 4.0 } else { 1.0 };
    let mut os_rate = 4.0 * crate::RATE;
    let mut fc = (cutoff_hz * self_comp).clamp(16.0f64, 0.45f64 * crate::RATE);
    let mut g = (crate::PI * fc / os_rate).tan();
    let mut drive = 1.05;
    let mut inv_drive = 1.0 / 1.05;

    let mut dec_out: f64 = 0.0;
    for os in 0..4u64 {
        let mut frac = 0.25 * (os + 1) as f64;
        let mut x_int = f.prev_in + frac * (x - f.prev_in);
        let mut thermal = f.rng.noise() * 1.5e-5;
        let mut x_drv = (x_int * (1.0 + bass_comp * k * 0.34) + thermal) * drive;
        let mut y_out = f.tick_sub(x_drv, g, k) * inv_drive;
        let mut fl = f.dec0.process(y_out);
        dec_out = f.dec1.process(fl);
    }
    f.prev_in = x;
    (dec_out).clamp(-4.0f64, 4.0f64)
}
}


#[derive(Clone, Copy, Debug)]
pub struct MoogContour {
    pub stage: i64,
    pub value: f64,
    pub att_coeff: f64,
    pub dec_coeff: f64,
    pub rel_coeff: f64,
    pub sustain: f64,
}
impl Default for MoogContour {
    fn default() -> Self {
        Self {
            stage: 0,
            value: 0.0,
            att_coeff: 0.1,
            dec_coeff: 0.01,
            rel_coeff: 0.01,
            sustain: 0.8,
        }
    }
}


impl MoogContour {
    pub(crate) fn new(att: f64, dec: f64, sus: f64, decay_sw: bool) -> MoogContour {
    let mut a = (0.001f64).max(att);
    let mut d = (0.004f64).max(dec);
    let mut r = if decay_sw { (0.006f64).max(dec) } else { 0.006 };
    MoogContour {
        stage: 0, value: 0.0,
        att_coeff: 1.0 - (-1.52 / (a * crate::RATE)).exp(),
        dec_coeff: 1.0 - (-4.6 / (d * crate::RATE)).exp(),
        rel_coeff: 1.0 - (-5.0 / (r * crate::RATE)).exp(),
        sustain: (sus).clamp(0.0f64, 1.0f64), ..Default::default() }
}
}


impl MoogContour {
    #[inline]
    pub(crate) fn tick(&mut self, gate_open: bool) -> f64 {
        let mut c = self;
    if !gate_open && c.stage < 3 { c.stage = 3 };
    if c.stage == 0 {
        c.value += c.att_coeff * (1.28 - c.value);
        if c.value >= 1.0 {
            c.value = 1.0;
            c.stage = 1;
        }
    } else if c.stage == 1 {
        c.value += c.dec_coeff * (c.sustain - c.value);
        if (c.value - c.sustain).abs() < 1.0e-4 {
            c.value = c.sustain;
            c.stage = 2;
        }
    } else if c.stage == 2 {
        c.value = c.sustain;
    } else if c.stage == 3 {
        c.value += c.rel_coeff * (-0.001 - c.value);
        if c.value <= 0.0002 {
            c.value = 0.0;
            c.stage = 4;
        }
    } else {
        c.value = 0.0;
    }
    c.value = crate::flush_denormal(c.value);
    (c.value).clamp(0.0f64, 1.0f64)
}
}


/// Renders one note (or chord) through the MOOGX D engine.
pub fn play(t: Trigger, p: Patch) -> Sound {
    let mut rel_sec = if p.decay_switch { ((p.a_env_decay).max(0.02f64)).min(2.5f64) } else { 0.02 };
    let mut out = Sound::new_capped(t.gate + rel_sec + 0.02, t.max_frames);
    let mut pitches = crate::trigger_pitches(t.clone(), 110.0);
    let mut n_voices = pitches.len() as u64;
    let mut norm = 1.0 / (n_voices as f64).sqrt();

    let mut base_log2_cut = ((p.filter_cutoff).clamp(20.0f64, 20000.0f64)).log2();
    let mut kbd_track = (if p.filter_kbd1 { 1.0 / 3.0 } else { 0.0 }) + (if p.filter_kbd2 { 2.0 / 3.0 } else { 0.0 });
    let mut bass_comp = if p.filter_bass_comp { 0.32 } else { 0.0 };
    let mut glide_sec = if p.glide_on && p.glide_time > 0.001 {
        0.004 * (450.0f64).powf(p.glide_time)
    } else if t.from_hz > 0.0 {
        0.08
    } else {
        0.0005
    };
    let mut glide_coeff = 1.0 - (-1.0 / (glide_sec * crate::RATE)).exp();
    let mut lfo_freq = (p.lfo_rate).clamp(0.1f64, 25.0f64);
    let mut fb_lp_coeff = 1.0 - (-crate::TAU * 10500.0 * crate::INV_RATE).exp();

    let mut from_midi = if t.from_hz > 0.0 { crate::hz_to_midi(t.from_hz) } else { 0.0 };
    let mut n_frames = out.frames();

    for k in 0..n_voices {
        let mut target_midi = crate::hz_to_midi(pitches[(k) as usize]);
        let mut cur_midi = if k == 0 && t.from_hz > 0.0 { from_midi } else { target_midi };
        let mut osc1 = MoogVco::new(false, 0.0);
        let mut osc2 = MoogVco::new(false, 0.17);
        let mut osc3 = MoogVco::new(true, 0.31);
        let mut noise = MoogNoise::new(crate::mix_seed(t.seed, k * 2 + 1));
        let mut ladder = MoogLadder::new(crate::mix_seed(t.seed, k * 2 + 2));
        let mut f_env = MoogContour::new(p.f_env_attack, p.f_env_decay, p.f_env_sustain, p.decay_switch);
        let mut a_env = MoogContour::new(p.a_env_attack, p.a_env_decay, p.a_env_sustain, p.decay_switch);
        let mut dc_mix = crate::DcBlocker::new(10.0);
        let mut dc_fb = crate::DcBlocker::new(18.0);
        let mut adaa_cp3 = crate::AdaaTanh { ..Default::default() };
        let mut adaa_fb = crate::AdaaTanh { ..Default::default() };
        let mut adaa_vca = crate::AdaaTanh { ..Default::default() };
        let mut cp3_bias: f64 = 1.06 * 0.11;
        let mut cp3_z0 = cp3_bias.tanh();
        let mut fb_lp: f64 = 0.0;
        let mut last_vca: f64 = 0.0;
        let mut lfo_phase: f64 = 0.0;

        for i in 0..n_frames {
            let mut s = i as f64 * crate::INV_RATE;
            let mut gate_open = s < t.gate;
            cur_midi += glide_coeff * (target_midi - cur_midi);
            let mut base_hz = crate::midi_to_hz(cur_midi);

            lfo_phase = crate::wrap_phase(lfo_phase + lfo_freq * crate::INV_RATE);
            let mut lfo_tri = if lfo_phase < 0.5 { 4.0 * lfo_phase - 1.0 } else { 3.0 - 4.0 * lfo_phase };
            let mut n_samp = noise.tick(p.noise_pink);

            // Osc 3 frequency (supports free-running LO LFO or keyboard-tracked audio rate)
            let mut f3 = if !p.osc3_kbd_ctrl {
                if p.osc3_range == 0 {
                    2.0 * (11.0f64).powf(p.osc3_freq / 7.0f64)
                } else {
                    220.0 * range_mult(p.osc3_range) * (p.osc3_freq / 12.0f64).exp2()
                }
            } else {
                base_hz * range_mult(p.osc3_range) * (p.osc3_freq / 12.0f64).exp2()
            };
            let mut s3 = osc3.tick((f3).clamp(0.05f64, 22000.0f64), p.osc3_wave);

            let mut alt_mod = if p.mod_alt_noise { n_samp } else { lfo_tri };
            let mut mod_src = s3 * (1.0 - p.mod_mix) + alt_mod * p.mod_mix;
            let mut mod_depth = (p.mod_wheel).clamp(0.0f64, 1.0f64);
            let mut osc_mod_semi = if p.osc_mod_on { mod_src * mod_depth * 3.5 } else { 0.0 };

            let mut f1 = (base_hz * range_mult(p.osc1_range) * (osc_mod_semi / 12.0f64).exp2()).clamp(4.0f64, 22000.0f64);
            let mut f2 = (base_hz * range_mult(p.osc2_range) * ((p.osc2_freq + osc_mod_semi) / 12.0f64).exp2()).clamp(4.0f64, 22000.0f64);
            let mut s1 = osc1.tick(f1, p.osc1_wave);
            let mut s2 = osc2.tick(f2, p.osc2_wave);

            // CP3 Mixer + Post-VCA Overload Feedback
            let mut sum: f64 = 0.0;
            if p.mix_osc1_on { sum += s1 * mixer_taper(p.mix_osc1_vol) };
            if p.mix_osc2_on { sum += s2 * mixer_taper(p.mix_osc2_vol) };
            if p.mix_osc3_on { sum += s3 * mixer_taper(p.mix_osc3_vol) };
            if p.mix_noise_on { sum += n_samp * mixer_taper(p.mix_noise_vol) * 0.85 };
            if p.mix_overload_on && p.mix_overload_vol > 0.001 {
                let mut fb_clean = dc_fb.process(last_vca);
                fb_lp = crate::flush_denormal(fb_lp + fb_lp_coeff * (fb_clean - fb_lp));
                sum += adaa_fb.process(fb_lp * 1.65) * mixer_taper(p.mix_overload_vol) * 1.45;
            }
            let mut cp3 = (adaa_cp3.process(1.06 * (sum * 0.58 + 0.11)) - cp3_z0) * 1.18;
            let mut mixed = dc_mix.process(cp3);

            let mut fe = f_env.tick(gate_open);
            let mut ae = a_env.tick(gate_open);

            let mut kbd_oct = kbd_track * (cur_midi - 69.0) / 12.0;
            let mut env_oct = fe * p.filter_contour * 6.5;
            let mut fm_oct = if p.filter_mod_on { mod_src * mod_depth * 3.8 } else { 0.0 };
            let mut cutoff_hz = ((base_log2_cut + kbd_oct + env_oct + fm_oct).exp2()).clamp(16.0f64, 20500.0f64);

            let mut filtered = ladder.tick(mixed, cutoff_hz, p.filter_emphasis, bass_comp);
            let mut vca = adaa_vca.process(filtered * ae * 1.15);
            last_vca = vca;

            let mut y = crate::soft_knee_limit(vca * norm * p.output_gain * t.gain, 0.45, 0.62);
            let mut idx = i * 2;
            out.samples[(idx) as usize] = out.samples[(idx) as usize] + y as f32;
            out.samples[(idx + 1) as usize] = out.samples[(idx + 1) as usize] + y as f32;

            if n_voices == 1 {
                out.trace("pitch", "Hz", i, f1)
            } else {
                out.trace_note(k, "pitch", "Hz", i, f1)
            }
            if k == 0 {
                out.trace("level", "", i, ae * t.gain);
                out.trace("cutoff", "Hz", i, cutoff_hz)
            }
        }
    }
    out
}

