#![allow(unused_mut, unused_variables, unused_assignments, dead_code, non_snake_case, unused_parens, unused_imports)]
use retake_engine::{Rng, Sound, Trigger};
use crate::*;

fn vec_filled<T: Clone>(n: u64, v: T) -> Vec<T> {
    vec![v; n as usize]
}


// Pure Blood port of NodeTool's JUNO-X 60 (Roland Juno-60 analog polysynth):
// - DCO with RC-curved PolyBLEP sawtooth, comparator PWM pulse, divide-by-2 sub, filtered noise
// - 4-position HPF (0 = +5 dB bass boost, 1 = flat, 2 = 225 Hz, 3 = 720 Hz)
// - 2x-oversampled IR3109 quad-OTA 24 dB/oct ZDF nonlinear VCF with 4th-order HIIR decimator
// - IR3R01 exponential RC ADSR + fast GATE envelope
// - Global triangle LFO with delay ramp
// - MN3009 dual-BBD anti-phase stereo chorus (Off / I / II / I+II)

/// Patch parameters for JUNO-X 60 (matching NodeTool JunoParamValues).
#[derive(Clone, Copy, Debug)]
pub struct Patch {
    pub dco_range: i64,
    pub dco_saw: bool,
    pub dco_pulse: bool,
    pub dco_pwm_mode: i64,
    pub dco_pwm: f64,
    pub dco_sub: f64,
    pub dco_noise: f64,
    pub dco_lfo: f64,
    pub lfo_rate: f64,
    pub lfo_delay: f64,
    pub hpf_mode: i64,
    pub vcf_freq: f64,
    pub vcf_res: f64,
    pub vcf_env: f64,
    pub vcf_env_pol: i64,
    pub vcf_lfo: f64,
    pub vcf_kybd: f64,
    pub vca_mode: i64,
    pub vca_level: f64,
    pub env_a: f64,
    pub env_d: f64,
    pub env_s: f64,
    pub env_r: f64,
    pub chorus_mode: i64,
    pub analog_age: f64,
    pub portamento: f64,
    pub output_gain: f64,
}
impl Default for Patch {
    fn default() -> Self {
        Self {
            dco_range: 1,
            dco_saw: true,
            dco_pulse: false,
            dco_pwm_mode: 1,
            dco_pwm: 0.0,
            dco_sub: 0.0,
            dco_noise: 0.0,
            dco_lfo: 0.0,
            lfo_rate: 0.45,
            lfo_delay: 0.0,
            hpf_mode: 1,
            vcf_freq: 0.65,
            vcf_res: 0.15,
            vcf_env: 0.30,
            vcf_env_pol: 0,
            vcf_lfo: 0.0,
            vcf_kybd: 0.50,
            vca_mode: 0,
            vca_level: 0.55,
            env_a: 0.01,
            env_d: 0.40,
            env_s: 0.75,
            env_r: 0.30,
            chorus_mode: 1,
            analog_age: 0.20,
            portamento: 0.0,
            output_gain: 0.65,
        }
    }
}


// --- Factory Presets (ported from JunoPresets.h) ---

pub fn warm_strings() -> Patch {
    Patch {
        dco_range: 1, dco_saw: true, dco_pulse: true,
        dco_pwm_mode: 0, dco_pwm: 0.62, dco_sub: 0.38, dco_noise: 0.03,
        lfo_rate: 0.34, lfo_delay: 0.08, dco_lfo: 0.06,
        hpf_mode: 0, vcf_freq: 0.56, vcf_res: 0.16, vcf_env: 0.24, vcf_kybd: 0.65,
        vca_level: 0.54, env_a: 0.38, env_d: 0.56, env_s: 0.78, env_r: 0.50,
        chorus_mode: 2, ..Default::default() }
}


pub fn poly_brass() -> Patch {
    Patch {
        dco_range: 1, dco_saw: true, dco_pulse: false,
        dco_sub: 0.45, dco_noise: 0.02,
        lfo_rate: 0.52, lfo_delay: 0.32, dco_lfo: 0.08,
        hpf_mode: 1, vcf_freq: 0.36, vcf_res: 0.22, vcf_env: 0.52, vcf_kybd: 0.60,
        vca_level: 0.58, env_a: 0.14, env_d: 0.46, env_s: 0.58, env_r: 0.36,
        chorus_mode: 1, ..Default::default() }
}


pub fn sub_bass() -> Patch {
    Patch {
        dco_range: 0, dco_saw: true, dco_pulse: true,
        dco_pwm_mode: 1, dco_pwm: 0.25, dco_sub: 0.88, dco_noise: 0.0,
        hpf_mode: 0, vcf_freq: 0.24, vcf_res: 0.28, vcf_env: 0.48, vcf_kybd: 0.35,
        vca_level: 0.60, env_a: 0.0, env_d: 0.38, env_s: 0.22, env_r: 0.24,
        chorus_mode: 0, ..Default::default() }
}


pub fn synthwave_pluck() -> Patch {
    Patch {
        dco_range: 1, dco_saw: true, dco_pulse: true,
        dco_pwm_mode: 1, dco_pwm: 0.38, dco_sub: 0.42,
        hpf_mode: 1, vcf_freq: 0.26, vcf_res: 0.30, vcf_env: 0.58, vcf_kybd: 0.55,
        vca_level: 0.64, env_a: 0.0, env_d: 0.34, env_s: 0.16, env_r: 0.32,
        chorus_mode: 1, ..Default::default() }
}


pub fn dreamy_pad() -> Patch {
    Patch {
        dco_range: 1, dco_saw: false, dco_pulse: true,
        dco_pwm_mode: 0, dco_pwm: 0.86, dco_sub: 0.30, dco_noise: 0.04,
        lfo_rate: 0.24, lfo_delay: 0.0, dco_lfo: 0.04,
        hpf_mode: 0, vcf_freq: 0.50, vcf_res: 0.26, vcf_env: 0.28, vcf_lfo: 0.08, vcf_kybd: 0.72,
        vca_level: 0.54, env_a: 0.48, env_d: 0.62, env_s: 0.82, env_r: 0.56,
        chorus_mode: 2, ..Default::default() }
}


pub fn funky_clav() -> Patch {
    Patch {
        dco_range: 1, dco_saw: false, dco_pulse: true,
        dco_pwm_mode: 2, dco_pwm: 0.78, dco_sub: 0.18,
        hpf_mode: 2, vcf_freq: 0.34, vcf_res: 0.54, vcf_env: 0.52, vcf_kybd: 0.65,
        vca_level: 0.64, env_a: 0.0, env_d: 0.30, env_s: 0.10, env_r: 0.22,
        chorus_mode: 1, ..Default::default() }
}


pub fn rotary_organ() -> Patch {
    Patch {
        dco_range: 1, dco_saw: false, dco_pulse: true,
        dco_pwm_mode: 1, dco_pwm: 0.55, dco_sub: 0.78,
        hpf_mode: 1, vcf_freq: 0.64, vcf_res: 0.14, vcf_env: 0.08, vcf_kybd: 0.75,
        vca_mode: 1, vca_level: 0.52, env_a: 0.0, env_d: 0.20, env_s: 0.85, env_r: 0.15,
        chorus_mode: 3, ..Default::default() }
}


pub fn acid_bass() -> Patch {
    Patch {
        dco_range: 0, dco_saw: true, dco_pulse: false, dco_sub: 0.45,
        hpf_mode: 0, vcf_freq: 0.22, vcf_res: 0.74, vcf_env: 0.64, vcf_kybd: 0.45,
        vca_level: 0.60, env_a: 0.0, env_d: 0.34, env_s: 0.12, env_r: 0.22,
        chorus_mode: 0, portamento: 0.25, ..Default::default() }
}


// --- Internal DSP Components ---

pub(crate) fn slider_to_attack_sec(s: f64) -> f64 {
    0.0012 * (2500.0f64).powf((s).clamp(0.0f64, 1.0f64))
}


pub(crate) fn slider_to_decay_sec(s: f64) -> f64 {
    0.002 * (6000.0f64).powf((s).clamp(0.0f64, 1.0f64))
}


#[derive(Clone, Copy, Debug)]
pub struct JunoDco {
    pub phase: f64,
    pub sub_phase: f64,
    pub sub_lp: f64,
    pub noise_lp: f64,
    pub saw_lp: f64,
    pub dc_prev_in: f64,
    pub dc_prev_out: f64,
    pub sub_coeff: f64,
    pub noise_coeff: f64,
    pub saw_coeff: f64,
    pub dc_coeff: f64,
    pub rng: Rng,
}
impl Default for JunoDco {
    fn default() -> Self {
        Self {
            phase: 0.0,
            sub_phase: 0.0,
            sub_lp: 0.0,
            noise_lp: 0.0,
            saw_lp: 0.0,
            dc_prev_in: 0.0,
            dc_prev_out: 0.0,
            sub_coeff: 0.8,
            noise_coeff: 0.75,
            saw_coeff: 0.9,
            dc_coeff: 0.998,
            rng: Default::default(),
        }
    }
}


impl JunoDco {
    pub(crate) fn new(seed: u64) -> JunoDco {
    let mut rng = Rng::new(seed);
    let mut p0 = rng.unit();
    let mut sp0 = crate::wrap_phase(0.5 * p0 + if rng.unit() > 0.5 { 0.5 } else { 0.0 });
    // Noise LP fixed below 11 kHz per Retake anti-harshness rule.
    let mut sub_c = 1.0 - (-crate::TAU * 13500.0 * crate::INV_RATE).exp();
    let mut noise_c = 1.0 - (-crate::TAU * 10500.0 * crate::INV_RATE).exp();
    let mut saw_c = 1.0 - (-crate::TAU * 17500.0 * crate::INV_RATE).exp();
    let mut dc_c = (-crate::TAU * 12.0 * crate::INV_RATE).exp();
    JunoDco {
        phase: p0, sub_phase: sp0,
        sub_coeff: sub_c, noise_coeff: noise_c, saw_coeff: saw_c, dc_coeff: dc_c,
        rng, ..Default::default() }
}
}


impl JunoDco {
    #[inline]
    pub(crate) fn tick(&mut self, freq_hz: f64, pulse_width: f64, saw_on: bool, pulse_on: bool, sub_lvl: f64, noise_lvl: f64) -> f64 {
        let mut d = self;
    let mut freq = (freq_hz).clamp(4.0f64, 22000.0f64);
    let mut dt = freq * crate::INV_RATE;
    let mut sub_dt = 0.5 * dt;
    let mut pw = (pulse_width).clamp(0.045f64, 0.50f64);

    d.phase += dt;
    if d.phase >= 1.0 { d.phase -= 1.0 };
    d.sub_phase += sub_dt;
    if d.sub_phase >= 1.0 { d.sub_phase -= 1.0 };

    let mut mix: f64 = 0.0;
    if saw_on {
        let mut saw = 2.0 * d.phase - 1.0 - crate::poly_blep(d.phase, dt);
        let mut curved = saw - 0.055 * (saw * saw - (1.0 / 3.0));
        d.saw_lp = crate::flush_denormal(d.saw_lp + d.saw_coeff * (curved - d.saw_lp));
        mix += 0.45 * d.saw_lp;
    }
    if pulse_on {
        let mut raw = if d.phase < pw { 1.0 } else { -1.0 };
        let mut p_blep = raw + crate::poly_blep(d.phase, dt);
        let mut fall_p = crate::wrap_phase(d.phase - pw);
        let mut pulse = p_blep - crate::poly_blep(fall_p, dt) - (2.0 * pw - 1.0);
        mix += 0.45 * pulse;
    }
    if sub_lvl > 1.0e-5 {
        let mut raw_s = if d.sub_phase < 0.5 { 1.0 } else { -1.0 };
        let mut s_blep = raw_s + crate::poly_blep(d.sub_phase, sub_dt);
        let mut s_fall = crate::wrap_phase(d.sub_phase - 0.5);
        let mut sub = s_blep - crate::poly_blep(s_fall, sub_dt);
        d.sub_lp = crate::flush_denormal(d.sub_lp + d.sub_coeff * (sub - d.sub_lp));
        mix += 0.42 * sub_lvl * d.sub_lp;
    }
    if noise_lvl > 1.0e-5 {
        let mut raw_n = d.rng.noise();
        d.noise_lp = crate::flush_denormal(d.noise_lp + d.noise_coeff * (raw_n - d.noise_lp));
        mix += 0.38 * noise_lvl * d.noise_lp;
    }

    let mut dc_out = crate::flush_denormal(mix - d.dc_prev_in + d.dc_coeff * d.dc_prev_out);
    d.dc_prev_in = mix;
    d.dc_prev_out = dc_out;
    dc_out
}
}


#[derive(Clone, Copy, Debug)]
pub struct JunoHpf {
    pub mode: i64,
    pub f_dc: crate::OnePole,
    pub f_sub: crate::OnePole,
    pub f_shelf: crate::OnePole,
    pub f_hp2: crate::OnePole,
    pub f_hp3: crate::OnePole,
}
impl Default for JunoHpf {
    fn default() -> Self {
        Self {
            mode: 1,
            f_dc: Default::default(),
            f_sub: Default::default(),
            f_shelf: Default::default(),
            f_hp2: Default::default(),
            f_hp3: Default::default(),
        }
    }
}


impl JunoHpf {
    pub(crate) fn new(mode: i64) -> JunoHpf {
    JunoHpf {
        mode: (mode).clamp(0, 3),
        f_dc: crate::OnePole::new(20.0),
        f_sub: crate::OnePole::new(26.0),
        f_shelf: crate::OnePole::new(135.0),
        f_hp2: crate::OnePole::new(225.0),
        f_hp3: crate::OnePole::new(720.0), ..Default::default() }
}
}


impl JunoHpf {
    #[inline]
    pub(crate) fn tick(&mut self, x: f64) -> f64 {
        let mut h = self;
    if h.mode == 0 {
        let mut sub_prot = h.f_sub.hp(x);
        sub_prot + 1.15 * h.f_shelf.lp(sub_prot)
    } else if h.mode == 1 {
        h.f_dc.hp(x)
    } else if h.mode == 2 {
        h.f_hp2.hp(x)
    } else {
        h.f_hp3.hp(x)
    }
}
}


/// 2x-oversampled Roland IR3109 quad-OTA 24 dB/oct nonlinear ZDF VCF.
#[derive(Clone, Copy, Debug)]
pub struct JunoVcf {
    pub s0: f64,
    pub s1: f64,
    pub s2: f64,
    pub s3: f64,
    pub last_y4: f64,
    pub k: f64,
    pub comp: f64,
    pub up: crate::Halfband2xUp,
    pub decim: crate::Halfband2x,
    pub rng: Rng,
}
impl Default for JunoVcf {
    fn default() -> Self {
        Self {
            s0: 0.0,
            s1: 0.0,
            s2: 0.0,
            s3: 0.0,
            last_y4: 0.0,
            k: 0.0,
            comp: 1.0,
            up: Default::default(),
            decim: Default::default(),
            rng: Default::default(),
        }
    }
}


impl JunoVcf {
    pub(crate) fn new(seed: u64, res01: f64) -> JunoVcf {
    let mut r = (res01).clamp(0.0f64, 1.0f64);
    let mut k = 4.48 * (r).powf(0.92f64);
    let mut comp = 1.0 + 0.48 * (k * 0.25);
    JunoVcf {
        k, comp,
        up: crate::Halfband2xUp { ..Default::default() },
        decim: crate::Halfband2x { ..Default::default() },
        rng: Rng::new(seed), ..Default::default() }
}
}


#[inline]
pub(crate) fn solve_ota_stage(x: f64, state: f64, g: f64) -> (f64, f64) {
    let mut vt = 4.2;
    let mut inv_vt = 1.0 / 4.2;
    let mut y = (g * x + state) / (1.0 + g);
    for _ in 0..2u64 {
        let mut diff = (x - y) * inv_vt;
        let mut th = crate::fast_tanh(diff);
        let mut sech2 = (1.0e-6f64).max(1.0f64 - th * th);
        let mut f = y - state - g * vt * th;
        let mut df = 1.0 + g * sech2;
        y -= f / df;
    }
    let mut sech2_f = crate::fast_sech2((x - y) * inv_vt);
    let mut g_eff = g * sech2_f;
    (y, g_eff / (1.0 + g_eff))
}


impl JunoVcf {
    #[inline]
    pub(crate) fn tick_os(&mut self, x_in: f64, g: f64, k: f64, comp: f64) -> f64 {
        let mut v = self;
    let mut thermal = 2.0e-6 * v.rng.noise();
    let mut driven = x_in * comp + thermal;
    let mut fb_vt = 0.55;
    let mut inv_fb_vt = 1.0 / 0.55;
    let mut y4_est = v.last_y4;

    for _ in 0..4u64 {
        let mut fb_sc = y4_est * inv_fb_vt;
        let mut fb_sat = fb_vt * crate::fast_tanh(fb_sc);
        let mut fb_deriv = crate::fast_sech2(fb_sc);
        let mut u0 = driven - k * fb_sat;

        let mut r1 = solve_ota_stage(u0, v.s0, g);
        let mut r2 = solve_ota_stage(r1.0, v.s1, g);
        let mut r3 = solve_ota_stage(r2.0, v.s2, g);
        let mut r4 = solve_ota_stage(r3.0, v.s3, g);
        let mut err = y4_est - r4.0;
        if err.abs() < 1.0e-8 {
            y4_est = r4.0;
            break;
        }
        let mut d_casc = r1.1 * r2.1 * r3.1 * r4.1;
        y4_est -= err / (1.0 + k * fb_deriv * d_casc);
    }

    let mut fb_final = fb_vt * crate::fast_tanh(y4_est * inv_fb_vt);
    let mut u0_f = driven - k * fb_final;
    let mut y1 = solve_ota_stage(u0_f, v.s0, g).0;
    let mut y2 = solve_ota_stage(y1, v.s1, g).0;
    let mut y3 = solve_ota_stage(y2, v.s2, g).0;
    let mut y4 = solve_ota_stage(y3, v.s3, g).0;

    v.s0 = crate::flush_denormal(2.0 * y1 - v.s0);
    v.s1 = crate::flush_denormal(2.0 * y2 - v.s1);
    v.s2 = crate::flush_denormal(2.0 * y3 - v.s2);
    v.s3 = crate::flush_denormal(2.0 * y4 - v.s3);
    v.last_y4 = y4;
    y4
}
}


impl JunoVcf {
    #[inline]
    pub(crate) fn tick(&mut self, x: f64, cutoff_hz: f64) -> f64 {
        let mut v = self;
    let mut os_rate = 2.0 * crate::RATE;
    let mut fc = (cutoff_hz).clamp(7.0f64, (22000.0f64).min(0.43f64 * os_rate));
    let mut g = (crate::PI * fc / os_rate).tan();

    let mut os_in = v.up.upsample(x);
    let mut y_os0 = v.tick_os(os_in.0, g, v.k, v.comp);
    let mut y_os1 = v.tick_os(os_in.1, g, v.k, v.comp);

    v.decim.decimate(y_os0, y_os1)
}
}


#[derive(Clone, Copy, Debug)]
pub struct JunoEnv {
    pub stage: i64,
    pub value: f64,
    pub att_coeff: f64,
    pub dec_coeff: f64,
    pub rel_coeff: f64,
    pub sustain: f64,
}
impl Default for JunoEnv {
    fn default() -> Self {
        Self {
            stage: 0,
            value: 0.0,
            att_coeff: 0.1,
            dec_coeff: 0.01,
            rel_coeff: 0.01,
            sustain: 0.75,
        }
    }
}


impl JunoEnv {
    pub(crate) fn new(a_s: f64, d_s: f64, s_lvl: f64, r_s: f64, time_scale: f64) -> JunoEnv {
    let mut a_sec = (0.0005f64).max(slider_to_attack_sec(a_s) * time_scale);
    let mut d_sec = (0.001f64).max(slider_to_decay_sec(d_s) * time_scale);
    let mut r_sec = (0.001f64).max(slider_to_decay_sec(r_s) * time_scale);
    JunoEnv {
        stage: 0, value: 0.0,
        att_coeff: 1.0 - (-1.51982575 / (a_sec * crate::RATE)).exp(),
        dec_coeff: 1.0 - (-4.60517 / (d_sec * crate::RATE)).exp(),
        rel_coeff: 1.0 - (-4.60517 / (r_sec * crate::RATE)).exp(),
        sustain: (s_lvl).clamp(0.0f64, 1.0f64), ..Default::default() }
}
}


impl JunoEnv {
    #[inline]
    pub(crate) fn tick(&mut self, gate_open: bool) -> f64 {
        let mut e = self;
    if !gate_open && e.stage < 3 { e.stage = 3 };
    if e.stage == 0 {
        e.value += e.att_coeff * (1.28 - e.value);
        if e.value >= 1.0 {
            e.value = 1.0;
            e.stage = 1;
        }
    } else if e.stage == 1 {
        e.value += e.dec_coeff * (e.sustain - e.value);
        if (e.value - e.sustain).abs() < 1.0e-5 {
            e.value = e.sustain;
            e.stage = 2;
        }
    } else if e.stage == 2 {
        e.value = e.sustain;
    } else if e.stage == 3 {
        e.value += e.rel_coeff * (0.0 - e.value);
        if e.value <= 1.0e-5 {
            e.value = 0.0;
            e.stage = 4;
        }
    } else {
        e.value = 0.0;
    }
    e.value
}
}


/// MN3009 Dual-BBD Anti-Phase Stereo Chorus.
#[derive(Clone, Debug)]
pub struct JunoChorus {
    pub mode: i64,
    pub wet_gain: f64,
    pub min_ms: f64,
    pub max_ms: f64,
    pub rate_hz: f64,
    pub sine_blend: f64,
    pub lfo_phase: f64,
    pub buf_l: crate::DelayLine,
    pub buf_r: crate::DelayLine,
    pub pre_lpf: crate::Biquad,
    pub post_lpf_l: crate::Biquad,
    pub post_lpf_r: crate::Biquad,
    pub post1_l: crate::OnePole,
    pub post1_r: crate::OnePole,
    pub emph_pre: crate::OnePole,
    pub de_l: crate::OnePole,
    pub de_r: crate::OnePole,
}
impl Default for JunoChorus {
    fn default() -> Self {
        Self {
            mode: 0,
            wet_gain: 0.0,
            min_ms: 0.0,
            max_ms: 0.0,
            rate_hz: 0.0,
            sine_blend: 0.0,
            lfo_phase: 0.0,
            buf_l: Default::default(),
            buf_r: Default::default(),
            pre_lpf: Default::default(),
            post_lpf_l: Default::default(),
            post_lpf_r: Default::default(),
            post1_l: Default::default(),
            post1_r: Default::default(),
            emph_pre: Default::default(),
            de_l: Default::default(),
            de_r: Default::default(),
        }
    }
}


impl JunoChorus {
    pub(crate) fn new(mode: i64) -> JunoChorus {
    let mut m = (mode).clamp(0, 3);
    let mut wet = if m == 1 { 0.62 } else if m == 2 { 0.68 } else if m == 3 { 0.66 } else { 0.0 };
    let mut min_ms = if m == 1 { 1.66 } else if m == 2 { 1.54 } else if m == 3 { 2.75 } else { 1.66 };
    let mut max_ms = if m == 1 { 5.35 } else if m == 2 { 5.15 } else if m == 3 { 3.65 } else { 5.35 };
    let mut rate = if m == 1 { 0.513 } else if m == 2 { 0.863 } else if m == 3 { 9.75 } else { 0.513 };
    let mut sb = if m == 1 { 0.08 } else if m == 2 { 0.10 } else if m == 3 { 0.75 } else { 0.0 };
    let mut pre = crate::Biquad { ..Default::default() };
    pre.set_lowpass(10500.0, 0.70710678);
    let mut post_l = crate::Biquad { ..Default::default() };
    post_l.set_lowpass(10200.0, 0.70710678);
    let mut post_r = crate::Biquad { ..Default::default() };
    post_r.set_lowpass(10200.0, 0.70710678);
    JunoChorus {
        mode: m, wet_gain: wet, min_ms, max_ms, rate_hz: rate, sine_blend: sb,
        buf_l: crate::DelayLine::new(1500),
        buf_r: crate::DelayLine::new(1500),
        pre_lpf: pre, post_lpf_l: post_l, post_lpf_r: post_r,
        post1_l: crate::OnePole::new(10200.0),
        post1_r: crate::OnePole::new(10200.0),
        emph_pre: crate::OnePole::new(3200.0),
        de_l: crate::OnePole::new(3200.0),
        de_r: crate::OnePole::new(3200.0), ..Default::default() }
}
}


impl JunoChorus {
    #[inline]
    pub(crate) fn tick(&mut self, x: f64) -> (f64, f64) {
        let mut c = self;
    if c.mode == 0 { return (x, x) }
    c.lfo_phase = crate::wrap_phase(c.lfo_phase + c.rate_hz * crate::INV_RATE);
    let mut tri = if c.lfo_phase < 0.5 { 4.0 * c.lfo_phase - 1.0 } else { 3.0 - 4.0 * c.lfo_phase };
    let mut sv = (crate::TAU * (c.lfo_phase - 0.25)).sin();
    let mut lfo = (1.0 - c.sine_blend) * tri + c.sine_blend * sv;

    let mut lp_pre = c.emph_pre.lp(x);
    let mut emph = x + 0.28 * (x - lp_pre);
    let mut bbd_in = crate::soft_knee_limit(c.pre_lpf.process(emph), 0.95, 1.45);

    c.buf_l.write(bbd_in);
    c.buf_r.write(bbd_in);

    let mut center_ms = 0.5 * (c.min_ms + c.max_ms);
    let mut depth_ms = 0.5 * (c.max_ms - c.min_ms);
    let mut d_l = (center_ms + depth_ms * lfo) * 0.001 * crate::RATE;
    let mut d_r = (center_ms - depth_ms * lfo) * 0.001 * crate::RATE;

    let mut raw_l = c.buf_l.read_hermite(d_l);
    let mut raw_r = c.buf_r.read_hermite(d_r);

    let mut filt_l = c.post1_l.lp(c.post_lpf_l.process(raw_l));
    let mut filt_r = c.post1_r.lp(c.post_lpf_r.process(raw_r));

    let mut wet_l = filt_l - 0.22 * (filt_l - c.de_l.lp(filt_l));
    let mut wet_r = filt_r - 0.22 * (filt_r - c.de_r.lp(filt_r));

    let mut dry_g = 1.0 - 0.34 * c.wet_gain;
    let mut wet_g = 0.88 * c.wet_gain;
    (dry_g * x + wet_g * wet_l, dry_g * x + wet_g * wet_r)
}
}


#[derive(Clone, Copy, Debug)]
pub struct VoiceState {
    pub dco: JunoDco,
    pub hpf: JunoHpf,
    pub vcf: JunoVcf,
    pub env: JunoEnv,
    pub gate_val: f64,
    pub cur_midi: f64,
    pub target_midi: f64,
    pub cutoff_cal_semi: f64,
    pub res_cal: f64,
    pub env_scale: f64,
    pub pitch_cal_cents: f64,
    pub pw_cal: f64,
}
impl Default for VoiceState {
    fn default() -> Self {
        Self {
            dco: Default::default(),
            hpf: Default::default(),
            vcf: Default::default(),
            env: Default::default(),
            gate_val: 0.0,
            cur_midi: 60.0,
            target_midi: 60.0,
            cutoff_cal_semi: 0.0,
            res_cal: 0.0,
            env_scale: 1.0,
            pitch_cal_cents: 0.0,
            pw_cal: 0.0,
        }
    }
}


/// Renders one note (or chord) through the JUNO-X 60 engine.
pub fn play(t: Trigger, p: Patch) -> Sound {
    let mut rel_sec = if p.vca_mode == 1 { 0.04 } else { (slider_to_decay_sec(p.env_r)).min(3.0f64) };
    let mut out = Sound::new_capped(t.gate + rel_sec + 0.02, t.max_frames);
    let mut pitches = crate::trigger_pitches(t.clone(), 261.625565);
    let mut n_voices = pitches.len() as u64;
    let mut norm = 1.0 / (n_voices as f64).sqrt();

    let mut voices: Vec<VoiceState> = Vec::new();
    let mut age = (p.analog_age).clamp(0.0f64, 1.0f64);
    let mut from_midi = if t.from_hz > 0.0 { crate::hz_to_midi(t.from_hz) } else { 0.0 };

    for k in 0..n_voices {
        let mut target_m = crate::hz_to_midi(pitches[(k) as usize]);
        let mut start_m = if k == 0 && t.from_hz > 0.0 { from_midi } else { target_m };
        let mut cal_idx = k % 6;
        let mut cut_cal = if cal_idx == 0 { 0.16 } else if cal_idx == 1 { -0.19 } else if cal_idx == 2 { 0.08 } else if cal_idx == 3 { -0.11 } else if cal_idx == 4 { 0.22 } else { -0.15 };
        let mut r_cal = if cal_idx == 0 { 0.010 } else if cal_idx == 1 { -0.012 } else if cal_idx == 2 { 0.006 } else if cal_idx == 3 { 0.014 } else if cal_idx == 4 { -0.008 } else { -0.009 };
        let mut e_sc = if cal_idx == 0 { 0.965 } else if cal_idx == 1 { 1.042 } else if cal_idx == 2 { 0.988 } else if cal_idx == 3 { 1.028 } else if cal_idx == 4 { 0.954 } else { 1.031 };
        let mut p_cal = if cal_idx == 0 { 1.1 } else if cal_idx == 1 { -1.4 } else if cal_idx == 2 { 0.6 } else if cal_idx == 3 { -0.8 } else if cal_idx == 4 { 1.6 } else { -1.0 };
        let mut pw_cal = if cal_idx == 0 { 0.005 } else if cal_idx == 1 { -0.006 } else if cal_idx == 2 { 0.003 } else if cal_idx == 3 { -0.004 } else if cal_idx == 4 { 0.007 } else { -0.005 };
        let mut env_sc = 1.0 + age * (e_sc - 1.0);
        let mut res_eff = (p.vcf_res + age * r_cal).clamp(0.0f64, 1.0f64);
        voices.push(VoiceState {
            dco: JunoDco::new(crate::mix_seed(t.seed, k * 2 + 1)),
            hpf: JunoHpf::new(p.hpf_mode),
            vcf: JunoVcf::new(crate::mix_seed(t.seed, k * 2 + 2), res_eff),
            env: JunoEnv::new(p.env_a, p.env_d, p.env_s, p.env_r, env_sc),
            cur_midi: start_m,
            target_midi: target_m,
            cutoff_cal_semi: age * cut_cal,
            res_cal: age * r_cal,
            env_scale: env_sc,
            pitch_cal_cents: age * p_cal,
            pw_cal: age * pw_cal, ..Default::default() })
    }

    let mut chorus = JunoChorus::new(p.chorus_mode);
    let mut lfo_rate_hz = 0.12 * (208.333f64).powf((p.lfo_rate).clamp(0.0f64, 1.0f64));
    let mut lfo_delay_sec = if p.lfo_delay < 0.005 { 0.0 } else { 3.5 * p.lfo_delay * p.lfo_delay };
    let mut lfo_phase: f64 = 0.0;
    let mut lfo_delay_env: f64 = if lfo_delay_sec <= 0.001 { 1.0 } else { 0.0 };
    let mut range_semi = (p.dco_range - 1) as f64 * 12.0;
    let mut vca_db = (p.vca_level - 0.5) * 20.0;
    let mut vca_gain = crate::db_to_gain(vca_db);
    let mut glide_sec = if p.portamento > 0.002 { 0.004 * (220.0f64).powf(p.portamento) } else if t.from_hz > 0.0 { 0.09 } else { 0.0 };
    let mut glide_coeff = if glide_sec > 0.0 { 1.0 - (-1.0 / (glide_sec * crate::RATE)).exp() } else { 1.0 };
    let mut gate_att = 1.0 - (-4.6 / (0.0018 * crate::RATE)).exp();
    let mut gate_rel = 1.0 - (-4.6 / (0.0038 * crate::RATE)).exp();
    let mut env_sign = if p.vcf_env_pol == 0 { 1.0 } else { -1.0 };
    let mut dco_lfo_depth = 6.5 * p.dco_lfo * p.dco_lfo;

    let mut n_frames = out.frames();
    for i in 0..n_frames {
        let mut s = i as f64 * crate::INV_RATE;
        let mut gate_open = s < t.gate;

        lfo_phase = crate::wrap_phase(lfo_phase + lfo_rate_hz * crate::INV_RATE);
        let mut tri = if lfo_phase < 0.5 { 4.0 * lfo_phase - 1.0 } else { 3.0 - 4.0 * lfo_phase };
        let mut analog_tri = tri - 0.035 * tri * tri * tri;
        if lfo_delay_sec > 0.001 && gate_open {
            let mut wait_t = 0.35 * lfo_delay_sec;
            let mut ramp_t = (0.01f64).max(0.65f64 * lfo_delay_sec);
            if s > wait_t {
                lfo_delay_env = ((s - wait_t) / ramp_t).clamp(0.0f64, 1.0f64);
            }
        }
        let mut lfo_val = analog_tri * lfo_delay_env;

        let mut mono_sum: f64 = 0.0;
        let mut trace_level: f64 = 0.0;
        let mut trace_cutoff: f64 = 0.0;
        let mut trace_pw: f64 = 0.5;

        for k in 0..n_voices {
            voices[(k) as usize].cur_midi += glide_coeff * (voices[(k) as usize].target_midi - voices[(k) as usize].cur_midi);
            let mut env_v = voices[(k) as usize].env.tick(gate_open);
            let mut g_target = if gate_open { 1.0 } else { 0.0 };
            let mut g_coeff = if gate_open { gate_att } else { gate_rel };
            voices[(k) as usize].gate_val += g_coeff * (g_target - voices[(k) as usize].gate_val);
            let mut vca_env = if p.vca_mode == 1 { voices[(k) as usize].gate_val } else { env_v };

            let mut eff_midi = voices[(k) as usize].cur_midi + range_semi + lfo_val * dco_lfo_depth + voices[(k) as usize].pitch_cal_cents / 100.0;
            let mut dco_hz = crate::midi_to_hz(eff_midi);

            let mut pwm_mod = if p.dco_pwm_mode == 1 {
                p.dco_pwm
            } else if p.dco_pwm_mode == 0 {
                0.5 * (lfo_val + 1.0) * p.dco_pwm
            } else {
                env_v * p.dco_pwm
            };
            let mut pw = (0.50 - 0.452 * (pwm_mod).clamp(0.0f64, 1.0f64) + voices[(k) as usize].pw_cal).clamp(0.045f64, 0.50f64);

            let mut dco_out = voices[(k) as usize].dco.tick(dco_hz, pw, p.dco_saw, p.dco_pulse, p.dco_sub, p.dco_noise);
            let mut hpf_out = voices[(k) as usize].hpf.tick(dco_out);

            let mut base_oct = p.vcf_freq * 10.15;
            let mut kybd_semi = (voices[(k) as usize].cur_midi - 60.0) * p.vcf_kybd;
            let mut env_oct = env_sign * env_v * p.vcf_env * 8.5;
            let mut lfo_oct = lfo_val * p.vcf_lfo * 4.0;
            let mut total_oct = base_oct + (kybd_semi + voices[(k) as usize].cutoff_cal_semi) / 12.0 + env_oct + lfo_oct;
            let mut cutoff_hz = 16.3516 * ((total_oct).clamp(-1.2f64, 10.6f64)).exp2();
            let mut vcf_out = voices[(k) as usize].vcf.tick(hpf_out, cutoff_hz);

            let mut raw_vca = vcf_out * vca_env * vca_gain * 0.78;
            let mut voice_out = crate::soft_knee_limit(raw_vca, 1.35, 2.15);
            mono_sum += voice_out;

            if n_voices == 1 {
                out.trace("pitch", "Hz", i, dco_hz)
            } else {
                out.trace_note(k, "pitch", "Hz", i, dco_hz)
            }
            if k == 0 {
                trace_level = vca_env * t.gain;
                trace_cutoff = cutoff_hz;
                trace_pw = pw;
            }
        }

        out.trace("level", "", i, trace_level);
        out.trace("cutoff", "Hz", i, trace_cutoff);
        if p.dco_pulse && p.dco_pwm > 0.01 {
            out.trace("pwm", "", i, trace_pw)
        }

        let mut bus = mono_sum * norm;
        let mut stereo = chorus.tick(bus);
        let mut gain = p.output_gain * t.gain;
        let mut left = crate::soft_knee_limit(stereo.0 * gain, 0.45, 0.62);
        let mut right = crate::soft_knee_limit(stereo.1 * gain, 0.45, 0.62);
        out.set(i, left, right)
    }
    out
}

