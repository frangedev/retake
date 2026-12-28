#![allow(unused_mut, unused_variables, unused_assignments, dead_code, non_snake_case, unused_parens, unused_imports)]
use retake_engine::{Rng, Sound, Trigger};
use crate::*;

fn vec_filled<T: Clone>(n: u64, v: T) -> Vec<T> {
    vec![v; n as usize]
}


// Pure Blood port of NodeTool's STRATA (Granular Texture & Cinematic Synthesizer):
// - Procedural deterministic factory source bank (0=Bowed Glass, 1=Nordic Strings,
//   2=Cathedral Choir, 3=Felt Piano, 4=Submerged Brass, 5=Metallophone, 6=Tape Drift, 7=Eolian Harp)
// - Windowed grain cloud scheduler (0=Hann, 1=Gaussian, 2=Tukey, 3=Triangle, 4=Percussive)
// - Position, position spray, scan speed, grain size (ms), density (grains/sec),
//   reverse probability, stereo spread, pitch spray, harmonic halo (+12 st / +7 st grains)
// - Sub-oscillator (-1 or -2 octaves) + multimode ZDF filter + ADSR envelope

/// Patch parameters for STRATA (matching NodeTool FactoryPresets).
#[derive(Clone, Copy, Debug)]
pub struct Patch {
    pub source_index: i64,
    pub position: f64,
    pub pos_spray: f64,
    pub scan_speed: f64,
    pub grain_size_ms: f64,
    pub density: f64,
    pub window_type: i64,
    pub reverse_prob: f64,
    pub stereo_spread: f64,
    pub pitch_semi: f64,
    pub pitch_spray: f64,
    pub harmonic_halo: f64,
    pub sub_level: f64,
    pub sub_octave: i64,
    pub filter_cutoff: f64,
    pub filter_res: f64,
    pub filter_mode: i64,
    pub filter_drive: f64,
    pub filter_env_amt: f64,
    pub env_attack: f64,
    pub env_decay: f64,
    pub env_sustain: f64,
    pub env_release: f64,
    pub output_gain: f64,
}
impl Default for Patch {
    fn default() -> Self {
        Self {
            source_index: 1,
            position: 0.26,
            pos_spray: 0.16,
            scan_speed: 0.10,
            grain_size_ms: 240.0,
            density: 18.0,
            window_type: 1,
            reverse_prob: 0.20,
            stereo_spread: 0.78,
            pitch_semi: 0.0,
            pitch_spray: 0.0,
            harmonic_halo: 0.24,
            sub_level: 0.25,
            sub_octave: 1,
            filter_cutoff: 5200.0,
            filter_res: 0.16,
            filter_mode: 0,
            filter_drive: 0.18,
            filter_env_amt: 0.25,
            env_attack: 0.35,
            env_decay: 1.20,
            env_sustain: 0.85,
            env_release: 0.90,
            output_gain: 0.34,
        }
    }
}


// --- Factory Presets (ported from FactoryPresets.cpp) ---

pub fn nordic_horizon() -> Patch {
    Patch {
        source_index: 1, position: 0.26, pos_spray: 0.16, scan_speed: 0.10,
        grain_size_ms: 260.0, density: 18.0, window_type: 1, reverse_prob: 0.20,
        stereo_spread: 0.78, harmonic_halo: 0.24, sub_level: 0.28, sub_octave: 1,
        filter_cutoff: 5200.0, filter_res: 0.16, filter_drive: 0.18, filter_env_amt: 0.25,
        env_attack: 0.38, env_decay: 1.20, env_sustain: 0.85, env_release: 0.85, ..Default::default() }
}


pub fn glass_cathedral() -> Patch {
    Patch {
        source_index: 0, position: 0.42, pos_spray: 0.24, scan_speed: 0.06,
        grain_size_ms: 300.0, density: 20.0, window_type: 3, reverse_prob: 0.38,
        stereo_spread: 0.92, pitch_spray: 0.5, harmonic_halo: 0.52, sub_level: 0.18, sub_octave: 1,
        filter_cutoff: 8800.0, filter_res: 0.14, filter_drive: 0.08, filter_env_amt: 0.18,
        env_attack: 0.45, env_decay: 1.40, env_sustain: 0.88, env_release: 1.00, ..Default::default() }
}


pub fn submerged_monolith() -> Patch {
    Patch {
        source_index: 4, position: 0.46, pos_spray: 0.14, scan_speed: 0.05,
        grain_size_ms: 340.0, density: 14.0, window_type: 1, reverse_prob: 0.12,
        stereo_spread: 0.65, pitch_semi: -12.0, harmonic_halo: 0.10, sub_level: 0.52, sub_octave: 0,
        filter_cutoff: 1650.0, filter_res: 0.28, filter_drive: 0.44, filter_env_amt: 0.38,
        env_attack: 0.55, env_decay: 1.50, env_sustain: 0.90, env_release: 1.10, ..Default::default() }
}


pub fn pharlight_choir() -> Patch {
    Patch {
        source_index: 2, position: 0.35, pos_spray: 0.20, scan_speed: 0.14,
        grain_size_ms: 280.0, density: 20.0, window_type: 0, reverse_prob: 0.28,
        stereo_spread: 0.88, harmonic_halo: 0.42, sub_level: 0.20, sub_octave: 1,
        filter_cutoff: 6200.0, filter_res: 0.14, filter_drive: 0.12, filter_env_amt: 0.20,
        env_attack: 0.42, env_decay: 1.30, env_sustain: 0.86, env_release: 0.95, ..Default::default() }
}


pub fn felt_nocturne() -> Patch {
    Patch {
        source_index: 3, position: 0.08, pos_spray: 0.10, scan_speed: 0.22,
        grain_size_ms: 190.0, density: 14.0, window_type: 2, reverse_prob: 0.32,
        stereo_spread: 0.64, harmonic_halo: 0.18, sub_level: 0.16, sub_octave: 1,
        filter_cutoff: 4200.0, filter_res: 0.12, filter_drive: 0.15, filter_env_amt: 0.18,
        env_attack: 0.12, env_decay: 1.20, env_sustain: 0.72, env_release: 0.80, ..Default::default() }
}


pub fn koto_rain() -> Patch {
    Patch {
        source_index: 7, position: 0.22, pos_spray: 0.42, scan_speed: 0.35,
        grain_size_ms: 90.0, density: 28.0, window_type: 4, reverse_prob: 0.22,
        stereo_spread: 0.94, pitch_spray: 2.0, harmonic_halo: 0.46, sub_level: 0.14, sub_octave: 1,
        filter_cutoff: 9200.0, filter_res: 0.16, filter_drive: 0.10, filter_env_amt: 0.20,
        env_attack: 0.08, env_decay: 1.00, env_sustain: 0.78, env_release: 0.85, ..Default::default() }
}


// --- Procedural Deterministic Factory Source Buffer (2.0 s @ 48 kHz, Root C4 = 261.6256 Hz) ---

pub const NUM_SOURCES: u64 = 8;
pub const NUM_WINDOWS: u64 = 5;

#[derive(Clone, Debug, Default)]
pub struct StereoSample {
    pub left: Vec<f32>,
    pub right: Vec<f32>,
}


/// Precomputed factory source textures (0..8) and grain window LUTs (0..5).
/// Build once and pass to `play_bank(...)` when rendering multiple Grainy notes.
#[derive(Clone, Debug, Default)]
pub struct GrainyBank {
    pub sources: Vec<Option<StereoSample>>,
    pub windows: Vec<Option<Vec<f64>>>,
}


pub(crate) fn window_slot(wtype: i64) -> u64 {
    if wtype >= 0 && wtype <= 3 { wtype as u64 } else { 4u64 }
}


/// Precomputes all 8 factory source textures and all 5 grain window LUTs.
impl GrainyBank {
    pub fn new() -> GrainyBank {
    let mut sources: Vec<Option<StereoSample>> = Vec::with_capacity((NUM_SOURCES) as usize);
    for i in 0..NUM_SOURCES {
        sources.push(Some(synth_factory_source(i as i64)))
    }
    let mut windows: Vec<Option<Vec<f64>>> = Vec::with_capacity((NUM_WINDOWS) as usize);
    for w in 0..NUM_WINDOWS {
        windows.push(Some(build_window_lut(w as i64)))
    }
    GrainyBank { sources, windows, ..Default::default() }
}
}


/// Precomputes only the requested factory source indices and window types.
impl GrainyBank {
    pub fn for_subset(source_indices: Vec<i64>, window_types: Vec<i64>) -> GrainyBank {
    let mut sources: Vec<Option<StereoSample>> = Vec::with_capacity((NUM_SOURCES) as usize);
    for _ in 0..NUM_SOURCES { sources.push(None) }
    for si in source_indices {
        let mut idx = (si).clamp(0, 7) as u64;
        if sources[(idx) as usize].is_none() {
            sources[(idx) as usize] = Some(synth_factory_source(idx as i64));
        }
    }
    let mut windows: Vec<Option<Vec<f64>>> = Vec::with_capacity((NUM_WINDOWS) as usize);
    for _ in 0..NUM_WINDOWS { windows.push(None) }
    for wt in window_types {
        let mut idx = window_slot(wt);
        if windows[(idx) as usize].is_none() {
            windows[(idx) as usize] = Some(build_window_lut(idx as i64));
        }
    }
    GrainyBank { sources, windows, ..Default::default() }
}
}


/// Precomputes only the sources and windows used by built-in `rt_strata_*` presets.
impl GrainyBank {
    pub fn for_builtins() -> GrainyBank {
    GrainyBank::for_subset(vec![0, 1], vec![1, 3])
}
}


pub(crate) fn synth_factory_source(src_idx: i64) -> StereoSample {
    let mut idx = (src_idx).clamp(0, 7);
    // 2.0 seconds of rich evolving stereo texture at C4 (261.6256 Hz)
    let mut len: u64 = (2.0 * crate::RATE).round() as u64;
    let mut left = vec_filled::<f32>(len, 0.0);
    let mut right = vec_filled::<f32>(len, 0.0);
    let mut f0 = 261.625565;
    let mut rng = Rng::new(1001u64 + idx as u64 * 7919u64);

    // Configure 8-partial additive + air-texture recipe per factory source
    let mut ratios: [f64; 8] = if idx == 0 {
        // Bowed Glass
        [1.000, 1.0018, 2.0005, 2.756, 3.0012, 4.004, 5.404, 6.008]
    } else if idx == 1 {
        // Nordic Strings
        [0.500, 1.000, 1.0035, 1.998, 2.004, 3.002, 4.005, 5.008]
    } else if idx == 2 {
        // Cathedral Choir
        [1.000, 1.004, 2.000, 2.996, 3.005, 4.002, 5.000, 6.003]
    } else if idx == 3 {
        // Felt Piano
        [1.000, 2.001, 3.004, 4.010, 5.020, 6.035, 7.055, 8.080]
    } else if idx == 4 {
        // Submerged Brass
        [0.500, 1.000, 1.500, 2.000, 3.001, 4.002, 5.004, 6.006]
    } else if idx == 5 {
        // Metallophone
        [1.000, 2.756, 5.404, 8.933, 2.002, 3.980, 6.120, 1.003]
    } else if idx == 6 {
        // Analog Tape Drift
        [0.500, 1.000, 1.005, 1.498, 2.003, 2.995, 4.007, 5.012]
    } else {
        // Eolian Harp
        [1.000, 1.498, 2.000, 2.997, 4.000, 5.002, 5.995, 8.004]
    };

    let mut amps: [f64; 8] = if idx == 0 {
        [1.00, 0.55, 0.42, 0.16, 0.22, 0.14, 0.07, 0.06]
    } else if idx == 1 {
        [0.45, 0.90, 0.82, 0.58, 0.52, 0.36, 0.24, 0.15]
    } else if idx == 2 {
        [0.95, 0.80, 0.55, 0.40, 0.32, 0.28, 0.16, 0.10]
    } else if idx == 3 {
        [1.00, 0.62, 0.36, 0.20, 0.12, 0.07, 0.04, 0.02]
    } else if idx == 4 {
        [0.75, 1.00, 0.42, 0.68, 0.48, 0.32, 0.20, 0.12]
    } else if idx == 5 {
        [1.00, 0.52, 0.28, 0.14, 0.36, 0.18, 0.10, 0.42]
    } else if idx == 6 {
        [0.60, 0.92, 0.85, 0.35, 0.55, 0.38, 0.24, 0.14]
    } else {
        [1.00, 0.45, 0.68, 0.42, 0.28, 0.20, 0.14, 0.08]
    };

    let mut pans: [f64; 8] = [0.46, 0.54, 0.34, 0.68, 0.28, 0.72, 0.22, 0.78];
    let mut swell_hz: [f64; 8] = [0.35, 0.29, 0.47, 0.61, 0.41, 0.73, 0.53, 0.67];
    let mut phases: [f64; 8] = [0.0, 0.7, 1.4, 2.1, 2.9, 3.8, 4.6, 5.4];
    let mut swell_w: [f64; 8] = [0.0; 8];
    let mut part_w: [f64; 8] = [0.0; 8];
    let mut inv_pans: [f64; 8] = [0.0; 8];
    for k in 0..8u64 {
        swell_w[(k) as usize] = crate::TAU * swell_hz[(k) as usize];
        part_w[(k) as usize] = crate::TAU * (f0 * ratios[(k) as usize]);
        inv_pans[(k) as usize] = 1.0 - pans[(k) as usize];
    }

    let mut air_bp_l = crate::Biquad { ..Default::default() };
    let mut air_bp_r = crate::Biquad { ..Default::default() };
    air_bp_l.set_bandpass(f0 * 4.0, 4.5);
    air_bp_r.set_bandpass(f0 * 4.03, 4.5);
    let mut peak: f64 = 1.0e-5;

    for i in 0..len {
        let mut t = i as f64 * crate::INV_RATE;
        // Smooth macro evolution across the 2.0 s source buffer
        let mut decay_shape = if idx == 3 || idx == 5 || idx == 7 {
            (-t * 1.1).exp() * 0.75 + 0.25
        } else {
            0.55 + 0.45 * (crate::PI * t / 2.0).sin()
        };
        let mut drift = if idx == 6 { 1.0 + 0.004 * (crate::TAU * 0.65 * t).sin() } else { 1.0 };

        let mut sl: f64 = 0.0;
        let mut sr: f64 = 0.0;
        for k in 0..8u64 {
            let mut sw = 0.62 + 0.38 * (swell_w[(k) as usize] * t + phases[(k) as usize]).sin();
            let mut ph = part_w[(k) as usize] * drift * t + phases[(k) as usize];
            let mut v = ph.sin() * amps[(k) as usize] * sw * decay_shape;
            sl += v * inv_pans[(k) as usize];
            sr += v * pans[(k) as usize];
        }
        let mut air = 0.08 * decay_shape;
        sl += air_bp_l.process(rng.noise()) * air;
        sr += air_bp_r.process(rng.noise()) * air;

        left[(i) as usize] = sl as f32;
        right[(i) as usize] = sr as f32;
        let mut m = (sl.abs()).max(sr.abs());
        if m > peak { peak = m };
    }

    // Normalize to 0.88 peak with smooth loop edge fades
    let mut g = (0.88 / peak) as f32;
    let mut fade: u64 = 480;
    for i in 0..len {
        let mut env: f32 = if i < fade {
            (0.5 * (1.0 - (crate::PI * i as f64 / fade as f64).cos())) as f32
        } else if i + fade >= len {
            let mut rem = (len - 1 - i) as f64 / fade as f64;
            (0.5 * (1.0 - (crate::PI * rem).cos())) as f32
        } else {
            1.0
        };
        left[(i) as usize] = left[(i) as usize] * g * env;
        right[(i) as usize] = right[(i) as usize] * g * env;
    }
    StereoSample { left, right, ..Default::default() }
}


// --- Precomputed 1024-Point Grain Window LUT & 4-Point Cubic Hermite Sample Reader ---

pub(crate) fn build_window_lut(wtype: i64) -> Vec<f64> {
    let mut size: u64 = 1024;
    let mut lut = vec_filled::<f64>(size + 1, 0.0);
    for i in 0..=size {
        let mut p = i as f64 / size as f64;
        let mut v = if wtype == 0 {
            0.5 * (1.0 - (crate::TAU * p).cos())
        } else if wtype == 1 {
            let mut d = (p - 0.5) * 5.0;
            (0.0f64).max((-0.5f64 * d * d).exp() - 0.0439f64)
        } else if wtype == 2 {
            if p < 0.25 { 0.5 * (1.0 - (crate::PI * p / 0.25).cos()) }
            else if p > 0.75 { 0.5 * (1.0 - (crate::PI * (1.0 - p) / 0.25).cos()) }
            else { 1.0 }
        } else if wtype == 3 {
            if p < 0.5 { 2.0 * p } else { 2.0 * (1.0 - p) }
        } else {
            if p < 0.08 { p / 0.08 } else { (-4.5 * (p - 0.08)).exp() }
        };
        lut[(i) as usize] = (0.0f64).max(v);
    }
    lut
}


#[inline]
pub(crate) fn lookup_window(lut: &[f64], phase: f64) -> f64 {
    let mut p = (phase).clamp(0.0f64, 1.0f64) * 1024.0;
    let mut idx = (p.floor() as u64).min(1023u64);
    let mut frac = p - idx as f64;
    lut[(idx) as usize] + frac * (lut[(idx + 1) as usize] - lut[(idx) as usize])
}


/// 4-point Cubic Hermite (Catmull-Rom) interpolation with branch-only bounds wrap.
#[inline]
pub(crate) fn read_sample_hermite(buf: &[f32], pos_in: f64) -> f64 {
    let mut len = buf.len() as u64;
    let mut len_f = len as f64;
    let mut pos = pos_in - (pos_in / len_f).floor() * len_f;
    let mut i1 = pos.floor() as u64;
    let mut frac = pos - i1 as f64;
    if i1 >= len {
        i1 = 0;
        frac = 0.0;
    }
    let mut i0 = if i1 == 0 { len - 1 } else { i1 - 1 };
    let mut i2 = if i1 + 1 < len { i1 + 1 } else { i1 + 1 - len };
    let mut i3 = if i1 + 2 < len { i1 + 2 } else { i1 + 2 - len };
    let mut y0 = buf[(i0) as usize] as f64;
    let mut y1 = buf[(i1) as usize] as f64;
    let mut y2 = buf[(i2) as usize] as f64;
    let mut y3 = buf[(i3) as usize] as f64;
    let mut c0 = y1;
    let mut c1 = 0.5 * (y2 - y0);
    let mut c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
    let mut c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);
    ((c3 * frac + c2) * frac + c1) * frac + c0
}


#[derive(Clone, Copy, Debug)]
pub struct Grain {
    pub active: bool,
    pub src_pos: f64,
    pub src_inc: f64,
    pub phase: f64,
    pub phase_inc: f64,
    pub pan_l: f64,
    pub pan_r: f64,
    pub amp: f64,
}
impl Default for Grain {
    fn default() -> Self {
        Self {
            active: false,
            src_pos: 0.0,
            src_inc: 1.0,
            phase: 0.0,
            phase_inc: 0.0001,
            pan_l: 0.707,
            pan_r: 0.707,
            amp: 1.0,
        }
    }
}


pub(crate) fn render_with(t: Trigger, p: Patch, src_l: &[f32], src_r: &[f32], win_lut: &[f64]) -> Sound {
    let mut rel_sec = (p.env_release).clamp(0.06f64, 2.5f64);
    let mut out = Sound::new_capped(t.gate + rel_sec + 0.02, t.max_frames);
    let mut pitches = crate::trigger_pitches(t.clone(), 261.625565);
    let mut n_voices = pitches.len() as u64;
    let mut norm = 1.0 / (n_voices as f64).sqrt();

    let mut drv = 1.0 + p.filter_drive * 2.2;
    let mut inv_tanh_drv = 1.0 / drv.tanh();
    let mut src_len_f = src_l.len() as u64 as f64;
    let mut root_hz = 261.625565;
    let mut grain_samples = (p.grain_size_ms * 0.001f64 * crate::RATE).clamp(512.0f64, 28800.0f64);
    let mut grain_phase_inc = 1.0 / grain_samples;
    let mut trig_rate = (p.density).clamp(2.0f64, 48.0f64) * crate::INV_RATE;
    let mut grain_norm = 1.0 / ((1.0f64).max(p.density * p.grain_size_ms * 0.001f64)).sqrt();

    let mut att_sec = (0.006f64).max(p.env_attack);
    let mut dec_sec = (0.02f64).max(p.env_decay);
    let mut dec_coeff = (-2.8 * crate::INV_RATE / dec_sec).exp();
    let mut rel_coeff = (-4.8 * crate::INV_RATE / rel_sec).exp();
    let mut q = 0.707 + (p.filter_res).clamp(0.0f64, 0.92f64) * 5.0;
    let mut sub_mult = if p.sub_octave == 0 { 0.25 } else { 0.5 };
    let mut n_frames = out.frames();

    for k in 0..n_voices {
        let mut rng = Rng::new(crate::mix_seed(t.seed, k + 1));
        let mut note_hz = pitches[(k) as usize] * (p.pitch_semi / 12.0f64).exp2();
        let mut pitch_ratio = (note_hz / root_hz).clamp(0.125f64, 4.0f64);

        let mut grains: [Grain; 24] = [Grain { ..Default::default() }; 24];
        let mut trig_accum: f64 = 1.0; // Spawn first grain immediately on onset
        let mut scan_pos = (p.position).clamp(0.0f64, 1.0f64);
        let mut sub_phase: f64 = 0.0;
        let mut svf_l = retake_engine::Svf::new(p.filter_cutoff, q);
        let mut svf_r = retake_engine::Svf::new(p.filter_cutoff, q);
        let mut adaa_l = crate::AdaaTanh { ..Default::default() };
        let mut adaa_r = crate::AdaaTanh { ..Default::default() };

        let mut env_val: f64 = 0.0;
        let mut env_stage: i64 = 0;

        for i in 0..n_frames {
            let mut s = i as f64 * crate::INV_RATE;
            let mut gate_open = s < t.gate;

            if !gate_open && env_stage < 3 { env_stage = 3 };
            if env_stage == 0 {
                env_val += crate::INV_RATE / att_sec;
                if env_val >= 1.0 { env_val = 1.0; env_stage = 1 };
            } else if env_stage == 1 {
                env_val = p.env_sustain + (env_val - p.env_sustain) * dec_coeff;
            } else {
                env_val *= rel_coeff;
            }

            // Advance scan position through the procedural texture buffer
            scan_pos = crate::wrap_phase(scan_pos + p.scan_speed * 0.25 * crate::INV_RATE);

            // Spawn new grains according to density
            trig_accum += trig_rate;
            if trig_accum >= 1.0 {
                trig_accum -= 1.0;
                // Find free grain slot or steal oldest
                let mut slot: u64 = 0;
                let mut best_phase: f64 = -1.0;
                for g_i in 0..24u64 {
                    if !grains[(g_i) as usize].active {
                        slot = g_i;
                        break;
                    }
                    if grains[(g_i) as usize].phase > best_phase {
                        best_phase = grains[(g_i) as usize].phase;
                        slot = g_i;
                    }
                }
                let mut jitter_pos = (rng.unit() - 0.5) * p.pos_spray;
                let mut start_norm = crate::wrap_phase(scan_pos + jitter_pos);
                let mut rev = rng.unit() < p.reverse_prob;
                let mut halo_semi = if rng.unit() < p.harmonic_halo * 0.45 {
                    if rng.unit() < 0.65 { 12.0 } else { 7.0 }
                } else {
                    0.0
                };
                let mut spray_semi = (rng.unit() * 2.0 - 1.0) * p.pitch_spray;
                let mut g_ratio = pitch_ratio * ((halo_semi + spray_semi) / 12.0f64).exp2();
                let mut pan = (rng.unit() * 2.0 - 1.0) * p.stereo_spread;
                let mut ang = (pan * 0.5 + 0.5) * (crate::PI * 0.5);
                grains[(slot) as usize] = Grain {
                    active: true,
                    src_pos: start_norm * src_len_f,
                    src_inc: if rev { -g_ratio } else { g_ratio },
                    phase: 0.0,
                    phase_inc: grain_phase_inc,
                    pan_l: ang.cos() * 1.41421356,
                    pan_r: ang.sin() * 1.41421356,
                    amp: if halo_semi > 0.0 { 0.68 } else { 1.0 }, ..Default::default() }
            }

            let mut sum_l: f64 = 0.0;
            let mut sum_r: f64 = 0.0;
            let mut active_cnt: u64 = 0;
            for g_i in 0..24u64 {
                if !grains[(g_i) as usize].active { continue }
                active_cnt += 1;
                let mut win = lookup_window(win_lut, grains[(g_i) as usize].phase);
                let mut s_l = read_sample_hermite(src_l, grains[(g_i) as usize].src_pos);
                let mut s_r = read_sample_hermite(src_r, grains[(g_i) as usize].src_pos);
                let mut g_amp = win * grains[(g_i) as usize].amp;
                sum_l += s_l * g_amp * grains[(g_i) as usize].pan_l;
                sum_r += s_r * g_amp * grains[(g_i) as usize].pan_r;

                grains[(g_i) as usize].src_pos += grains[(g_i) as usize].src_inc;
                grains[(g_i) as usize].phase += grains[(g_i) as usize].phase_inc;
                if grains[(g_i) as usize].phase >= 1.0 { grains[(g_i) as usize].active = false };
            }

            // Optional warm sub-oscillator
            sub_phase = crate::wrap_phase(sub_phase + note_hz * sub_mult * crate::INV_RATE);
            let mut sub = (crate::TAU * sub_phase).sin() * p.sub_level * 0.45;

            let mut dry_l = sum_l * grain_norm + sub;
            let mut dry_r = sum_r * grain_norm + sub;
            let mut in_l = if p.filter_drive > 0.01 { adaa_l.process(dry_l * drv) * inv_tanh_drv } else { dry_l };
            let mut in_r = if p.filter_drive > 0.01 { adaa_r.process(dry_r * drv) * inv_tanh_drv } else { dry_r };

            let mut cut_hz = (p.filter_cutoff * (env_val * p.filter_env_amt * 3.0f64).exp2()).clamp(40.0f64, 18000.0f64);
            if i % 16 == 0 {
                svf_l.set(cut_hz, q);
                svf_r.set(cut_hz, q)
            }
            let mut bl = svf_l.run(in_l);
            let mut br = svf_r.run(in_r);
            let mut fl = if p.filter_mode == 1 { bl.band } else if p.filter_mode == 2 { bl.high } else { bl.low };
            let mut fr = if p.filter_mode == 1 { br.band } else if p.filter_mode == 2 { br.high } else { br.low };

            let mut g_out = env_val * norm * p.output_gain * t.gain;
            let mut yl = crate::soft_knee_limit(fl * g_out, 0.44, 0.60);
            let mut yr = crate::soft_knee_limit(fr * g_out, 0.44, 0.60);
            let mut idx = i * 2;
            out.samples[(idx) as usize] = out.samples[(idx) as usize] + yl as f32;
            out.samples[(idx + 1) as usize] = out.samples[(idx + 1) as usize] + yr as f32;

            if n_voices == 1 {
                out.trace("pitch", "Hz", i, note_hz)
            } else {
                out.trace_note(k, "pitch", "Hz", i, note_hz)
            }
            if k == 0 {
                out.trace("level", "", i, env_val * t.gain);
                out.trace("cutoff", "Hz", i, cut_hz);
                out.trace("grains", "", i, active_cnt as f64)
            }
        }
    }
    out
}


/// Renders one note (or chord) through STRATA using a precomputed `GrainyBank`
/// (reuses factory source textures and window LUTs across repeated triggers).
pub fn play_bank(t: Trigger, p: Patch, bank: GrainyBank) -> Sound {
    let mut s_idx = (p.source_index).clamp(0, 7) as u64;
    let mut w_idx = window_slot(p.window_type);
    let mut have_s = s_idx < bank.sources.len() as u64 && bank.sources[(s_idx) as usize].is_some();
    let mut have_w = w_idx < bank.windows.len() as u64 && bank.windows[(w_idx) as usize].is_some();
    if have_s && have_w {
        if let (Some(src), Some(win)) = (bank.sources[(s_idx) as usize].as_ref(), bank.windows[(w_idx) as usize].as_ref()) {
            return render_with(t.clone(), p, &src.left, &src.right, &win);
        }
    }
    if have_s {
        let mut win_owned = build_window_lut(p.window_type);
        if let Some(src) = bank.sources[(s_idx) as usize].as_ref() {
            return render_with(t.clone(), p, &src.left, &src.right, &win_owned);
        }
    }
    if have_w {
        let mut src_owned = synth_factory_source(p.source_index);
        if let Some(win) = bank.windows[(w_idx) as usize].as_ref() {
            return render_with(t.clone(), p, &src_owned.left, &src_owned.right, &win);
        }
    }
    let mut src = synth_factory_source(p.source_index);
    let mut win = build_window_lut(p.window_type);
    render_with(t.clone(), p, &src.left, &src.right, &win)
}


/// Renders one note (or chord) through the STRATA granular synthesizer engine.
pub fn play(t: Trigger, p: Patch) -> Sound {
    let mut src = synth_factory_source(p.source_index);
    let mut win_lut = build_window_lut(p.window_type);
    render_with(t.clone(), p, &src.left, &src.right, &win_lut)
}

