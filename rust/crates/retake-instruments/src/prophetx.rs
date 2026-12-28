#![allow(unused_mut, unused_variables, unused_assignments, dead_code, non_snake_case, unused_parens, unused_imports)]
use retake_engine::{Rng, Sound, Trigger};
use crate::*;

fn vec_filled<T: Clone>(n: u64, v: T) -> Vec<T> {
    vec![v; n as usize]
}


// Pure Blood port of NodeTool's PROPHET-X 5 (Sequential Circuits Prophet-5 analog polysynth):
// - Dual VCO pair with exact fractional-sample Hard Sync (Osc B -> Osc A) + PolyBLEP/PolyBLAMP
// - Per-voice Poly-Mod matrix (Filter Env & Osc B -> Osc A Freq, Osc A PW, Filter Cutoff)
// - Dual filter revisions: Rev 2 (SSM2040 warm discrete OTA) & Rev 3 (CEM3320 crisp Curtis)
//   4x-oversampled 24 dB/oct ZDF nonlinear 4-pole filter with 4th-order Butterworth decimation
// - CEM3310 exponential RC ADSR envelopes (Filter + Amp)
// - Per-voice Vintage component tolerance & slow thermal drift + subtle stereo spread

/// Patch parameters for PROPHET-X 5 (matching NodeTool ProphetParams).
#[derive(Clone, Copy, Debug)]
pub struct Patch {
    pub filter_rev: i64,
    pub vintage: f64,
    pub glide: f64,
    pub osc_a_freq: f64,
    pub osc_a_saw: bool,
    pub osc_a_pulse: bool,
    pub osc_a_pw: f64,
    pub osc_a_sync: bool,
    pub osc_b_freq: f64,
    pub osc_b_fine: f64,
    pub osc_b_saw: bool,
    pub osc_b_tri: bool,
    pub osc_b_pulse: bool,
    pub osc_b_pw: f64,
    pub osc_b_lo_freq: bool,
    pub osc_b_kbd: bool,
    pub mix_osc_a: f64,
    pub mix_osc_b: f64,
    pub mix_noise: f64,
    pub poly_filt_env: f64,
    pub poly_osc_b: f64,
    pub poly_dest_freq_a: bool,
    pub poly_dest_pw_a: bool,
    pub poly_dest_filter: bool,
    pub lfo_freq: f64,
    pub wheel_amount: f64,
    pub wheel_dest_freq_a: bool,
    pub wheel_dest_freq_b: bool,
    pub wheel_dest_pw_a: bool,
    pub wheel_dest_pw_b: bool,
    pub wheel_dest_filter: bool,
    pub filter_cutoff: f64,
    pub filter_res: f64,
    pub filter_env_amt: f64,
    pub filter_kbd: i64,
    pub filter_attack: f64,
    pub filter_decay: f64,
    pub filter_sustain: f64,
    pub filter_release: f64,
    pub amp_attack: f64,
    pub amp_decay: f64,
    pub amp_sustain: f64,
    pub amp_release: f64,
    pub output_gain: f64,
}
impl Default for Patch {
    fn default() -> Self {
        Self {
            filter_rev: 1,
            vintage: 0.35,
            glide: 0.0,
            osc_a_freq: 0.0,
            osc_a_saw: true,
            osc_a_pulse: false,
            osc_a_pw: 0.50,
            osc_a_sync: false,
            osc_b_freq: 0.0,
            osc_b_fine: 0.08,
            osc_b_saw: true,
            osc_b_tri: false,
            osc_b_pulse: false,
            osc_b_pw: 0.50,
            osc_b_lo_freq: false,
            osc_b_kbd: true,
            mix_osc_a: 0.85,
            mix_osc_b: 0.80,
            mix_noise: 0.0,
            poly_filt_env: 0.0,
            poly_osc_b: 0.0,
            poly_dest_freq_a: false,
            poly_dest_pw_a: false,
            poly_dest_filter: false,
            lfo_freq: 0.35,
            wheel_amount: 0.0,
            wheel_dest_freq_a: false,
            wheel_dest_freq_b: false,
            wheel_dest_pw_a: false,
            wheel_dest_pw_b: false,
            wheel_dest_filter: false,
            filter_cutoff: 0.40,
            filter_res: 0.25,
            filter_env_amt: 0.50,
            filter_kbd: 1,
            filter_attack: 0.05,
            filter_decay: 0.40,
            filter_sustain: 0.35,
            filter_release: 0.30,
            amp_attack: 0.02,
            amp_decay: 0.35,
            amp_sustain: 0.82,
            amp_release: 0.30,
            output_gain: 0.34,
        }
    }
}


// --- Factory Presets (ported from ProphetPresets.h) ---

pub fn prophet_brass_78() -> Patch {
    Patch {
        filter_rev: 1, vintage: 0.42,
        osc_a_saw: true, osc_a_pulse: false, osc_a_freq: 0.0,
        osc_b_saw: true, osc_b_pulse: false, osc_b_freq: 0.0, osc_b_fine: 0.11,
        mix_osc_a: 0.86, mix_osc_b: 0.82, mix_noise: 0.02,
        filter_cutoff: 0.34, filter_res: 0.24, filter_env_amt: 0.56, filter_kbd: 1,
        filter_attack: 0.14, filter_decay: 0.44, filter_sustain: 0.48, filter_release: 0.34,
        amp_attack: 0.09, amp_decay: 0.36, amp_sustain: 0.84, amp_release: 0.32, ..Default::default() }
}


pub fn sync_lead() -> Patch {
    Patch {
        filter_rev: 1, vintage: 0.28, glide: 0.14,
        osc_a_freq: 7.0, osc_a_saw: true, osc_a_pulse: true, osc_a_pw: 0.45, osc_a_sync: true,
        osc_b_freq: 0.0, osc_b_fine: 0.0, osc_b_saw: true, osc_b_kbd: true,
        mix_osc_a: 0.95, mix_osc_b: 0.22,
        poly_filt_env: 0.68, poly_osc_b: 0.0, poly_dest_freq_a: true,
        filter_cutoff: 0.62, filter_res: 0.32, filter_env_amt: 0.38, filter_kbd: 2,
        filter_attack: 0.02, filter_decay: 0.38, filter_sustain: 0.22, filter_release: 0.26,
        amp_attack: 0.01, amp_decay: 0.28, amp_sustain: 0.88, amp_release: 0.22, ..Default::default() }
}


pub fn warm_rev2_strings() -> Patch {
    Patch {
        filter_rev: 0, vintage: 0.58,
        osc_a_saw: true, osc_a_pulse: true, osc_a_pw: 0.42,
        osc_b_saw: true, osc_b_fine: 0.16,
        mix_osc_a: 0.78, mix_osc_b: 0.78,
        lfo_freq: 0.38, wheel_amount: 0.28, wheel_dest_pw_a: true,
        filter_cutoff: 0.48, filter_res: 0.16, filter_env_amt: 0.28, filter_kbd: 1,
        filter_attack: 0.42, filter_decay: 0.55, filter_sustain: 0.78, filter_release: 0.50,
        amp_attack: 0.36, amp_decay: 0.45, amp_sustain: 0.90, amp_release: 0.48, ..Default::default() }
}


pub fn poly_mod_bell() -> Patch {
    Patch {
        filter_rev: 0, vintage: 0.25,
        osc_a_saw: false, osc_a_pulse: true, osc_a_pw: 0.50,
        osc_b_freq: 19.0, osc_b_fine: 0.04, osc_b_tri: true, osc_b_saw: false, osc_b_kbd: true,
        mix_osc_a: 0.55, mix_osc_b: 0.15,
        poly_filt_env: 0.12, poly_osc_b: 0.58, poly_dest_freq_a: true, poly_dest_filter: true,
        filter_cutoff: 0.44, filter_res: 0.58, filter_env_amt: 0.44, filter_kbd: 2,
        filter_attack: 0.005, filter_decay: 0.52, filter_sustain: 0.12, filter_release: 0.46,
        amp_attack: 0.005, amp_decay: 0.58, amp_sustain: 0.14, amp_release: 0.48, ..Default::default() }
}


pub fn cem3320_pluck() -> Patch {
    Patch {
        filter_rev: 1, vintage: 0.34,
        osc_a_saw: true, osc_a_pulse: true, osc_a_pw: 0.38,
        osc_b_freq: 12.0, osc_b_fine: 0.08, osc_b_saw: false, osc_b_pulse: true, osc_b_pw: 0.26,
        mix_osc_a: 0.85, mix_osc_b: 0.52, mix_noise: 0.03,
        filter_cutoff: 0.24, filter_res: 0.36, filter_env_amt: 0.66, filter_kbd: 2,
        filter_attack: 0.004, filter_decay: 0.28, filter_sustain: 0.08, filter_release: 0.26,
        amp_attack: 0.004, amp_decay: 0.34, amp_sustain: 0.10, amp_release: 0.28, ..Default::default() }
}


pub fn blade_swell() -> Patch {
    Patch {
        filter_rev: 0, vintage: 0.52,
        osc_a_saw: true, osc_a_pulse: false,
        osc_b_freq: -12.0, osc_b_fine: 0.12, osc_b_saw: true,
        mix_osc_a: 0.88, mix_osc_b: 0.78, mix_noise: 0.04,
        lfo_freq: 0.28, wheel_amount: 0.06, wheel_dest_freq_a: true, wheel_dest_freq_b: true,
        filter_cutoff: 0.22, filter_res: 0.38, filter_env_amt: 0.62, filter_kbd: 1,
        filter_attack: 0.48, filter_decay: 0.60, filter_sustain: 0.52, filter_release: 0.54,
        amp_attack: 0.30, amp_decay: 0.50, amp_sustain: 0.90, amp_release: 0.54, ..Default::default() }
}


pub fn punchy_synth_bass() -> Patch {
    Patch {
        filter_rev: 1, vintage: 0.22,
        osc_a_freq: -12.0, osc_a_saw: true, osc_a_pulse: false,
        osc_b_freq: -12.0, osc_b_fine: 0.06, osc_b_saw: false, osc_b_pulse: true, osc_b_pw: 0.35,
        mix_osc_a: 0.90, mix_osc_b: 0.85,
        filter_cutoff: 0.20, filter_res: 0.34, filter_env_amt: 0.64, filter_kbd: 1,
        filter_attack: 0.004, filter_decay: 0.26, filter_sustain: 0.16, filter_release: 0.18,
        amp_attack: 0.004, amp_decay: 0.28, amp_sustain: 0.72, amp_release: 0.18, ..Default::default() }
}


// --- Internal DSP Components ---

pub(crate) fn norm_to_time(n: f64, min_s: f64, max_s: f64) -> f64 {
    min_s * (max_s / min_s).powf((n).clamp(0.0f64, 1.0f64))
}


#[derive(Clone, Copy, Debug)]
pub struct ProphetEnv {
    pub stage: i64,
    pub level: f64,
    pub att_coeff: f64,
    pub dec_coeff: f64,
    pub rel_coeff: f64,
    pub sustain: f64,
}
impl Default for ProphetEnv {
    fn default() -> Self {
        Self {
            stage: 0,
            level: 0.0,
            att_coeff: 0.1,
            dec_coeff: 0.01,
            rel_coeff: 0.01,
            sustain: 0.8,
        }
    }
}


impl ProphetEnv {
    pub(crate) fn new(att: f64, dec: f64, sus: f64, rel: f64, scale: f64) -> ProphetEnv {
    let mut sc = (scale).clamp(0.5f64, 1.8f64);
    let mut a_sec = norm_to_time(att, 0.0006, 8.0) * sc;
    let mut d_sec = norm_to_time(dec, 0.0025, 12.0) * sc;
    let mut r_sec = norm_to_time(rel, 0.0025, 14.0) * sc;
    ProphetEnv {
        stage: 0, level: 0.0,
        att_coeff: 1.0 - (-1.713 / (1.0e-5f64).max(a_sec * crate::RATE)).exp(),
        dec_coeff: 1.0 - (-4.6 / (1.0e-5f64).max(d_sec * crate::RATE)).exp(),
        rel_coeff: 1.0 - (-4.6 / (1.0e-5f64).max(r_sec * crate::RATE)).exp(),
        sustain: (sus).clamp(0.0f64, 1.0f64), ..Default::default() }
}
}


impl ProphetEnv {
    #[inline]
    pub(crate) fn tick(&mut self, gate_open: bool) -> f64 {
        let mut e = self;
    if !gate_open && e.stage < 3 { e.stage = 3 };
    if e.stage == 0 {
        e.level += e.att_coeff * (1.22 - e.level);
        if e.level >= 1.0 {
            e.level = 1.0;
            e.stage = 1;
        }
    } else if e.stage == 1 {
        e.level += e.dec_coeff * (e.sustain - e.level);
        if (e.level - e.sustain).abs() < 1.0e-4 {
            e.level = e.sustain;
            e.stage = 2;
        }
    } else if e.stage == 2 {
        e.level = e.sustain;
    } else if e.stage == 3 {
        e.level += e.rel_coeff * (0.0 - e.level);
        if e.level < 1.0e-4 {
            e.level = 0.0;
            e.stage = 4;
        }
    } else {
        e.level = 0.0;
    }
    e.level
}
}


#[derive(Clone, Copy, Debug)]
pub struct ProphetVcoPair {
    pub phase_a: f64,
    pub phase_b: f64,
    pub prev_saw_a: f64,
    pub prev_pulse_a: f64,
    pub blep_saw_a: f64,
    pub blep_pulse_a: f64,
    pub prev_saw_b: f64,
    pub prev_pulse_b: f64,
    pub prev_tri_b: f64,
    pub blep_saw_b: f64,
    pub blep_pulse_b: f64,
    pub blamp_tri_b: f64,
}
impl Default for ProphetVcoPair {
    fn default() -> Self {
        Self {
            phase_a: 0.0,
            phase_b: 0.0,
            prev_saw_a: -1.0,
            prev_pulse_a: 1.0,
            blep_saw_a: 0.0,
            blep_pulse_a: 0.0,
            prev_saw_b: -1.0,
            prev_pulse_b: 1.0,
            prev_tri_b: -1.0,
            blep_saw_b: 0.0,
            blep_pulse_b: 0.0,
            blamp_tri_b: 0.0,
        }
    }
}


#[inline]
pub(crate) fn raw_tri(p: f64) -> f64 {
    if p < 0.5 { 4.0 * p - 1.0 } else { 3.0 - 4.0 * p }
}


impl ProphetVcoPair {
    pub(crate) fn new(pa: f64, pb: f64) -> ProphetVcoPair {
    let mut a = crate::wrap_phase(pa);
    let mut b = crate::wrap_phase(pb);
    ProphetVcoPair {
        phase_a: a, phase_b: b,
        prev_saw_a: 2.0 * a - 1.0,
        prev_pulse_a: if a < 0.5 { 1.0 } else { -1.0 },
        prev_saw_b: 2.0 * b - 1.0,
        prev_pulse_b: if b < 0.5 { 1.0 } else { -1.0 },
        prev_tri_b: raw_tri(b), ..Default::default() }
}
}


/// Returns (oscA, oscB, oscB_for_polymod).
impl ProphetVcoPair {
    #[inline]
    pub(crate) fn tick(&mut self, freq_a: f64, freq_b: f64, a_saw: bool, a_pulse: bool, pw_a_in: f64, sync_a: bool, b_saw: bool, b_tri: bool, b_pulse: bool, pw_b_in: f64) -> (f64, f64, f64) {
        let mut v = self;
    let mut pw_a = (pw_a_in).clamp(0.04f64, 0.96f64);
    let mut pw_b = (pw_b_in).clamp(0.04f64, 0.96f64);
    let mut dt_a = (freq_a * crate::INV_RATE).clamp(0.0f64, 0.48f64);
    let mut dt_b = (freq_b * crate::INV_RATE).clamp(0.0f64, 0.48f64);

    // 1. Advance OSC B (Hard Sync master + Poly-Mod source)
    let mut old_b = v.phase_b;
    let mut new_b = old_b + dt_b;
    let mut b_wrapped = false;
    let mut sync_frac: f64 = 0.0;
    let mut cb_saw: f64 = 0.0;
    let mut cb_pulse: f64 = 0.0;
    let mut cb_tri: f64 = 0.0;

    if old_b < pw_b && new_b >= pw_b && dt_b > 1.0e-12 {
        let mut f = ((pw_b - old_b) / dt_b).clamp(0.0f64, 1.0f64);
        let mut omf = 1.0 - f;
        v.blep_pulse_b += -1.0 * omf * omf;
        cb_pulse += 1.0 * f * f;
    }
    if old_b < 0.5 && new_b >= 0.5 && dt_b > 1.0e-12 {
        let mut f = ((0.5f64 - old_b) / dt_b).clamp(0.0f64, 1.0f64);
        let mut omf = 1.0 - f;
        let mut ds = -8.0 * dt_b;
        v.blamp_tri_b += (1.0 / 6.0) * ds * omf * omf * omf;
        cb_tri += (1.0 / 6.0) * ds * f * f * f;
    }
    if new_b >= 1.0 {
        b_wrapped = true;
        sync_frac = if dt_b > 1.0e-12 { ((1.0f64 - old_b) / dt_b).clamp(0.0f64, 1.0f64) } else { 0.0 };
        v.phase_b = new_b - new_b.floor();
        let mut omf = 1.0 - sync_frac;
        v.blep_saw_b += -1.0 * omf * omf;
        cb_saw += 1.0 * sync_frac * sync_frac;
        v.blep_pulse_b += 1.0 * omf * omf;
        cb_pulse -= 1.0 * sync_frac * sync_frac;
        let mut ds = 8.0 * dt_b;
        v.blamp_tri_b += (1.0 / 6.0) * ds * omf * omf * omf;
        cb_tri += (1.0 / 6.0) * ds * sync_frac * sync_frac * sync_frac;
        if v.phase_b >= pw_b && dt_b > 1.0e-12 {
            let mut f2 = ((1.0f64 + pw_b - old_b) / dt_b).clamp(0.0f64, 1.0f64);
            let mut omf2 = 1.0 - f2;
            v.blep_pulse_b += -1.0 * omf2 * omf2;
            cb_pulse += 1.0 * f2 * f2;
        }
    } else {
        v.phase_b = new_b;
    }

    let mut out_saw_b = v.prev_saw_b + v.blep_saw_b;
    let mut out_pulse_b = v.prev_pulse_b + v.blep_pulse_b;
    let mut out_tri_b = v.prev_tri_b + v.blamp_tri_b;
    v.prev_saw_b = 2.0 * v.phase_b - 1.0;
    v.prev_pulse_b = if v.phase_b < pw_b { 1.0 } else { -1.0 };
    v.prev_tri_b = raw_tri(v.phase_b);
    v.blep_saw_b = cb_saw;
    v.blep_pulse_b = cb_pulse;
    v.blamp_tri_b = cb_tri;

    // 2. Advance OSC A with exact fractional-sample Hard Sync from OSC B
    let mut old_a = v.phase_a;
    let mut ca_saw: f64 = 0.0;
    let mut ca_pulse: f64 = 0.0;

    if sync_a && b_wrapped {
        let mut p_unw = old_a + sync_frac * dt_a;
        if dt_a > 1.0e-12 {
            if old_a < pw_a && p_unw >= pw_a {
                let mut f = ((pw_a - old_a) / dt_a).clamp(0.0f64, sync_frac);
                let mut omf = 1.0 - f;
                v.blep_pulse_a += -1.0 * omf * omf;
                ca_pulse += 1.0 * f * f;
            }
            if p_unw >= 1.0 {
                let mut fw = ((1.0f64 - old_a) / dt_a).clamp(0.0f64, sync_frac);
                let mut omf = 1.0 - fw;
                v.blep_saw_a += -1.0 * omf * omf;
                ca_saw += 1.0 * fw * fw;
                v.blep_pulse_a += 1.0 * omf * omf;
                ca_pulse -= 1.0 * fw * fw;
            }
        }
        let mut p_before = p_unw - p_unw.floor();
        let mut saw_step = -1.0 - (2.0 * p_before - 1.0);
        let mut omf_s = 1.0 - sync_frac;
        v.blep_saw_a += 0.5 * saw_step * omf_s * omf_s;
        ca_saw -= 0.5 * saw_step * sync_frac * sync_frac;

        let mut pulse_before: f64 = if p_before < pw_a { 1.0 } else { -1.0 };
        let mut pulse_step: f64 = 1.0 - pulse_before;
        if pulse_step.abs() > 0.01 {
            v.blep_pulse_a += 0.5 * pulse_step * omf_s * omf_s;
            ca_pulse -= 0.5 * pulse_step * sync_frac * sync_frac;
        }
        let mut p_after = (1.0 - sync_frac) * dt_a;
        if p_after >= pw_a && dt_a > 1.0e-12 {
            let mut f2 = (sync_frac + pw_a / dt_a).clamp(sync_frac, 1.0f64);
            let mut omf2 = 1.0 - f2;
            v.blep_pulse_a += -1.0 * omf2 * omf2;
            ca_pulse += 1.0 * f2 * f2;
        }
        v.phase_a = p_after - p_after.floor();
    } else {
        let mut new_a = old_a + dt_a;
        if old_a < pw_a && new_a >= pw_a && dt_a > 1.0e-12 {
            let mut f = ((pw_a - old_a) / dt_a).clamp(0.0f64, 1.0f64);
            let mut omf = 1.0 - f;
            v.blep_pulse_a += -1.0 * omf * omf;
            ca_pulse += 1.0 * f * f;
        }
        if new_a >= 1.0 {
            let mut fw = if dt_a > 1.0e-12 { ((1.0f64 - old_a) / dt_a).clamp(0.0f64, 1.0f64) } else { 0.0 };
            v.phase_a = new_a - new_a.floor();
            let mut omf = 1.0 - fw;
            v.blep_saw_a += -1.0 * omf * omf;
            ca_saw += 1.0 * fw * fw;
            v.blep_pulse_a += 1.0 * omf * omf;
            ca_pulse -= 1.0 * fw * fw;
            if v.phase_a >= pw_a && dt_a > 1.0e-12 {
                let mut f2 = ((1.0f64 + pw_a - old_a) / dt_a).clamp(0.0f64, 1.0f64);
                let mut omf2 = 1.0 - f2;
                v.blep_pulse_a += -1.0 * omf2 * omf2;
                ca_pulse += 1.0 * f2 * f2;
            }
        } else {
            v.phase_a = new_a;
        }
    }

    let mut out_saw_a = v.prev_saw_a + v.blep_saw_a;
    let mut out_pulse_a = v.prev_pulse_a + v.blep_pulse_a;
    v.prev_saw_a = 2.0 * v.phase_a - 1.0;
    v.prev_pulse_a = if v.phase_a < pw_a { 1.0 } else { -1.0 };
    v.blep_saw_a = ca_saw;
    v.blep_pulse_a = ca_pulse;

    let mut dc_pa = out_pulse_a - (2.0 * pw_a - 1.0) * 0.65;
    let mut dc_pb = out_pulse_b - (2.0 * pw_b - 1.0) * 0.65;

    let mut mix_a: f64 = 0.0;
    let mut cnt_a: i64 = 0;
    if a_saw { mix_a += out_saw_a; cnt_a += 1 };
    if a_pulse { mix_a += dc_pa; cnt_a += 1 };
    if cnt_a == 2 { mix_a *= 0.72 };

    let mut mix_b: f64 = 0.0;
    let mut cnt_b: i64 = 0;
    if b_saw { mix_b += out_saw_b; cnt_b += 1 };
    if b_tri { mix_b += out_tri_b; cnt_b += 1 };
    if b_pulse { mix_b += dc_pb; cnt_b += 1 };
    if cnt_b == 2 { mix_b *= 0.72 } else if cnt_b == 3 { mix_b *= 0.58 };

    let mut mod_b = if cnt_b > 0 { mix_b } else { out_tri_b };
    (mix_a, mix_b, mod_b)
}
}


/// 4x-oversampled Dual-Revision (Rev 2 SSM2040 / Rev 3 CEM3320) 24 dB/oct ZDF Filter.
#[derive(Clone, Copy, Debug)]
pub struct ProphetFilter {
    pub s1: f64,
    pub s2: f64,
    pub s3: f64,
    pub s4: f64,
    pub prev_in: f64,
    pub k: f64,
    pub st_drv: f64,
    pub inv_drv: f64,
    pub in_drv: f64,
    pub bass_c: f64,
    pub asym: f64,
    pub fb_sc: f64,
    pub out_scale: f64,
    pub dec0: crate::Biquad,
    pub dec1: crate::Biquad,
    pub rng: Rng,
}
impl Default for ProphetFilter {
    fn default() -> Self {
        Self {
            s1: 0.0,
            s2: 0.0,
            s3: 0.0,
            s4: 0.0,
            prev_in: 0.0,
            k: 0.0,
            st_drv: 0.42,
            inv_drv: 1.0,
            in_drv: 0.88,
            bass_c: 0.0,
            asym: 0.005,
            fb_sc: 0.82,
            out_scale: 1.06,
            dec0: Default::default(),
            dec1: Default::default(),
            rng: Default::default(),
        }
    }
}


impl ProphetFilter {
    pub(crate) fn new(seed: u64, res01: f64, rev: i64) -> ProphetFilter {
    let mut os_rate = 4.0 * crate::RATE;
    let mut w0 = crate::TAU * (0.43 * crate::RATE) / os_rate;
    let mut cosw = w0.cos();
    let mut sinw = w0.sin();
    let mut alpha0 = sinw / (2.0 * 0.541196100146197);
    let mut a0_0 = 1.0 + alpha0;
    let mut d0 = crate::Biquad {
        b0: ((1.0 - cosw) * 0.5) / a0_0, b1: (1.0 - cosw) / a0_0, b2: ((1.0 - cosw) * 0.5) / a0_0,
        a1: (-2.0 * cosw) / a0_0, a2: (1.0 - alpha0) / a0_0, ..Default::default() };
    let mut alpha1 = sinw / (2.0 * 1.3065629648763766);
    let mut a0_1 = 1.0 + alpha1;
    let mut d1 = crate::Biquad {
        b0: ((1.0 - cosw) * 0.5) / a0_1, b1: (1.0 - cosw) / a0_1, b2: ((1.0 - cosw) * 0.5) / a0_1,
        a1: (-2.0 * cosw) / a0_1, a2: (1.0 - alpha1) / a0_1, ..Default::default() };
    let mut r = (res01).clamp(0.0f64, 1.0f64);
    let mut res_curve = (r).powf(0.88f64);
    let mut is_rev2 = rev == 0;
    let mut k = if is_rev2 { res_curve * 4.24 } else { res_curve * 4.20 };
    let mut st_drv = if is_rev2 { 0.90 } else { 0.42 };
    let mut inv_drv = 1.0 / st_drv;
    let mut in_drv = if is_rev2 { 1.38 } else { 0.88 };
    let mut bass_c = if is_rev2 { 0.34 * res_curve } else { 0.02 * res_curve };
    let mut asym = if is_rev2 { 0.075 } else { 0.005 };
    let mut fb_sc = if is_rev2 { 0.72 } else { 0.82 };
    let mut out_scale = if is_rev2 { 0.96 } else { 1.06 };
    ProphetFilter {
        k, st_drv, inv_drv, in_drv, bass_c, asym, fb_sc, out_scale,
        dec0: d0, dec1: d1, rng: Rng::new(seed), ..Default::default() }
}
}


impl ProphetFilter {
    #[inline]
    pub(crate) fn tick(&mut self, x_in: f64, cutoff_hz: f64) -> f64 {
        let mut f = self;
    let mut os_sr = 4.0 * crate::RATE;
    let mut fc = (cutoff_hz).clamp(16.0f64, (22000.0f64).min(0.42f64 * os_sr));
    let mut g = (crate::PI * fc / os_sr).tan();
    let mut big_g = g / (1.0 + g);
    let mut g2 = big_g * big_g;
    let mut g3 = g2 * big_g;
    let mut g4 = g2 * g2;

    let mut k = f.k;
    let mut st_drv = f.st_drv;
    let mut inv_drv = f.inv_drv;
    let mut bass_c = f.bass_c;
    let mut asym = f.asym;
    let mut fb_sc = f.fb_sc;

    let mut thermal = f.rng.noise() * 1.5e-6;
    let mut in_now = x_in * f.in_drv + thermal;
    let mut dec_out: f64 = 0.0;

    for os in 0..4u64 {
        let mut alpha = (os + 1) as f64 * 0.25;
        let mut x = f.prev_in + alpha * (in_now - f.prev_in);
        let mut cap_s = (1.0 - big_g) * (g3 * f.s1 + g2 * f.s2 + big_g * f.s3 + f.s4);
        let mut u = (x * (1.0 + bass_c) - k * cap_s) / (1.0 + k * g4);
        let mut u_asym = u + asym * (u * u) / (1.0 + u.abs());
        let mut u_sat = crate::fast_tanh(u_asym * fb_sc) / fb_sc;

        let mut v1 = crate::fast_tanh((u_sat - f.s1) * st_drv) * inv_drv * big_g;
        let mut y1 = v1 + f.s1;
        f.s1 = y1 + v1;

        let mut v2 = crate::fast_tanh((y1 - f.s2) * st_drv) * inv_drv * big_g;
        let mut y2 = v2 + f.s2;
        f.s2 = y2 + v2;

        let mut v3 = crate::fast_tanh((y2 - f.s3) * st_drv) * inv_drv * big_g;
        let mut y3 = v3 + f.s3;
        f.s3 = y3 + v3;

        let mut v4 = crate::fast_tanh((y3 - f.s4) * st_drv) * inv_drv * big_g;
        let mut y4 = v4 + f.s4;
        f.s4 = y4 + v4;

        let mut d = f.dec0.process(y4);
        dec_out = f.dec1.process(d);
    }

    f.prev_in = in_now;
    f.s1 = crate::flush_denormal(f.s1);
    f.s2 = crate::flush_denormal(f.s2);
    f.s3 = crate::flush_denormal(f.s3);
    f.s4 = crate::flush_denormal(f.s4);
    dec_out * f.out_scale
}
}


/// Renders one note (or chord) through the PROPHET-X 5 engine.
pub fn play(t: Trigger, p: Patch) -> Sound {
    let mut rel_sec = (norm_to_time(p.amp_release, 0.0025f64, 14.0f64)).min(3.0f64);
    let mut out = Sound::new_capped(t.gate + rel_sec + 0.02, t.max_frames);
    let mut pitches = crate::trigger_pitches(t.clone(), 261.625565);
    let mut n_voices = pitches.len() as u64;
    let mut norm = 1.0 / (n_voices as f64).sqrt();

    let mut vint = (p.vintage).clamp(0.0f64, 1.0f64);
    let mut lfo_hz = 0.10 * (200.0f64).powf((p.lfo_freq).clamp(0.0f64, 1.0f64));
    let mut base_cut_hz = 20.0 * (1000.0f64).powf((p.filter_cutoff).clamp(0.0f64, 1.0f64));
    let mut kbd_fac = if p.filter_kbd == 2 { 1.0 } else if p.filter_kbd == 1 { 0.5 } else { 0.0 };
    let mut glide_sec = if p.glide > 0.001 { 0.004 * (450.0f64).powf(p.glide) } else if t.from_hz > 0.0 { 0.08 } else { 0.0 };
    let mut glide_coeff = if glide_sec > 0.0 { 1.0 - (-1.0 / (glide_sec * crate::RATE)).exp() } else { 1.0 };
    let mut from_midi = if t.from_hz > 0.0 { crate::hz_to_midi(t.from_hz) } else { 0.0 };
    let mut nb_lo = ((p.osc_b_freq + 24.0f64) / 48.0f64 + p.osc_b_fine * 0.04f64).clamp(0.0f64, 1.0f64);
    let mut blo_base = 0.08 * (35.0f64 / 0.08f64).powf(nb_lo);
    let mut n_frames = out.frames();

    for k in 0..n_voices {
        let mut rng = Rng::new(crate::mix_seed(t.seed, k * 3 + 1));
        let mut noise_lp = crate::OnePole::new(10500.0);
        // Deterministic per-voice vintage tolerances
        let mut cal_a = (rng.unit() * 2.0 - 1.0) * 0.12 * vint;
        let mut cal_b = (rng.unit() * 2.0 - 1.0) * 0.14 * vint;
        let mut cal_cut = (rng.unit() * 2.0 - 1.0) * 1.4 * vint;
        let mut cal_res = (rng.unit() * 2.0 - 1.0) * 0.04 * vint;
        let mut cal_fe = 1.0 + (rng.unit() * 2.0 - 1.0) * 0.12 * vint;
        let mut cal_ae = 1.0 + (rng.unit() * 2.0 - 1.0) * 0.10 * vint;
        let mut drift_rate = 0.08 + rng.unit() * 0.14;
        let mut drift_phase = rng.unit();
        let mut pan = ((rng.unit() * 2.0f64 - 1.0f64) * 0.35f64 * vint).clamp(-0.75f64, 0.75f64);
        let mut angle = (pan * 0.5 + 0.5) * (crate::PI * 0.5);
        let mut pan_l = angle.cos() * 1.41421356;
        let mut pan_r = angle.sin() * 1.41421356;

        let mut target_m = crate::hz_to_midi(pitches[(k) as usize]);
        let mut cur_m = if k == 0 && t.from_hz > 0.0 { from_midi } else { target_m };
        let mut p_off = k as f64 * 0.137;
        let mut vco = ProphetVcoPair::new(p_off, p_off * 0.73);
        let mut filt_env = ProphetEnv::new(p.filter_attack, p.filter_decay, p.filter_sustain, p.filter_release, cal_fe);
        let mut amp_env = ProphetEnv::new(p.amp_attack, p.amp_decay, p.amp_sustain, p.amp_release, cal_ae);
        let mut res_eff = (p.filter_res + cal_res).clamp(0.0f64, 1.0f64);
        let mut filter = ProphetFilter::new(crate::mix_seed(t.seed, k * 3 + 2), res_eff, p.filter_rev);
        let mut dc = crate::DcBlocker::new(12.0);
        let mut adaa_mix = crate::AdaaTanh { ..Default::default() };
        let mut prev_b_mod: f64 = 0.0;
        let mut lfo_phase: f64 = 0.0;

        for i in 0..n_frames {
            let mut s = i as f64 * crate::INV_RATE;
            let mut gate_open = s < t.gate;
            cur_m += glide_coeff * (target_m - cur_m);

            drift_phase = crate::wrap_phase(drift_phase + drift_rate * crate::INV_RATE);
            let mut thermal_semi = if vint > 1.0e-4 { (crate::TAU * drift_phase).sin() * 0.035 * vint } else { 0.0 };

            lfo_phase = crate::wrap_phase(lfo_phase + lfo_hz * crate::INV_RATE);
            let mut lfo_tri = if lfo_phase < 0.5 { 4.0 * lfo_phase - 1.0 } else { 3.0 - 4.0 * lfo_phase };
            let mut wheel_sig = lfo_tri * p.wheel_amount;

            let mut fe = filt_env.tick(gate_open);
            let mut ae = amp_env.tick(gate_open);

            let mut poly_sig = p.poly_filt_env * fe + p.poly_osc_b * prev_b_mod;

            let mut wf_b = if p.wheel_dest_freq_b { wheel_sig * 7.0 } else { 0.0 };
            let mut freq_b = if p.osc_b_lo_freq {
                let mut blo_k = if p.osc_b_kbd { blo_base * ((cur_m - 60.0f64) * 0.5f64 / 12.0f64).exp2() } else { blo_base };
                blo_k * (wf_b / 12.0f64).exp2()
            } else {
                let mut base_b = if p.osc_b_kbd { cur_m } else { 60.0 };
                crate::midi_to_hz(base_b + p.osc_b_freq + p.osc_b_fine + cal_b + thermal_semi * 1.15 + wf_b)
            };

            let mut pf_a = if p.poly_dest_freq_a { poly_sig * 36.0 } else { 0.0 };
            let mut wf_a = if p.wheel_dest_freq_a { wheel_sig * 7.0 } else { 0.0 };
            let mut note_a = (cur_m + p.osc_a_freq + cal_a + thermal_semi + wf_a + pf_a).clamp(-24.0f64, 148.0f64);
            let mut freq_a = crate::midi_to_hz(note_a);

            let mut pw_a = (p.osc_a_pw + (if p.poly_dest_pw_a { poly_sig * 0.42f64 } else { 0.0f64 }) + (if p.wheel_dest_pw_a { wheel_sig * 0.38f64 } else { 0.0f64 })).clamp(0.04f64, 0.96f64);
            let mut pw_b = (p.osc_b_pw + (if p.wheel_dest_pw_b { wheel_sig * 0.38f64 } else { 0.0f64 })).clamp(0.04f64, 0.96f64);

            let mut v_out = vco.tick(freq_a, freq_b, p.osc_a_saw, p.osc_a_pulse, pw_a, p.osc_a_sync, p.osc_b_saw, p.osc_b_tri, p.osc_b_pulse, pw_b);
            prev_b_mod = v_out.2;

            let mut n_samp = if p.mix_noise > 1.0e-5 { noise_lp.lp(rng.noise()) } else { 0.0 };
            let mut raw_mix = v_out.0 * p.mix_osc_a + v_out.1 * p.mix_osc_b + n_samp * p.mix_noise * 0.85;
            let mut mix_out = adaa_mix.process(raw_mix * 0.65) * 1.15;

            let mut kbd_semi = (cur_m - 60.0) * kbd_fac;
            let mut env_semi = p.filter_env_amt * fe * 84.0;
            let mut poly_f = if p.poly_dest_filter { poly_sig * 48.0 } else { 0.0 };
            let mut wheel_f = if p.wheel_dest_filter { wheel_sig * 24.0 } else { 0.0 };
            let mut cutoff_hz = (base_cut_hz * ((kbd_semi + env_semi + poly_f + wheel_f + cal_cut) / 12.0f64).exp2()).clamp(18.0f64, 20000.0f64);

            let mut f_out = filter.tick(mix_out, cutoff_hz);
            let mut vca = dc.process(f_out) * ae;
            let mut scale = norm * p.output_gain * t.gain;
            let mut yl = crate::soft_knee_limit(vca * pan_l * scale, 0.45, 0.62);
            let mut yr = crate::soft_knee_limit(vca * pan_r * scale, 0.45, 0.62);
            let mut idx = i * 2;
            out.samples[(idx) as usize] = out.samples[(idx) as usize] + yl as f32;
            out.samples[(idx + 1) as usize] = out.samples[(idx + 1) as usize] + yr as f32;

            if n_voices == 1 {
                out.trace("pitch", "Hz", i, freq_a)
            } else {
                out.trace_note(k, "pitch", "Hz", i, freq_a)
            }
            if k == 0 {
                out.trace("level", "", i, ae * t.gain);
                out.trace("cutoff", "Hz", i, cutoff_hz);
                if p.poly_filt_env != 0.0 || p.poly_osc_b != 0.0 {
                    out.trace("poly_mod", "", i, poly_sig)
                }
            }
        }
    }
    out
}

