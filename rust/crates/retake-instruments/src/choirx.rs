#![allow(unused_mut, unused_variables, unused_assignments, dead_code, non_snake_case, unused_parens, unused_imports)]
use retake_engine::{Rng, Sound, Trigger};
use crate::*;

fn vec_filled<T: Clone>(n: u64, v: T) -> Vec<T> {
    vec![v; n as usize]
}


// Pure Blood port of NodeTool's CHOIRX (Formant & Glottal Choir / Solo Vocal Synth):
// - Rosenberg-C / LF glottal flow derivative with dynamic spectral tilt & pink jitter/shimmer
// - Cycle-modulated breath aspiration, onset "H" puff, and equal-power Whisper crossfade
// - Sundberg 6-vowel 2D formant plane (OO, MM, EE, OH, AH, EH) — also maps Retake `t.vowel`
// - Register-aware Auto-SATB / Soprano / Alto / Tenor / Bass / Boys / Solo vocal tract scaling
// - Authentic Soprano F1 jaw-opening tracking & effort-driven Singer's Formant Cluster
// - 5-formant alternating-polarity parallel TPT SVF resonator bank + MM nasal antiformant
// - Multi-singer ensemble (1, 2, 4, or 8 singers) with golden-ratio stereo spread,
//   micro-detune, tract scatter, and uncorrelated delayed human vibrato

/// Patch parameters for CHOIRX (matching NodeTool SynthParams).
#[derive(Clone, Copy, Debug)]
pub struct Patch {
    pub section: i64,
    pub ensemble_size: i64,
    pub vowel_x: f64,
    pub vowel_y: f64,
    pub vowel_morph: f64,
    pub tract_shift: f64,
    pub softness: f64,
    pub effort: f64,
    pub breath: f64,
    pub whisper: f64,
    pub detune_spread: f64,
    pub stereo_width: f64,
    pub vibrato_depth: f64,
    pub vibrato_rate: f64,
    pub vibrato_delay: f64,
    pub attack: f64,
    pub decay: f64,
    pub sustain: f64,
    pub release: f64,
    pub output_gain: f64,
}
impl Default for Patch {
    fn default() -> Self {
        Self {
            section: 0,
            ensemble_size: 2,
            vowel_x: 0.50,
            vowel_y: 0.95,
            vowel_morph: 0.14,
            tract_shift: 0.0,
            softness: 0.36,
            effort: 0.64,
            breath: 0.24,
            whisper: 0.0,
            detune_spread: 0.56,
            stereo_width: 0.82,
            vibrato_depth: 0.44,
            vibrato_rate: 5.40,
            vibrato_delay: 0.38,
            attack: 0.28,
            decay: 0.60,
            sustain: 0.90,
            release: 0.65,
            output_gain: 0.34,
        }
    }
}


// --- Factory Presets (ported from ChoirPresets.h) ---

pub fn cathedral_satb_aah() -> Patch {
    Patch {
        section: 0, ensemble_size: 2, vowel_x: 0.50, vowel_y: 0.95, vowel_morph: 0.14,
        tract_shift: 0.0, softness: 0.36, effort: 0.64, breath: 0.24, whisper: 0.0,
        detune_spread: 0.56, stereo_width: 0.82, vibrato_depth: 0.44, vibrato_rate: 5.40, vibrato_delay: 0.38,
        attack: 0.28, decay: 0.60, sustain: 0.90, release: 0.70, ..Default::default() }
}


pub fn nordic_ooh() -> Patch {
    Patch {
        section: 0, ensemble_size: 2, vowel_x: 0.04, vowel_y: 0.06, vowel_morph: 0.08,
        tract_shift: 0.05, softness: 0.62, effort: 0.38, breath: 0.38, whisper: 0.04,
        detune_spread: 0.52, stereo_width: 0.86, vibrato_depth: 0.28, vibrato_rate: 5.10, vibrato_delay: 0.50,
        attack: 0.45, decay: 0.75, sustain: 0.92, release: 0.85, ..Default::default() }
}


pub fn epic_fortissimo() -> Patch {
    Patch {
        section: 0, ensemble_size: 3, vowel_x: 0.52, vowel_y: 0.98, vowel_morph: 0.18,
        tract_shift: -0.04, softness: 0.16, effort: 0.94, breath: 0.14, whisper: 0.0,
        detune_spread: 0.68, stereo_width: 0.92, vibrato_depth: 0.52, vibrato_rate: 5.75, vibrato_delay: 0.24,
        attack: 0.14, decay: 0.45, sustain: 0.94, release: 0.65, ..Default::default() }
}


pub fn solo_soprano() -> Patch {
    Patch {
        section: 1, ensemble_size: 0, vowel_x: 0.48, vowel_y: 0.90, vowel_morph: 0.12,
        tract_shift: 0.04, softness: 0.34, effort: 0.72, breath: 0.26, whisper: 0.0,
        detune_spread: 0.18, stereo_width: 0.32, vibrato_depth: 0.60, vibrato_rate: 5.65, vibrato_delay: 0.40,
        attack: 0.16, decay: 0.55, sustain: 0.92, release: 0.55, ..Default::default() }
}


pub fn gregorian_basses() -> Patch {
    Patch {
        section: 4, ensemble_size: 2, vowel_x: 0.10, vowel_y: 0.88, vowel_morph: 0.12,
        tract_shift: -0.14, softness: 0.28, effort: 0.78, breath: 0.18, whisper: 0.0,
        detune_spread: 0.60, stereo_width: 0.76, vibrato_depth: 0.34, vibrato_rate: 4.95, vibrato_delay: 0.44,
        attack: 0.25, decay: 0.60, sustain: 0.92, release: 0.70, ..Default::default() }
}


pub fn sacred_hum() -> Patch {
    Patch {
        section: 0, ensemble_size: 2, vowel_x: 0.50, vowel_y: 0.02, vowel_morph: 0.06,
        tract_shift: -0.03, softness: 0.68, effort: 0.42, breath: 0.22, whisper: 0.0,
        detune_spread: 0.48, stereo_width: 0.70, vibrato_depth: 0.26, vibrato_rate: 5.15, vibrato_delay: 0.48,
        attack: 0.38, decay: 0.70, sustain: 0.92, release: 0.75, ..Default::default() }
}


pub fn gothic_whisper() -> Patch {
    Patch {
        section: 0, ensemble_size: 3, vowel_x: 0.78, vowel_y: 0.34, vowel_morph: 0.38,
        tract_shift: 0.08, softness: 0.75, effort: 0.76, breath: 0.92, whisper: 0.92,
        detune_spread: 0.86, stereo_width: 0.96, vibrato_depth: 0.35, vibrato_rate: 5.90, vibrato_delay: 0.15,
        attack: 0.42, decay: 0.80, sustain: 0.90, release: 0.90, ..Default::default() }
}


// --- Sundberg Formant Database ---

#[derive(Clone, Copy, Debug)]
pub struct FormantSpec {
    pub freq: [f64; 5],
    pub bw: [f64; 5],
    pub gain_db: [f64; 5],
    pub nasal: f64,
}
impl Default for FormantSpec {
    fn default() -> Self {
        Self {
            freq: Default::default(),
            bw: Default::default(),
            gain_db: Default::default(),
            nasal: 0.0,
        }
    }
}


pub(crate) fn lerp_formants(a: FormantSpec, b: FormantSpec, u_in: f64) -> FormantSpec {
    let mut u = (u_in).clamp(0.0f64, 1.0f64);
    let mut f: [f64; 5] = [0.0; 5];
    let mut bw: [f64; 5] = [0.0; 5];
    let mut g: [f64; 5] = [0.0; 5];
    for i in 0..5u64 {
        f[(i) as usize] = a.freq[(i) as usize] * (b.freq[(i) as usize] / a.freq[(i) as usize]).powf(u);
        bw[(i) as usize] = a.bw[(i) as usize] * (b.bw[(i) as usize] / a.bw[(i) as usize]).powf(u);
        g[(i) as usize] = a.gain_db[(i) as usize] + u * (b.gain_db[(i) as usize] - a.gain_db[(i) as usize]);
    }
    FormantSpec { freq: f, bw, gain_db: g, nasal: a.nasal + u * (b.nasal - a.nasal), ..Default::default() }
}


pub(crate) fn sample_vowel_plane(x: f64, y: f64) -> FormantSpec {
    let mut oo = FormantSpec { freq: [310.0, 690.0, 2420.0, 2900.0, 3350.0], bw: [60.0, 75.0, 125.0, 145.0, 180.0], gain_db: [0.0, -8.5, -17.0, -19.5, -25.0], nasal: 0.0, ..Default::default() };
    let mut mm = FormantSpec { freq: [265.0, 1050.0, 2250.0, 2850.0, 3300.0], bw: [68.0, 145.0, 180.0, 200.0, 220.0], gain_db: [0.0, -17.0, -24.0, -28.0, -33.0], nasal: 1.0, ..Default::default() };
    let mut ee = FormantSpec { freq: [290.0, 2250.0, 2950.0, 3450.0, 4050.0], bw: [60.0, 115.0, 145.0, 165.0, 200.0], gain_db: [0.0, -4.5, -7.5, -11.0, -17.0], nasal: 0.0, ..Default::default() };
    let mut oh = FormantSpec { freq: [440.0, 820.0, 2520.0, 2950.0, 3450.0], bw: [68.0, 82.0, 130.0, 145.0, 180.0], gain_db: [0.0, -5.0, -12.0, -14.5, -21.0], nasal: 0.0, ..Default::default() };
    let mut ah = FormantSpec { freq: [680.0, 1120.0, 2580.0, 3050.0, 3550.0], bw: [82.0, 96.0, 130.0, 145.0, 180.0], gain_db: [0.0, -3.0, -7.5, -9.5, -16.0], nasal: 0.0, ..Default::default() };
    let mut eh = FormantSpec { freq: [550.0, 1820.0, 2560.0, 3150.0, 3700.0], bw: [76.0, 108.0, 135.0, 150.0, 190.0], gain_db: [0.0, -3.5, -8.0, -11.0, -17.5], nasal: 0.0, ..Default::default() };

    let mut xc = (x).clamp(0.0f64, 1.0f64);
    let mut yc = (y).clamp(0.0f64, 1.0f64);
    let mut top = if xc <= 0.5 { lerp_formants(oo, mm, xc * 2.0) } else { lerp_formants(mm, ee, (xc - 0.5) * 2.0) };
    let mut bot = if xc <= 0.5 { lerp_formants(oh, ah, xc * 2.0) } else { lerp_formants(ah, eh, (xc - 0.5) * 2.0) };
    lerp_formants(top, bot, yc)
}


pub(crate) fn section_tract_scale(section: i64, midi: f64) -> f64 {
    if section == 4 { 0.83 }
    else if section == 3 { 0.94 }
    else if section == 2 { 1.07 }
    else if section == 1 { 1.22 }
    else if section == 5 { 1.32 }
    else if section == 6 {
        0.96 + ((midi - 55.0f64) / 24.0f64).clamp(0.0f64, 1.0f64) * 0.25
    } else {
        // Auto-SATB register crossfade
        if midi <= 48.0 { 0.83 }
        else if midi <= 56.0 { 0.83 + (midi - 48.0) / 8.0 * (0.94 - 0.83) }
        else if midi <= 65.0 { 0.94 + (midi - 56.0) / 9.0 * (1.07 - 0.94) }
        else if midi <= 74.0 { 1.07 + (midi - 65.0) / 9.0 * (1.22 - 1.07) }
        else { 1.22 }
    }
}


pub(crate) fn compute_formants(vx: f64, vy: f64, section: i64, midi: f64, tract_shift: f64, effort: f64, scatter: f64) -> FormantSpec {
    let mut fp = sample_vowel_plane(vx, vy);
    let mut sec_sc = section_tract_scale(section, midi);
    let mut gen_sc = ((tract_shift).clamp(-0.45f64, 0.45f64) * 0.72).exp2();
    let mut tot_sc = (sec_sc * gen_sc * scatter).clamp(0.52f64, 1.85f64);
    let mut f0 = crate::midi_to_hz(midi);
    let mut bw_m = if section == 6 { 0.88 } else if section == 5 { 1.08 } else { 1.0 };

    for i in 0..5u64 {
        let mut fsc = if i < 2 { tot_sc } else { 1.0 + (tot_sc - 1.0) * 0.72 };
        fp.freq[(i) as usize] = (fp.freq[(i) as usize] * fsc).clamp(160.0f64, 6800.0f64);
        fp.bw[(i) as usize] = (fp.bw[(i) as usize] * fsc.sqrt() * bw_m).clamp(42.0f64, 520.0f64);
    }
    // Authentic Soprano F1 jaw-opening tracking
    if f0 * 1.06 > fp.freq[(0) as usize] && fp.nasal < 0.6 {
        let mut tf1 = (1150.0f64).min(f0 * 1.06f64);
        fp.freq[(0) as usize] = fp.freq[(0) as usize] + 0.72 * (tf1 - fp.freq[(0) as usize]);
        if fp.freq[(1) as usize] < fp.freq[(0) as usize] * 1.25 { fp.freq[(1) as usize] = fp.freq[(0) as usize] * 1.25 };
    }
    // Effort-driven Singer's Formant Cluster (F3/F4)
    let mut eff = (effort).clamp(0.0f64, 1.0f64);
    let mut boys_s = if section == 5 { -3.5 } else { 0.0 };
    let mut solo_b = if section == 6 { 1.8 } else { 0.0 };
    let mut nasal_a = 1.0 - 0.75 * fp.nasal;
    fp.gain_db[(1) as usize] += (eff - 0.5) * 3.0;
    fp.gain_db[(2) as usize] += ((eff - 0.45) * 7.5 + boys_s + solo_b) * nasal_a;
    fp.gain_db[(3) as usize] += ((eff - 0.45) * 9.0 + boys_s + solo_b) * nasal_a;
    fp.gain_db[(4) as usize] += ((eff - 0.50) * 8.0 + boys_s) * nasal_a;
    fp
}


// --- Rosenberg-C Glottal Source & 5-Formant TPT SVF Bank ---

#[derive(Clone, Copy, Debug)]
pub struct Glottal {
    pub phase: f64,
    pub prev_flow: f64,
    pub pink: crate::PinkNoise,
    pub dc_pole: f64,
    pub jitter_alpha: f64,
    pub shimmer_alpha: f64,
    pub asp_lp_alpha: f64,
    pub asp_hp_alpha: f64,
    pub onset_decay: f64,
    pub whisper_vg: f64,
    pub whisper_wg: f64,
    pub cached_tilt_hz: f64,
    pub cached_tilt_g: f64,
    pub cached_silk_hz: f64,
    pub cached_silk_g: f64,
    pub jitter_lp: f64,
    pub shimmer_lp: f64,
    pub tilt1: f64,
    pub tilt2: f64,
    pub dc_x: f64,
    pub dc_y: f64,
    pub asp_lp: f64,
    pub asp_hp: f64,
    pub onset_env: f64,
    pub adaa_deriv: crate::AdaaTanh,
}
impl Default for Glottal {
    fn default() -> Self {
        Self {
            phase: 0.0,
            prev_flow: 0.0,
            pink: Default::default(),
            dc_pole: 0.0,
            jitter_alpha: 0.0,
            shimmer_alpha: 0.0,
            asp_lp_alpha: 0.0,
            asp_hp_alpha: 0.0,
            onset_decay: 0.0,
            whisper_vg: 0.0,
            whisper_wg: 0.0,
            cached_tilt_hz: -1.0,
            cached_tilt_g: 0.1,
            cached_silk_hz: -1.0,
            cached_silk_g: 0.5,
            jitter_lp: 0.0,
            shimmer_lp: 0.0,
            tilt1: 0.0,
            tilt2: 0.0,
            dc_x: 0.0,
            dc_y: 0.0,
            asp_lp: 0.0,
            asp_hp: 0.0,
            onset_env: 1.0,
            adaa_deriv: Default::default(),
        }
    }
}


impl Glottal {
    pub(crate) fn new(seed: u64, init_phase: f64, whisper_in: f64) -> Glottal {
    let mut wc = (whisper_in).clamp(0.0f64, 1.0f64);
    Glottal {
        phase: crate::wrap_phase(init_phase),
        pink: crate::PinkNoise::new(seed),
        dc_pole: (-crate::TAU * 26.0 * crate::INV_RATE).exp(),
        jitter_alpha: 1.0 - (-134.4 * crate::INV_RATE).exp(),
        shimmer_alpha: 1.0 - (-86.4 * crate::INV_RATE).exp(),
        asp_lp_alpha: 1.0 - (-crate::TAU * 5700.0 * crate::INV_RATE).exp(),
        asp_hp_alpha: 1.0 - (-crate::TAU * 450.0 * crate::INV_RATE).exp(),
        onset_decay: (-12.0 * crate::INV_RATE).exp(),
        whisper_vg: (wc * crate::PI * 0.5).cos(),
        whisper_wg: (wc * crate::PI * 0.5).sin(),
        onset_env: 1.0,
        adaa_deriv: crate::AdaaTanh { ..Default::default() }, ..Default::default() }
}
}


impl Glottal {
    #[inline]
    pub(crate) fn tick(&mut self, freq_hz: f64, softness: f64, effort: f64, breath: f64) -> f64 {
        let mut g = self;
    let mut cf = (freq_hz).clamp(28.0f64, 0.35f64 * crate::RATE);
    let mut j_raw = g.pink.next_pink();
    let mut s_raw = g.pink.next_pink();
    g.jitter_lp = crate::flush_denormal(g.jitter_lp + g.jitter_alpha * (j_raw - g.jitter_lp));
    g.shimmer_lp = crate::flush_denormal(g.shimmer_lp + g.shimmer_alpha * (s_raw - g.shimmer_lp));

    let mut inst_f = cf * (1.0 + g.jitter_lp * (0.0014 + 0.0012 * softness));
    let mut inc = inst_f * crate::INV_RATE;
    g.phase = crate::wrap_phase(g.phase + inc);

    let mut oq = (0.48f64 + 0.28f64 * softness - 0.10f64 * effort).clamp(0.38f64, 0.82f64);
    let mut tp = oq * (0.68f64 + 0.12f64 * effort - 0.08f64 * softness).clamp(0.56f64, 0.84f64);
    let mut ret_w = (1.0f64 - oq).min((inc * 2.2f64).max(0.035f64 + 0.09f64 * softness - 0.025f64 * effort));

    let mut flow: f64 = 0.0;
    let mut gate: f64 = 0.0;
    if g.phase < tp {
        let mut x = g.phase / (1.0e-4f64).max(tp);
        flow = 0.5 * (1.0 - (crate::PI * x).cos());
        gate = flow;
    } else if g.phase < oq {
        let mut x = (g.phase - tp) / (1.0e-4f64).max(oq - tp);
        flow = (crate::PI * 0.5 * x).cos();
        gate = flow;
    } else if g.phase < oq + ret_w && ret_w > 1.0e-4 {
        let mut x = (g.phase - oq) / ret_w;
        let mut omx = 1.0 - x;
        let mut sm = 6.75 * x * omx * omx;
        flow = -0.06 * sm * (1.0 - softness * 0.5);
        gate = 0.12 * sm;
    }

    let mut raw_deriv = (flow - g.prev_flow) * (0.34 / (1.0e-5f64).max(inc)) * (0.75 + 0.55 * effort);
    let mut deriv = g.adaa_deriv.process(raw_deriv);
    g.prev_flow = flow;

    let mut tilt_hz = (cf * (2.5f64 + 7.5f64 * effort * (1.0f64 - 0.45f64 * softness)) + 550.0f64 + 3400.0f64 * effort * (1.0f64 - 0.55f64 * softness)).clamp(380.0f64, 0.42f64 * crate::RATE);
    if (tilt_hz - g.cached_tilt_hz).abs() > 0.5 {
        g.cached_tilt_hz = tilt_hz;
        g.cached_tilt_g = 1.0 - (-crate::TAU * tilt_hz * crate::INV_RATE).exp();
    }
    g.tilt1 = crate::flush_denormal(g.tilt1 + g.cached_tilt_g * (deriv - g.tilt1));

    let mut silk_hz = (5200.0f64 + 4200.0f64 * effort * (1.0f64 - 0.35f64 * softness)).clamp(3200.0f64, (9800.0f64).min(0.44f64 * crate::RATE));
    if (silk_hz - g.cached_silk_hz).abs() > 0.5 {
        g.cached_silk_hz = silk_hz;
        g.cached_silk_g = 1.0 - (-crate::TAU * silk_hz * crate::INV_RATE).exp();
    }
    g.tilt2 = crate::flush_denormal(g.tilt2 + g.cached_silk_g * (g.tilt1 - g.tilt2));

    let mut voiced_raw = g.tilt2 * 1.65 + (flow - 0.35) * (0.08 + 0.14 * softness);
    let mut dc_out = crate::flush_denormal(voiced_raw - g.dc_x + g.dc_pole * g.dc_y);
    g.dc_x = voiced_raw;
    g.dc_y = dc_out;
    let mut voiced = dc_out * (1.0 + g.shimmer_lp * 0.06);

    let mut wn = g.pink.next_white();
    g.asp_lp = crate::flush_denormal(g.asp_lp + g.asp_lp_alpha * (wn - g.asp_lp));
    g.asp_hp = crate::flush_denormal(g.asp_hp + g.asp_hp_alpha * (g.asp_lp - g.asp_hp));
    let mut asp = (g.asp_lp - g.asp_hp) * 2.45;
    g.onset_env = crate::flush_denormal(g.onset_env * g.onset_decay);

    let mut v_breath = asp * (0.38 + 0.62 * gate) * (0.05 + 0.36 * breath + 0.16 * softness);
    let mut onset_puff = asp * g.onset_env * (0.30 + 0.58 * breath);
    let mut w_sig = asp * (1.15 + 0.45 * effort);

    (voiced + v_breath + onset_puff) * g.whisper_vg + (w_sig + onset_puff * 0.4) * g.whisper_wg
}
}


#[derive(Clone, Copy, Debug)]
pub struct SvfBp {
    pub a1: f64,
    pub a2: f64,
    pub a3: f64,
    pub gain: f64,
    pub ic1: f64,
    pub ic2: f64,
}
impl Default for SvfBp {
    fn default() -> Self {
        Self {
            a1: 0.0,
            a2: 0.0,
            a3: 0.0,
            gain: 1.0,
            ic1: 0.0,
            ic2: 0.0,
        }
    }
}


impl SvfBp {
    pub(crate) fn set(&mut self, freq_hz: f64, bw_hz: f64, gain_lin: f64) {
        let mut f = self;
    let mut fc = (freq_hz).clamp(60.0f64, 18000.0f64);
    let mut q = (fc / (28.0f64).max(bw_hz)).clamp(1.2f64, 24.0f64);
    let mut g = (crate::PI * fc * crate::INV_RATE).tan();
    let mut k = 1.0 / q;
    f.a1 = 1.0 / (1.0 + g * (g + k));
    f.a2 = g * f.a1;
    f.a3 = g * f.a2;
    f.gain = gain_lin * k;
}
}


impl SvfBp {
    #[inline]
    pub(crate) fn tick(&mut self, v0: f64) -> f64 {
        let mut f = self;
    let mut v3 = v0 - f.ic2;
    let mut v1 = f.a1 * f.ic1 + f.a2 * v3;
    let mut v2 = f.ic2 + f.a2 * f.ic1 + f.a3 * v3;
    f.ic1 = crate::flush_denormal(2.0 * v1 - f.ic1);
    f.ic2 = crate::flush_denormal(2.0 * v2 - f.ic2);
    v1 * f.gain
}
}


#[derive(Clone, Copy, Debug)]
pub struct FormantBank {
    pub f0: SvfBp,
    pub f1: SvfBp,
    pub f2: SvfBp,
    pub f3: SvfBp,
    pub f4: SvfBp,
    pub nasal: SvfBp,
    pub nasal_amt: f64,
    pub chest_lp: f64,
    pub chest_alpha: f64,
}
impl Default for FormantBank {
    fn default() -> Self {
        Self {
            f0: Default::default(),
            f1: Default::default(),
            f2: Default::default(),
            f3: Default::default(),
            f4: Default::default(),
            nasal: Default::default(),
            nasal_amt: 0.0,
            chest_lp: 0.0,
            chest_alpha: 0.0,
        }
    }
}


impl FormantBank {
    pub(crate) fn new() -> FormantBank {
    FormantBank {
        f0: SvfBp { ..Default::default() }, f1: SvfBp { ..Default::default() }, f2: SvfBp { ..Default::default() }, f3: SvfBp { ..Default::default() }, f4: SvfBp { ..Default::default() }, nasal: SvfBp { ..Default::default() },
        chest_alpha: 1.0 - (-crate::TAU * 260.0 * crate::INV_RATE).exp(), ..Default::default() }
}
}


impl FormantBank {
    pub(crate) fn update(&mut self, fp: FormantSpec) {
        let mut b = self;
    b.f0.set(fp.freq[(0) as usize], fp.bw[(0) as usize], crate::db_to_gain(fp.gain_db[(0) as usize]));
    b.f1.set(fp.freq[(1) as usize], fp.bw[(1) as usize], -crate::db_to_gain(fp.gain_db[(1) as usize]));
    b.f2.set(fp.freq[(2) as usize], fp.bw[(2) as usize], crate::db_to_gain(fp.gain_db[(2) as usize]));
    b.f3.set(fp.freq[(3) as usize], fp.bw[(3) as usize], -crate::db_to_gain(fp.gain_db[(3) as usize]));
    b.f4.set(fp.freq[(4) as usize], fp.bw[(4) as usize], crate::db_to_gain(fp.gain_db[(4) as usize]));
    b.nasal_amt = fp.nasal;
    if b.nasal_amt > 0.01 { b.nasal.set(1120.0, 340.0, 1.0) }
}
}


impl FormantBank {
    #[inline]
    pub(crate) fn tick(&mut self, x: f64) -> f64 {
        let mut b = self;
    let mut y = b.f0.tick(x) + b.f1.tick(x) + b.f2.tick(x) + b.f3.tick(x) + b.f4.tick(x);
    let mut yn = if b.nasal_amt > 0.01 { y - b.nasal.tick(y) * (0.70 * b.nasal_amt) } else { y };
    b.chest_lp = crate::flush_denormal(b.chest_lp + b.chest_alpha * (yn - b.chest_lp));
    (yn + b.chest_lp * 0.12) * 1.45
}
}


/// Maps Retake's `t.vowel` ("a", "e", "i", "o", "u", "m") onto the Sundberg 2D vowel plane,
/// leaving empty/unknown vowels at the patch default `(default_x, default_y)`.
pub(crate) fn vowel_coords(vowel: &str, default_x: f64, default_y: f64) -> (f64, f64) {
    if vowel == "a" { (0.50, 1.0) }
    else if vowel == "e" { (1.0, 1.0) }
    else if vowel == "i" { (1.0, 0.0) }
    else if vowel == "o" { (0.0, 1.0) }
    else if vowel == "u" { (0.0, 0.0) }
    else if vowel == "m" { (0.50, 0.0) }
    else { (default_x, default_y) }
}


/// Renders one note (or chord) through the CHOIRX vocal & choir engine.
pub fn play(t: Trigger, p: Patch) -> Sound {
    let mut rel_sec = (p.release).clamp(0.05f64, 2.5f64);
    let mut out = Sound::new_capped(t.gate + rel_sec + 0.02, t.max_frames);
    let mut pitches = crate::trigger_pitches(t.clone(), 261.625565);
    let mut n_voices = pitches.len() as u64;
    let mut n_singers: u64 = if p.ensemble_size <= 0 { 1 } else if p.ensemble_size == 1 { 2 } else if p.ensemble_size == 2 { 4 } else { 6 };
    let mut norm = 1.0 / ((n_voices * n_singers) as f64).sqrt();

    let mut vc = vowel_coords(&t.vowel, p.vowel_x, p.vowel_y);
    let mut base_vx = vc.0;
    let mut base_vy = vc.1;

    let mut pan_tbl: [f64; 6] = [0.00, -0.58, 0.58, -0.92, 0.92, -0.32];
    let mut det_tbl: [f64; 6] = [0.00, -0.45, 0.48, -0.88, 0.91, -0.24];
    let mut sct_tbl: [f64; 6] = [0.00, 0.52, -0.48, 0.92, -0.90, -0.26];
    let mut vr_tbl: [f64; 6] = [1.00, 0.91, 1.09, 0.86, 1.14, 0.96];
    let mut vd_tbl: [f64; 6] = [0.95, 1.12, 0.82, 1.26, 0.76, 1.04];
    let mut dr_tbl: [f64; 6] = [0.16, 0.23, 0.13, 0.29, 0.19, 0.31];

    let mut from_midi = if t.from_hz > 0.0 { crate::hz_to_midi(t.from_hz) } else { 0.0 };
    let mut glide_coeff = if t.from_hz > 0.0 { 1.0 - (-1.0 / (0.09 * crate::RATE)).exp() } else { 1.0 };
    let mut n_frames = out.frames();
    let mut att_sec = (0.008f64).max(p.attack);
    let mut dec_sec = (0.02f64).max(p.decay);
    let mut dec_coeff = (-2.8 * crate::INV_RATE / dec_sec).exp();
    let mut rel_coeff = (-5.2 * crate::INV_RATE / rel_sec).exp();

    for k in 0..n_voices {
        let mut target_m = crate::hz_to_midi(pitches[(k) as usize]);
        let mut cur_m = if k == 0 && t.from_hz > 0.0 { from_midi } else { target_m };
        let mut v_sign = if k % 2 == 0 { 1.0 } else { -1.0 };

        for s_idx in 0..n_singers {
            let mut init_p = crate::wrap_phase(k as f64 * 0.6180339 + s_idx as f64 * 0.3819660);
            let mut glottal = Glottal::new(crate::mix_seed(t.seed, k * 13 + s_idx + 1), init_p, p.whisper);
            let mut fbank = FormantBank::new();
            let mut vib_phase = crate::wrap_phase(k as f64 * 0.7548 + s_idx as f64 * 0.5698);
            let mut drift_phase = init_p;
            let mut detune_semi = det_tbl[(s_idx) as usize] * v_sign * p.detune_spread * 0.22;
            let mut scatter = 1.0 + sct_tbl[(s_idx) as usize] * v_sign * p.detune_spread * 0.08;
            let mut pan = (pan_tbl[(s_idx) as usize] * v_sign * p.stereo_width).clamp(-0.92f64, 0.92f64);
            let mut ang = (pan * 0.5 + 0.5) * (crate::PI * 0.5);
            let mut pan_l = ang.cos() * 1.41421356;
            let mut pan_r = ang.sin() * 1.41421356;
            let mut vib_rate = p.vibrato_rate * vr_tbl[(s_idx) as usize];
            let mut vib_del = (0.05f64).max(p.vibrato_delay * vd_tbl[(s_idx) as usize]);
            let mut drift_rate = dr_tbl[(s_idx) as usize];

            let mut env_val: f64 = 0.0;
            let mut env_stage: i64 = 0;
            let mut local_m = cur_m;
            let mut trace_f1: f64 = 680.0;

            for i in 0..n_frames {
                let mut sec = i as f64 * crate::INV_RATE;
                let mut gate_open = sec < t.gate;
                local_m += glide_coeff * (target_m - local_m);

                if !gate_open && env_stage < 3 { env_stage = 3 };
                if env_stage == 0 {
                    env_val += crate::INV_RATE / att_sec;
                    if env_val >= 1.0 { env_val = 1.0; env_stage = 1 };
                } else if env_stage == 1 {
                    env_val = p.sustain + (env_val - p.sustain) * dec_coeff;
                } else {
                    env_val *= rel_coeff;
                }

                // Update formant bank at ~750 Hz control rate (every 64 samples)
                if i % 64 == 0 {
                    let mut morph_u = p.vowel_morph * (0.5 + 0.5 * (crate::TAU * 0.22 * sec).sin());
                    let mut eff_vx = (base_vx + (0.5f64 - base_vx) * morph_u * 0.35f64).clamp(0.0f64, 1.0f64);
                    let mut eff_vy = (base_vy + (0.95f64 - base_vy) * morph_u * 0.35f64).clamp(0.0f64, 1.0f64);
                    let mut fp = compute_formants(eff_vx, eff_vy, p.section, local_m, p.tract_shift, p.effort, scatter);
                    fbank.update(fp);
                    trace_f1 = fp.freq[(0) as usize];
                }

                vib_phase = crate::wrap_phase(vib_phase + vib_rate * crate::INV_RATE);
                drift_phase = crate::wrap_phase(drift_phase + drift_rate * crate::INV_RATE);
                let mut vib_ramp = ((sec - vib_del * 0.4f64) / vib_del).clamp(0.0f64, 1.0f64);
                let mut vib_semi = (crate::TAU * vib_phase).sin() * p.vibrato_depth * 0.42 * vib_ramp;
                let mut drift_semi = (crate::TAU * drift_phase).sin() * 0.05 * p.detune_spread;

                let mut inst_hz = crate::midi_to_hz(local_m + detune_semi + vib_semi + drift_semi);
                let mut exc = glottal.tick(inst_hz, p.softness, p.effort, p.breath);
                let mut vocal = fbank.tick(exc) * env_val;

                let mut g_out = norm * p.output_gain * t.gain;
                let mut yl = crate::soft_knee_limit(vocal * pan_l * g_out, 0.44, 0.60);
                let mut yr = crate::soft_knee_limit(vocal * pan_r * g_out, 0.44, 0.60);
                let mut idx = i * 2;
                out.samples[(idx) as usize] = out.samples[(idx) as usize] + yl as f32;
                out.samples[(idx + 1) as usize] = out.samples[(idx + 1) as usize] + yr as f32;

                if s_idx == 0 {
                    if n_voices == 1 {
                        out.trace("pitch", "Hz", i, inst_hz)
                    } else {
                        out.trace_note(k, "pitch", "Hz", i, inst_hz)
                    }
                    if k == 0 {
                        out.trace("level", "", i, env_val * t.gain);
                        out.trace("formant 1", "Hz", i, trace_f1)
                    }
                }
            }
        }
    }
    out
}

