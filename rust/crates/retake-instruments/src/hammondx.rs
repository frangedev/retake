#![allow(unused_mut, unused_variables, unused_assignments, dead_code, non_snake_case, unused_parens, unused_imports)]
use retake_engine::{Rng, Sound, Trigger};
use crate::*;

fn vec_filled<T: Clone>(n: u64, v: T) -> Vec<T> {
    vec![v; n as usize]
}


// Pure Blood port of NodeTool's HammondX B-3:
// - 91-tonewheel additive generator with exact 60Hz B-3 synchronous motor gear ratios
//   (authentic sub-cent interval beating + lower/upper manual foldback + complex bass wheels)
// - 9 drawbars (16', 5 1/3', 8', 4', 2 2/3', 2', 1 3/5', 1 1/3', 1') with 3 dB/step taper
// - 2nd / 3rd harmonic percussion (soft/normal, fast/slow RC decay, 1' drawbar steal)
// - Busbar contact-arc key click (3.4 kHz resonant bandpass + 380 Hz wooden keybed thump)
// - Scanner Vibrato / Chorus (Off, V1, C1, V2, C2, V3, C3) at 6.89 Hz with LC line box filter
// - AO-28 asymmetric triode + 6550 push-pull tube preamp with transformer iron warmth & sag
// - Leslie 122/147 dual-rotor speaker (800 Hz Linkwitz-Riley crossover, horn & counter-rotating
//   bass drum Doppler delay + directional AM + HF dispersion + cabinet body resonances)

/// Patch parameters for HammondX B-3 (matching NodeTool HammondPreset).
#[derive(Clone, Copy, Debug)]
pub struct Patch {
    pub drawbars: [i64; 9],
    pub perc_on: bool,
    pub perc_soft: bool,
    pub perc_fast: bool,
    pub perc_third: bool,
    pub vibrato_mode: i64,
    pub key_click: f64,
    pub generator_age: f64,
    pub lower_foldback: bool,
    pub swell: f64,
    pub drive: f64,
    pub body_warmth: f64,
    pub leslie_bypass: bool,
    pub leslie_speed: i64,
    pub leslie_horn_level: f64,
    pub leslie_mic_dist: f64,
    pub leslie_stereo_width: f64,
    pub output_gain: f64,
}
impl Default for Patch {
    fn default() -> Self {
        Self {
            drawbars: [8, 8, 8, 0, 0, 0, 0, 0, 0],
            perc_on: true,
            perc_soft: false,
            perc_fast: true,
            perc_third: true,
            vibrato_mode: 6,
            key_click: 0.55,
            generator_age: 0.45,
            lower_foldback: true,
            swell: 0.85,
            drive: 0.30,
            body_warmth: 0.55,
            leslie_bypass: false,
            leslie_speed: 1,
            leslie_horn_level: 0.55,
            leslie_mic_dist: 0.35,
            leslie_stereo_width: 0.85,
            output_gain: 0.38,
        }
    }
}


// --- Factory Presets (ported from Presets.h) ---

pub fn jimmy_jazz() -> Patch {
    Patch {
        drawbars: [8, 8, 8, 0, 0, 0, 0, 0, 0],
        perc_on: true, perc_soft: false, perc_fast: true, perc_third: true,
        vibrato_mode: 6, key_click: 0.58, generator_age: 0.45, lower_foldback: true,
        swell: 0.84, drive: 0.18, body_warmth: 0.55,
        leslie_bypass: false, leslie_speed: 1, leslie_horn_level: 0.58, leslie_mic_dist: 0.32, leslie_stereo_width: 0.85, ..Default::default() }
}


pub fn gospel_shout() -> Patch {
    Patch {
        drawbars: [8, 8, 8, 6, 4, 6, 4, 4, 8],
        perc_on: false, perc_soft: false, perc_fast: true, perc_third: false,
        vibrato_mode: 6, key_click: 0.52, generator_age: 0.48, lower_foldback: true,
        swell: 0.90, drive: 0.34, body_warmth: 0.58,
        leslie_bypass: false, leslie_speed: 2, leslie_horn_level: 0.62, leslie_mic_dist: 0.36, leslie_stereo_width: 0.90, ..Default::default() }
}


pub fn deep_purple_growl() -> Patch {
    Patch {
        drawbars: [8, 8, 8, 8, 5, 4, 2, 0, 0],
        perc_on: true, perc_soft: false, perc_fast: true, perc_third: true,
        vibrato_mode: 0, key_click: 0.72, generator_age: 0.62, lower_foldback: false,
        swell: 0.94, drive: 0.82, body_warmth: 0.65,
        leslie_bypass: false, leslie_speed: 2, leslie_horn_level: 0.62, leslie_mic_dist: 0.24, leslie_stereo_width: 0.82, ..Default::default() }
}


pub fn green_onions() -> Patch {
    Patch {
        drawbars: [8, 8, 8, 8, 0, 0, 0, 0, 0],
        perc_on: true, perc_soft: false, perc_fast: true, perc_third: false,
        vibrato_mode: 6, key_click: 0.66, generator_age: 0.52, lower_foldback: true,
        swell: 0.88, drive: 0.40, body_warmth: 0.58,
        leslie_bypass: false, leslie_speed: 1, leslie_horn_level: 0.60, leslie_mic_dist: 0.28, leslie_stereo_width: 0.80, ..Default::default() }
}


pub fn whiter_shade() -> Patch {
    Patch {
        drawbars: [6, 8, 8, 6, 0, 0, 0, 0, 0],
        perc_on: false, perc_soft: true, perc_fast: false, perc_third: false,
        vibrato_mode: 6, key_click: 0.35, generator_age: 0.40, lower_foldback: true,
        swell: 0.80, drive: 0.22, body_warmth: 0.55,
        leslie_bypass: false, leslie_speed: 1, leslie_horn_level: 0.48, leslie_mic_dist: 0.45, leslie_stereo_width: 0.88, ..Default::default() }
}


pub fn full_organ() -> Patch {
    Patch {
        drawbars: [8, 8, 8, 8, 8, 8, 8, 8, 8],
        perc_on: false, perc_soft: false, perc_fast: true, perc_third: true,
        vibrato_mode: 6, key_click: 0.60, generator_age: 0.50, lower_foldback: true,
        swell: 0.92, drive: 0.60, body_warmth: 0.65,
        leslie_bypass: false, leslie_speed: 2, leslie_horn_level: 0.55, leslie_mic_dist: 0.35, leslie_stereo_width: 0.90,
        output_gain: 0.32, ..Default::default() }
}


pub fn funky_click_stabs() -> Patch {
    Patch {
        drawbars: [8, 5, 8, 6, 3, 5, 0, 3, 6],
        perc_on: true, perc_soft: false, perc_fast: true, perc_third: false,
        vibrato_mode: 0, key_click: 0.88, generator_age: 0.55, lower_foldback: true,
        swell: 0.90, drive: 0.52, body_warmth: 0.60,
        leslie_bypass: false, leslie_speed: 0, leslie_horn_level: 0.56, leslie_mic_dist: 0.24, leslie_stereo_width: 0.72, ..Default::default() }
}


// --- Tonewheel Constants & Ratios (ported from HammondConstants.h) ---

pub(crate) fn tonewheel_freq(wheel: i64) -> f64 {
    let mut w = (wheel).clamp(0, 90);
    let mut pc = (w % 12) as u64;
    let mut oct = (w / 12) as u64;
    let mut nums: [f64; 12] = [85.0, 71.0, 67.0, 105.0, 103.0, 84.0, 74.0, 98.0, 96.0, 88.0, 67.0, 108.0];
    let mut dens: [f64; 12] = [104.0, 82.0, 73.0, 108.0, 100.0, 77.0, 64.0, 80.0, 74.0, 64.0, 46.0, 70.0];
    let mut oct_mult = (oct as f64).exp2();
    40.0 * oct_mult * (nums[(pc) as usize] / dens[(pc) as usize])
}


pub(crate) fn folded_wheel(midi_note: i64, drawbar: u64, lower_foldback: bool) -> i64 {
    let mut offsets: [i64; 9] = [-12, 7, 0, 12, 19, 24, 28, 31, 36];
    let mut w = (midi_note - 24) + offsets[(drawbar) as usize];
    let mut lo = if lower_foldback { 12 } else { 0 };
    while w < lo { w += 12 };
    while w >= 91 { w -= 12 };
    w
}


pub(crate) fn drawbar_gain(setting: i64) -> f64 {
    let mut s = (setting).clamp(0, 8);
    if s <= 0 { return 0.0 }
    let mut db = -21.0 + (s - 1) as f64 * 3.0;
    crate::db_to_gain(db)
}


#[inline]
pub(crate) fn wheel_sample(wheel_idx: i64, phase: f64, warm_blend: f64) -> f64 {
    let mut t = crate::TAU * phase;
    if wheel_idx < 12 {
        // Complex bass tonewheel harmonics
        (t.sin() + 0.34 * (2.0 * t + 0.18).sin() + 0.28 * (3.0 * t + 0.05).sin()
         + 0.12 * (4.0 * t + 0.30).sin() + 0.10 * (5.0 * t).sin() + 0.04 * (6.0 * t).sin()) * 0.72
    } else if wheel_idx < 58 {
        let mut pure = t.sin();
        let mut warm = (pure + 0.055 * (2.0 * t + 0.12).sin() + 0.028 * (3.0 * t).sin()) * 0.96;
        pure + warm_blend * (warm - pure)
    } else {
        t.sin()
    }
}


pub(crate) fn wheel_calib(wheel_idx: i64, age: f64) -> f64 {
    let mut wf = wheel_idx as f64;
    let mut curve: f64 = 1.0;
    if wheel_idx < 24 {
        curve += (1.0 - wf / 24.0) * (0.06 + 0.08 * age);
    }
    let mut mid_d = (wf - 36.0) / 18.0;
    curve += (-mid_d * mid_d).exp() * (0.05 + 0.10 * age);
    if wheel_idx > 68 {
        let mut hf = (wf - 68.0) / 22.0;
        curve *= (0.55f64).max(1.0f64 - hf * hf * (0.06f64 + 0.24f64 * age));
    }
    curve
}


/// Scanner Vibrato / Chorus (V1-V3 / C1-C3).
#[derive(Clone, Debug)]
pub struct ScannerVibrato {
    pub mode: i64,
    pub depth_samples: f64,
    pub dry_mix: f64,
    pub wet_mix: f64,
    pub phase: f64,
    pub lc: crate::Biquad,
    pub delay: crate::DelayLine,
}
impl Default for ScannerVibrato {
    fn default() -> Self {
        Self {
            mode: 0,
            depth_samples: 0.0,
            dry_mix: 0.0,
            wet_mix: 0.0,
            phase: 0.0,
            lc: Default::default(),
            delay: Default::default(),
        }
    }
}


impl ScannerVibrato {
    pub(crate) fn new(mode: i64, init_phase: f64) -> ScannerVibrato {
    let mut m = (mode).clamp(0, 6);
    let mut depth_ms = if m == 1 { 0.42 } else if m == 2 { 0.48 } else if m == 3 { 0.82 } else if m == 4 { 0.90 } else if m == 5 { 1.38 } else if m == 6 { 1.48 } else { 0.0 };
    let mut is_chorus = m == 2 || m == 4 || m == 6;
    let mut dry = if m == 0 { 1.0 } else if is_chorus { 0.56 } else { 0.0 };
    let mut wet = if m == 0 { 0.0 } else if is_chorus { 0.56 } else { 1.0 };
    let mut lc = crate::Biquad { ..Default::default() };
    lc.set_lowpass(3800.0, 0.85);
    ScannerVibrato {
        mode: m, depth_samples: depth_ms * 0.001 * crate::RATE,
        dry_mix: dry, wet_mix: wet, phase: init_phase,
        lc, delay: crate::DelayLine::new(256), ..Default::default() }
}
}


impl ScannerVibrato {
    #[inline]
    pub(crate) fn tick(&mut self, x: f64) -> f64 {
        let mut v = self;
    if v.mode == 0 { return x }
    let mut lc_out = v.lc.process(x);
    v.delay.write(lc_out);
    v.phase = crate::wrap_phase(v.phase + 6.89 * crate::INV_RATE);
    let mut th = crate::TAU * v.phase;
    let mut lfo = 0.5 - 0.465 * th.cos() - 0.035 * (3.0 * th).cos();
    let mut d_samp = 0.00018 * crate::RATE + 2.0 + lfo * v.depth_samples;
    let mut wet = v.delay.read_hermite(d_samp);
    x * v.dry_mix + wet * v.wet_mix
}
}


/// AO-28 Tube Preamp & 6550 Power Stage (2x oversampled + ADAA1 + 4th-order HIIR decimator).
/// All time constants and bias terms are precomputed in `TubePreamp.new` (zero exp/pow in sample loop).
#[derive(Clone, Copy, Debug)]
pub struct TubePreamp {
    pub swell: f64,
    pub drive: f64,
    pub warmth: f64,
    pub sb_c: f64,
    pub st_c: f64,
    pub p_hp_c: f64,
    pub p_lp_c: f64,
    pub swell_gain: f64,
    pub contour: f64,
    pub iron_c: f64,
    pub dc_c: f64,
    pub sag_a: f64,
    pub sag_r: f64,
    pub iron_drv: f64,
    pub inv_iron_drv: f64,
    pub bass_into_tubes: f64,
    pub pre_g: f64,
    pub p_drv: f64,
    pub inv_p_norm: f64,
    pub clean_low: f64,
    pub bias: f64,
    pub tanh_bias: f64,
    pub swell_bass_lp: f64,
    pub swell_treble_lp: f64,
    pub iron_lp: f64,
    pub sag_env: f64,
    pub dc_x1: f64,
    pub dc_y1: f64,
    pub post_lp: f64,
    pub post_hp_x: f64,
    pub post_hp_y: f64,
    pub up: crate::Halfband2xUp,
    pub adaa_triode: crate::AdaaTanh,
    pub adaa_power: crate::AdaaTanh,
    pub decim: crate::Halfband2x,
}
impl Default for TubePreamp {
    fn default() -> Self {
        Self {
            swell: 0.0,
            drive: 0.0,
            warmth: 0.0,
            sb_c: 0.0,
            st_c: 0.0,
            p_hp_c: 0.0,
            p_lp_c: 0.0,
            swell_gain: 0.0,
            contour: 0.0,
            iron_c: 0.0,
            dc_c: 0.0,
            sag_a: 0.0,
            sag_r: 0.0,
            iron_drv: 0.0,
            inv_iron_drv: 0.0,
            bass_into_tubes: 0.0,
            pre_g: 0.0,
            p_drv: 0.0,
            inv_p_norm: 0.0,
            clean_low: 0.0,
            bias: 0.0,
            tanh_bias: 0.0,
            swell_bass_lp: 0.0,
            swell_treble_lp: 0.0,
            iron_lp: 0.0,
            sag_env: 0.0,
            dc_x1: 0.0,
            dc_y1: 0.0,
            post_lp: 0.0,
            post_hp_x: 0.0,
            post_hp_y: 0.0,
            up: Default::default(),
            adaa_triode: Default::default(),
            adaa_power: Default::default(),
            decim: Default::default(),
        }
    }
}


impl TubePreamp {
    pub(crate) fn new(swell_in: f64, drive_in: f64, warmth_in: f64) -> TubePreamp {
    let mut swell = (swell_in).clamp(0.0f64, 1.0f64);
    let mut drive = (drive_in).clamp(0.0f64, 1.0f64);
    let mut warmth = (warmth_in).clamp(0.0f64, 1.0f64);
    let mut os_rate = 2.0 * crate::RATE;
    let mut ds = drive * drive;
    let mut iron_drv = 0.85 + 0.65 * warmth + 0.55 * drive;
    let mut bias = 0.04 + 0.16 * drive;
    let mut swell_gain = if swell > 0.002 {
        crate::db_to_gain(-34.0 + 36.0 * (swell).powf(0.62f64))
    } else {
        0.0
    };
    TubePreamp {
        swell, drive, warmth,
        sb_c: 1.0 - (-crate::TAU * 155.0 * crate::INV_RATE).exp(),
        st_c: 1.0 - (-crate::TAU * 2800.0 * crate::INV_RATE).exp(),
        p_hp_c: (-crate::TAU * 24.0 * crate::INV_RATE).exp(),
        p_lp_c: 1.0 - (-crate::TAU * 8500.0 * crate::INV_RATE).exp(),
        swell_gain,
        contour: (1.0 - swell) * (1.0 - swell),
        iron_c: 1.0 - (-crate::TAU * 240.0 / os_rate).exp(),
        dc_c: (-crate::TAU * 14.0 / os_rate).exp(),
        sag_a: 1.0 - (-1.0 / (os_rate * 0.012)).exp(),
        sag_r: 1.0 - (-1.0 / (os_rate * 0.130)).exp(),
        iron_drv,
        inv_iron_drv: 1.0 / (0.85f64).max(iron_drv * 0.92f64),
        bass_into_tubes: 1.0 - 0.55 * drive,
        pre_g: 0.78 + 1.10 * drive + 3.90 * ds,
        p_drv: 0.92 + 1.15 * ds,
        inv_p_norm: 1.0 / (0.92 + 0.42 * drive + 0.35 * ds),
        clean_low: (0.35 + 0.55 * drive) * (0.65 + 0.45 * warmth),
        bias,
        tanh_bias: bias.tanh(),
        up: crate::Halfband2xUp { ..Default::default() },
        adaa_triode: crate::AdaaTanh { ..Default::default() },
        adaa_power: crate::AdaaTanh { ..Default::default() },
        decim: crate::Halfband2x { ..Default::default() }, ..Default::default() }
}
}


impl TubePreamp {
    #[inline]
    pub(crate) fn core(&mut self, x: f64) -> f64 {
        let mut tp = self;
    tp.iron_lp = crate::flush_denormal(tp.iron_lp + tp.iron_c * (x - tp.iron_lp));
    let mut low = tp.iron_lp;
    let mut mh = x - low;
    let mut warm_low = (low * tp.iron_drv).tanh() * tp.inv_iron_drv;
    let mut tube_in = mh + low * tp.bass_into_tubes;
    let mut sag_f = 1.0 / (1.0 + 0.28 * tp.sag_env * tp.drive);
    let mut sig = tube_in * tp.pre_g * sag_f;
    // Stage 1: AO-28 Asymmetric Triode with ADAA1 anti-aliasing
    let mut triode1 = tp.adaa_triode.process(sig + tp.bias) - tp.tanh_bias;
    // Inter-stage coupling capacitor DC blocker
    let mut coupled = crate::flush_denormal(triode1 - tp.dc_x1 + tp.dc_c * tp.dc_y1);
    tp.dc_x1 = triode1;
    tp.dc_y1 = coupled;
    // Stage 2: 6550 Push-Pull Power Stage with ADAA1 anti-aliasing
    let mut p_out = tp.adaa_power.process(coupled * tp.p_drv) * tp.inv_p_norm;
    let mut ao = p_out.abs();
    let mut sc = if ao > tp.sag_env { tp.sag_a } else { tp.sag_r };
    tp.sag_env = crate::flush_denormal(tp.sag_env + sc * (ao - tp.sag_env));
    (p_out + warm_low * tp.clean_low) * 0.95
}
}


impl TubePreamp {
    #[inline]
    pub(crate) fn tick(&mut self, input: f64) -> f64 {
        let mut tp = self;
    tp.swell_bass_lp = crate::flush_denormal(tp.swell_bass_lp + tp.sb_c * (input - tp.swell_bass_lp));
    tp.swell_treble_lp = crate::flush_denormal(tp.swell_treble_lp + tp.st_c * (input - tp.swell_treble_lp));
    let mut treble = input - tp.swell_treble_lp;
    let mut pre_in = (input + tp.swell_bass_lp * (0.28 * tp.contour + 0.12 * tp.warmth) + treble * (0.24 * tp.contour)) * tp.swell_gain;

    let mut os_in = tp.up.upsample(pre_in);
    let mut y0 = tp.core(os_in.0);
    let mut y1 = tp.core(os_in.1);
    let mut out = tp.decim.decimate(y0, y1);

    let mut hp_out = crate::flush_denormal(out - tp.post_hp_x + tp.p_hp_c * tp.post_hp_y);
    tp.post_hp_x = out;
    tp.post_hp_y = hp_out;
    tp.post_lp = crate::flush_denormal(tp.post_lp + tp.p_lp_c * (hp_out - tp.post_lp));
    tp.post_lp
}
}


/// Leslie 122/147 Rotary Speaker Simulator.
#[derive(Clone, Debug)]
pub struct Leslie {
    pub bypass: bool,
    pub horn_hz: f64,
    pub drum_hz: f64,
    pub horn_phase: f64,
    pub drum_phase: f64,
    pub horn_level: f64,
    pub mic_dist: f64,
    pub stereo_width: f64,
    pub lp1: crate::Biquad,
    pub lp2: crate::Biquad,
    pub hp1: crate::Biquad,
    pub hp2: crate::Biquad,
    pub horn_roll: crate::Biquad,
    pub horn_del: crate::DelayLine,
    pub drum_del: crate::DelayLine,
    pub horn_disp_l: f64,
    pub horn_disp_r: f64,
    pub drum_disp_l: f64,
    pub drum_disp_r: f64,
    pub hc_l: f64,
    pub hc_r: f64,
    pub dc_l: f64,
    pub dc_r: f64,
    pub ctrl_cnt: u64,
}
impl Default for Leslie {
    fn default() -> Self {
        Self {
            bypass: false,
            horn_hz: 0.0,
            drum_hz: 0.0,
            horn_phase: 0.12,
            drum_phase: 0.67,
            horn_level: 0.0,
            mic_dist: 0.0,
            stereo_width: 0.0,
            lp1: Default::default(),
            lp2: Default::default(),
            hp1: Default::default(),
            hp2: Default::default(),
            horn_roll: Default::default(),
            horn_del: Default::default(),
            drum_del: Default::default(),
            horn_disp_l: 0.0,
            horn_disp_r: 0.0,
            drum_disp_l: 0.0,
            drum_disp_r: 0.0,
            hc_l: 0.3,
            hc_r: 0.3,
            dc_l: 0.1,
            dc_r: 0.1,
            ctrl_cnt: 0,
        }
    }
}


impl Leslie {
    pub(crate) fn new(bypass: bool, speed: i64, horn_level: f64, mic_dist: f64, stereo_width: f64, seed_p: f64) -> Leslie {
    let mut h_hz = if speed == 0 { 0.0 } else if speed == 1 { 0.81 } else { 6.82 };
    let mut d_hz = if speed == 0 { 0.0 } else if speed == 1 { 0.69 } else { 5.92 };
    let mut lp1 = crate::Biquad { ..Default::default() }; lp1.set_lowpass(800.0, 0.70710678);
    let mut lp2 = crate::Biquad { ..Default::default() }; lp2.set_lowpass(800.0, 0.70710678);
    let mut hp1 = crate::Biquad { ..Default::default() }; hp1.set_highpass(800.0, 0.70710678);
    let mut hp2 = crate::Biquad { ..Default::default() }; hp2.set_highpass(800.0, 0.70710678);
    let mut hr = crate::Biquad { ..Default::default() }; hr.set_lowpass(7200.0, 0.72);
    Leslie {
        bypass, horn_hz: h_hz, drum_hz: d_hz,
        horn_phase: crate::wrap_phase(0.12 + seed_p * 0.25),
        drum_phase: crate::wrap_phase(0.67 + seed_p * 0.25),
        horn_level: (horn_level).clamp(0.0f64, 1.0f64),
        mic_dist: (mic_dist).clamp(0.0f64, 1.0f64),
        stereo_width: (stereo_width).clamp(0.0f64, 1.0f64),
        lp1, lp2, hp1, hp2, horn_roll: hr,
        horn_del: crate::DelayLine::new(512),
        drum_del: crate::DelayLine::new(512), ..Default::default() }
}
}


impl Leslie {
    #[inline]
    pub(crate) fn tick(&mut self, x: f64) -> (f64, f64) {
        let mut l = self;
    if l.bypass { return (x, x) }
    l.horn_phase = crate::wrap_phase(l.horn_phase + l.horn_hz * crate::INV_RATE);
    l.drum_phase = crate::wrap_phase(l.drum_phase - l.drum_hz * crate::INV_RATE);

    let mut low = l.lp2.process(l.lp1.process(x));
    let mut high = l.horn_roll.process(l.hp2.process(l.hp1.process(x)));
    l.horn_del.write(high);
    l.drum_del.write(low);

    let mut mic_half = 0.15 + 1.05 * l.stereo_width;
    let mut mic_d = 0.42 + 0.95 * l.mic_dist;
    let mut m2s = crate::RATE / 343.0;
    let mut ha = l.horn_phase * crate::TAU;
    let mut da = l.drum_phase * crate::TAU;

    let mut cos_hl = (ha + mic_half).cos();
    let mut cos_hr = (ha - mic_half).cos();
    let mut d_hl = ((mic_d * mic_d + 0.185 * 0.185 - 2.0 * mic_d * 0.185 * cos_hl).sqrt() - (mic_d - 0.185)) * m2s + 4.0;
    let mut d_hr = ((mic_d * mic_d + 0.185 * 0.185 - 2.0 * mic_d * 0.185 * cos_hr).sqrt() - (mic_d - 0.185)) * m2s + 4.0;
    let mut on_hl = 0.5 + 0.5 * cos_hl;
    let mut on_hr = 0.5 + 0.5 * cos_hr;

    let mut cos_dl = (da + mic_half * 0.85).cos();
    let mut cos_dr = (da - mic_half * 0.85).cos();
    let mut d_dl = ((mic_d * mic_d + 0.215 * 0.215 - 2.0 * mic_d * 0.215 * cos_dl).sqrt() - (mic_d - 0.215)) * m2s + 4.0;
    let mut d_dr = ((mic_d * mic_d + 0.215 * 0.215 - 2.0 * mic_d * 0.215 * cos_dr).sqrt() - (mic_d - 0.215)) * m2s + 4.0;
    let mut on_dl = 0.5 + 0.5 * cos_dl;
    let mut on_dr = 0.5 + 0.5 * cos_dr;

    let mut h_l = l.horn_del.read_hermite(d_hl);
    let mut h_r = l.horn_del.read_hermite(d_hr);
    let mut dr_l = l.drum_del.read_hermite(d_dl);
    let mut dr_r = l.drum_del.read_hermite(d_dr);

    let mut am_d = 1.0 - 0.42 * l.mic_dist;
    let mut hlobe_l = (1.0 - 0.62 * am_d) + (0.62 * am_d) * (on_hl * on_hl * 0.82 + 0.18 * (1.0 - on_hl));
    let mut hlobe_r = (1.0 - 0.62 * am_d) + (0.62 * am_d) * (on_hr * on_hr * 0.82 + 0.18 * (1.0 - on_hr));
    let mut dlobe_l = (1.0 - 0.34 * am_d) + (0.34 * am_d) * on_dl;
    let mut dlobe_r = (1.0 - 0.34 * am_d) + (0.34 * am_d) * on_dr;
    if l.ctrl_cnt % 8 == 0 {
        l.hc_l = 1.0 - (-crate::TAU * (2000.0 + 8500.0 * on_hl * on_hl) * crate::INV_RATE).exp();
        l.hc_r = 1.0 - (-crate::TAU * (2000.0 + 8500.0 * on_hr * on_hr) * crate::INV_RATE).exp();
        l.dc_l = 1.0 - (-crate::TAU * (420.0 + 720.0 * on_dl) * crate::INV_RATE).exp();
        l.dc_r = 1.0 - (-crate::TAU * (420.0 + 720.0 * on_dr) * crate::INV_RATE).exp();
    }
    l.ctrl_cnt += 1;
    l.horn_disp_l = crate::flush_denormal(l.horn_disp_l + l.hc_l * (h_l - l.horn_disp_l));
    l.horn_disp_r = crate::flush_denormal(l.horn_disp_r + l.hc_r * (h_r - l.horn_disp_r));
    l.drum_disp_l = crate::flush_denormal(l.drum_disp_l + l.dc_l * (dr_l - l.drum_disp_l));
    l.drum_disp_r = crate::flush_denormal(l.drum_disp_r + l.dc_r * (dr_r - l.drum_disp_r));

    let mut h_gain = (0.72 + 1.35 * l.horn_level) * 0.88;
    let mut d_gain = (1.18 - 0.52 * l.horn_level) * 0.78;
    let mut wl = l.drum_disp_l * dlobe_l * d_gain + l.horn_disp_l * hlobe_l * h_gain;
    let mut wr = l.drum_disp_r * dlobe_r * d_gain + l.horn_disp_r * hlobe_r * h_gain;

    let mut mid = 0.5 * (wl + wr);
    let mut side = 0.5 * (wl - wr) * (0.15 + 0.95 * l.stereo_width);
    (mid + side, mid - side)
}
}


/// Renders one note (or chord) through the HammondX B-3 tonewheel organ engine.
pub fn play(t: Trigger, p: Patch) -> Sound {
    let mut rel_sec = 0.06;
    let mut out = Sound::new_capped(t.gate + rel_sec, t.max_frames);
    let mut pitches = crate::trigger_pitches(t.clone(), 261.625565);
    let mut n_notes = pitches.len() as u64;
    let mut rng = Rng::new(t.seed);

    let mut age = (p.generator_age).clamp(0.0f64, 1.0f64);
    let mut warm_blend = 0.35 + 0.65 * age;
    let mut steal_1ft = p.perc_on;
    let mut perc_db: u64 = if p.perc_third { 4 } else { 3 };

    // Collect active unique tonewheel slots for all chord notes + 9 drawbars
    // Maximum distinct wheel taps per chord: build compact tap list per wheel 0..90
    let mut wheel_gain: [f64; 91] = [0.0; 91];
    let mut wheel_perc: [f64; 91] = [0.0; 91];
    let mut wheel_delay: [u64; 91] = [0; 91];
    for k in 0..n_notes {
        let mut midi = (crate::hz_to_midi(pitches[(k) as usize]).round() as i64).clamp(24, 96);
        for d in 0..9u64 {
            let mut g = if d == 8 && steal_1ft { 0.0 } else { drawbar_gain(p.drawbars[(d) as usize]) };
            let mut w = folded_wheel(midi, d, p.lower_foldback) as u64;
            if g > 0.001 {
                wheel_gain[(w) as usize] += g;
                let mut stag = ((d as f64 / 8.0 * 0.45 + rng.unit() * 0.55) * 0.0018 * crate::RATE) as u64;
                wheel_delay[(w) as usize] = stag;
            }
            if p.perc_on && d == perc_db {
                wheel_perc[(w) as usize] += 1.0;
            }
        }
    }

    // Gather active wheel indices for fast inner loop
    let mut active_w: Vec<u64> = Vec::new();
    let mut w_phases: Vec<f64> = Vec::new();
    let mut w_incs: Vec<f64> = Vec::new();
    let mut w_calibs: Vec<f64> = Vec::new();
    let mut w_gains: Vec<f64> = Vec::new();
    let mut w_percs: Vec<f64> = Vec::new();
    let mut w_delays: Vec<u64> = Vec::new();
    let mut w_envs: Vec<f64> = Vec::new();
    let mut w_closed: Vec<bool> = Vec::new();

    for w in 0..91u64 {
        if wheel_gain[(w) as usize] > 0.001 || wheel_perc[(w) as usize] > 0.001 {
            active_w.push(w);
            w_phases.push(rng.unit());
            w_incs.push(tonewheel_freq(w as i64) * crate::INV_RATE);
            let mut tol = 0.93 + 0.14 * rng.unit();
            w_calibs.push(wheel_calib(w as i64, age) * (1.0 + (tol - 1.0) * (0.20 + 0.80 * age)));
            w_gains.push(wheel_gain[(w) as usize] / (1.0 + 0.16 * wheel_gain[(w) as usize]));
            w_percs.push(wheel_perc[(w) as usize] / (1.0 + 0.20 * wheel_perc[(w) as usize]));
            w_delays.push(wheel_delay[(w) as usize]);
            w_envs.push(0.0);
            w_closed.push(false)
        }
    }

    let mut contact_rise = 1.0 - (-1.0 / (crate::RATE * 0.00024)).exp();
    let mut contact_fall = 1.0 - (-1.0 / (crate::RATE * 0.00075)).exp();
    let mut perc_att_c = 1.0 - (-1.0 / (crate::RATE * 0.0012)).exp();
    let mut perc_dec_c = if p.perc_fast {
        (-1.0 / (crate::RATE * 0.082)).exp()
    } else {
        (-1.0 / (crate::RATE * 0.295)).exp()
    };
    let mut perc_lvl = if p.perc_soft { 0.42 } else { 0.92 };
    let mut main_atten = if p.perc_on && !p.perc_soft { 0.76 } else { 1.0 };

    // Key click resonator (3.4 kHz resonant bandpass + 380 Hz keybed thump)
    let mut r_clk = (-crate::PI * (3400.0 / 2.1) * crate::INV_RATE).exp();
    let mut w0_clk = crate::TAU * 3400.0 * crate::INV_RATE;
    let mut clk_a1 = -2.0 * r_clk * w0_clk.cos();
    let mut clk_a2 = r_clk * r_clk;
    let mut clk_b0 = 1.0 - r_clk;
    let mut clk_lp_c = 1.0 - (-crate::TAU * 380.0 * crate::INV_RATE).exp();
    let mut clk_z1: f64 = 0.0;
    let mut clk_z2: f64 = 0.0;
    let mut clk_lp: f64 = 0.0;

    let mut scanner = ScannerVibrato::new(p.vibrato_mode, rng.unit());
    let mut preamp = TubePreamp::new(p.swell, p.drive, p.body_warmth);
    let mut leslie = Leslie::new(p.leslie_bypass, p.leslie_speed, p.leslie_horn_level, p.leslie_mic_dist, p.leslie_stereo_width, rng.unit());

    let mut motor_phase: f64 = 0.0;
    let mut perc_env: f64 = if p.perc_on { 1.0 } else { 0.0 };
    let mut perc_att: f64 = 0.0;
    let mut n_active = active_w.len() as u64;
    let mut n_frames = out.frames();
    let mut bus_norm = 0.064 * 1.15 / (n_notes as f64).sqrt();

    for i in 0..n_frames {
        let mut s = i as f64 * crate::INV_RATE;
        let mut held = s < t.gate;

        motor_phase = crate::wrap_phase(motor_phase + 20.0 * crate::INV_RATE);
        let mut flutter = 1.0 + 0.00022 * (crate::TAU * motor_phase).sin();

        let mut upper_sum: f64 = 0.0;
        let mut perc_sum: f64 = 0.0;
        let mut click_exc: f64 = 0.0;
        let mut env_peak: f64 = 0.0;

        for j in 0..n_active {
            w_phases[(j) as usize] = crate::wrap_phase(w_phases[(j) as usize] + w_incs[(j) as usize] * flutter);
            let mut wave = wheel_sample(active_w[(j) as usize] as i64, w_phases[(j) as usize], warm_blend) * w_calibs[(j) as usize];

            if held && i < w_delays[(j) as usize] {
                continue;
            }
            if held && !w_closed[(j) as usize] {
                w_closed[(j) as usize] = true;
                let mut cw = if w_gains[(j) as usize] > 0.001 { 0.35 + 0.65 * (w_gains[(j) as usize]).min(1.0f64) } else { 0.45 };
                click_exc += (wave * 0.72 + rng.noise() * 0.42) * cw;
            }
            let mut target = if held { 1.0 } else { 0.0 };
            let mut coeff = if held { contact_rise } else { contact_fall };
            w_envs[(j) as usize] = crate::flush_denormal(w_envs[(j) as usize] + coeff * (target - w_envs[(j) as usize]));
            let mut ev = w_envs[(j) as usize];
            if ev > env_peak { env_peak = ev };
            if ev > 1.0e-5 {
                upper_sum += ev * w_gains[(j) as usize] * wave;
                if p.perc_on && w_percs[(j) as usize] > 0.001 {
                    perc_sum += ev * w_percs[(j) as usize] * wave;
                }
            }
        }

        // Key click resonator
        let mut c_band = crate::flush_denormal(clk_b0 * click_exc - clk_a1 * clk_z1 - clk_a2 * clk_z2);
        clk_z2 = clk_z1;
        clk_z1 = c_band;
        clk_lp = crate::flush_denormal(clk_lp + clk_lp_c * (click_exc - clk_lp));
        upper_sum += (c_band * 0.78 + clk_lp * 0.28) * (p.key_click * 0.24);

        // Percussion
        let mut perc_out: f64 = 0.0;
        if p.perc_on && perc_env > 1.0e-5 {
            perc_att += perc_att_c * (1.0 - perc_att);
            perc_env = crate::flush_denormal(perc_env * perc_dec_c);
            perc_out = perc_sum * perc_env * perc_att * perc_lvl;
        }

        let mut organ_dry = (upper_sum * main_atten + perc_out * 1.45) * bus_norm * 3.2;
        let mut vib_out = scanner.tick(organ_dry);
        let mut amp_out = preamp.tick(vib_out);
        let mut stereo = leslie.tick(amp_out);

        let mut g_out = p.output_gain * t.gain;
        let mut left = crate::soft_knee_limit(stereo.0 * g_out, 0.45, 0.62);
        let mut right = crate::soft_knee_limit(stereo.1 * g_out, 0.45, 0.62);
        out.set(i, left, right);

        if n_notes == 1 {
            out.trace("pitch", "Hz", i, pitches[(0) as usize])
        } else {
            for k in 0..n_notes { out.trace_note(k, "pitch", "Hz", i, pitches[(k) as usize]) }
        }
        out.trace("level", "", i, env_peak * t.gain);
        if !p.leslie_bypass {
            out.trace("leslie", "", i, (crate::TAU * leslie.horn_phase).sin())
        }
    }
    out
}

