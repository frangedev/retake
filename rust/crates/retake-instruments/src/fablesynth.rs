#![allow(unused_mut, unused_variables, unused_assignments, dead_code, non_snake_case, unused_parens, unused_imports)]
use retake_engine::{Rng, Sound, Trigger};
use crate::*;

fn vec_filled<T: Clone>(n: u64, v: T) -> Vec<T> {
    vec![v; n as usize]
}




// Pure Blood port of FableSynth WT-1 wavetable generator (Wavetables.h / Wavetables.cpp, AGPL-3.0).
// - 6 procedural tables: PRIME (0), BLOOM (1), PULSE (2), VOX (3), CHIME (4), GLITCH (5)
// - 16 morph frames x 2048 samples x 11 band-limited FFT mip levels (maxHarm = 1024 >> m)
// - Per-frame mip-0 peak normalization to 0.92 headroom, DC & Nyquist zeroed
// - Band-limited 4096-sample additive mipmapped sub-square table + 2048-sample sine LUT
// - Supports both full Bank precomputation and fast selective table/frame/mip synthesis

pub const WT_SIZE: u64 = 2048;
pub const WT_MASK: u64 = 2047;
pub const WT_FRAMES: u64 = 16;
pub const WT_MIPS: u64 = 11;

pub const TABLE_PRIME: i64 = 0;
pub const TABLE_BLOOM: i64 = 1;
pub const TABLE_PULSE: i64 = 2;
pub const TABLE_VOX: i64 = 3;
pub const TABLE_CHIME: i64 = 4;
pub const TABLE_GLITCH: i64 = 5;

pub const SUBSQ_SIZE: u64 = 4096;
pub const SUBSQ_MASK: u64 = 4095;

pub(crate) const SINE_PH: f64 = -1.5707963267948966;

/// Compact or full band-limited wavetable layout descriptor.
/// Frame-major, then mip-major: index = (((frame - frame_base) * mips + (mip - mip_base)) * WT_SIZE) + sample.
#[derive(Clone, Copy, Debug)]
pub struct WtLayout {
    pub frame_base: u64,
    pub frames: u64,
    pub mip_base: u64,
    pub mips: u64,
}
impl Default for WtLayout {
    fn default() -> Self {
        Self {
            frame_base: 0,
            frames: WT_FRAMES,
            mip_base: 0,
            mips: WT_MIPS,
        }
    }
}


impl WtLayout {
    #[inline]
    pub fn offset(&self, frame: u64, mip: u64) -> u64 {
        let mut l = self;
    if l.frames == 0 || l.mips == 0 { return 0 }
    let mut fi = if frame <= l.frame_base { 0u64 } else { (frame - l.frame_base).min(l.frames - 1) };
    let mut mi = if mip <= l.mip_base { 0u64 } else { (mip - l.mip_base).min(l.mips - 1) };
    (fi * l.mips + mi) * WT_SIZE
}
}


/// One band-limited wavetable with `frames` morph frames x `mips` mip levels x `size` samples.
/// Full tables have `frame_base == 0, frames == WT_FRAMES, mip_base == 0, mips == WT_MIPS`.
/// Subset tables allocate only `(f_hi - f_lo + 1) * (m_hi - m_lo + 1) * WT_SIZE` floats.
#[derive(Clone, Debug, Default)]
pub struct Wavetable {
    pub frames: u64,
    pub mips: u64,
    pub size: u64,
    pub frame_base: u64,
    pub mip_base: u64,
    pub data: Vec<f32>,
}


impl Wavetable {
    #[inline]
    pub fn layout(&self) -> WtLayout {
        let mut w = self;
    WtLayout { frame_base: w.frame_base, frames: w.frames, mip_base: w.mip_base, mips: w.mips, ..Default::default() }
}
}


/// Precomputed factory bank (all 6 tables + band-limited sub-square mips).
/// Build once and pass to `play_bank(...)` when rendering many WT-1 notes.
#[derive(Clone, Debug, Default)]
pub struct Bank {
    pub tables: Vec<Wavetable>,
    pub sub_square: Vec<f32>,
}


/// In-place iterative radix-2 complex FFT (length `n` must be a power of two).
pub fn fft(re: &mut [f64], im: &mut [f64], n: u64, inverse: bool) {
    let mut j: u64 = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while (j & bit) != 0 {
            j = j ^ bit;
            bit = bit >> 1;
        }
        j = j ^ bit;
        if i < j {
            let mut tr = re[(i) as usize];
            re[(i) as usize] = re[(j) as usize];
            re[(j) as usize] = tr;
            let mut ti = im[(i) as usize];
            im[(i) as usize] = im[(j) as usize];
            im[(j) as usize] = ti;
        }
    }
    let mut len: u64 = 2;
    while len <= n {
        let mut sign: f64 = if inverse { 2.0 } else { -2.0 };
        let mut ang = sign * crate::PI / len as f64;
        let mut wr = (ang).cos();
        let mut wi = (ang).sin();
        let mut half = len >> 1;
        let mut i: u64 = 0;
        while i < n {
            let mut cr: f64 = 1.0;
            let mut ci: f64 = 0.0;
            for k in 0..half {
                let mut a = i + k;
                let mut b = a + half;
                let mut ur = re[(a) as usize];
                let mut ui = im[(a) as usize];
                let mut xr = re[(b) as usize];
                let mut xi = im[(b) as usize];
                let mut vr = xr * cr - xi * ci;
                let mut vi = xr * ci + xi * cr;
                re[(a) as usize] = ur + vr;
                im[(a) as usize] = ui + vi;
                re[(b) as usize] = ur - vr;
                im[(b) as usize] = ui - vi;
                let mut ncr = cr * wr - ci * wi;
                ci = cr * wi + ci * wr;
                cr = ncr;
            }
            i += len;
        }
        len = len << 1;
    }
    if inverse {
        let mut inv_n = 1.0 / n as f64;
        for i in 0..n {
            re[(i) as usize] *= inv_n;
            im[(i) as usize] *= inv_n;
        }
    }
}


#[inline]
pub(crate) fn set_harm(re: &mut [f64], im: &mut [f64], k: u64, a: f64, ph: f64) {
    let mut c = a * (ph).cos();
    let mut s = a * (ph).sin();
    re[(k) as usize] += c;
    im[(k) as usize] += s;
    re[(WT_SIZE - k) as usize] += c;
    im[(WT_SIZE - k) as usize] -= s;
}


#[inline]
pub(crate) fn lerp(a: f64, b: f64, t: f64) -> f64 { a + (b - a) * t }


pub(crate) fn spec_prime(t: f64, re: &mut [f64], im: &mut [f64]) {
    let mut seg = (2.9999f64).min(t * 3.0f64);
    let mut s = (seg).floor() as u64;
    let mut f = seg - s as f64;
    for k in 1..1025u64 {
        let mut kf = k as f64;
        let mut sine: f64 = if k == 1 { 1.0 } else { 0.0 };
        let mut tri: f64 = if (k & 1) == 1 {
            let mut sgn: f64 = if (((k - 1) >> 1) & 1) == 0 { 1.0 } else { -1.0 };
            sgn / (kf * kf)
        } else {
            0.0
        };
        let mut saw = 1.0 / kf;
        let mut sqr: f64 = if (k & 1) == 1 { 1.27 / kf } else { 0.0 };
        let mut a = if s == 0 {
            lerp(sine, tri, f)
        } else if s == 1 {
            lerp(tri, saw, f)
        } else {
            lerp(saw, sqr, f)
        };
        if a != 0.0 { set_harm(re, im, k, a, SINE_PH) }
    }
}


pub(crate) fn spec_bloom(t: f64, re: &mut [f64], im: &mut [f64]) {
    let mut n = (1.0 + (t * t * 220.0f64).floor());
    for k in 1..1025u64 {
        let mut kf = k as f64;
        let mut ratio = kf / n;
        let mut r2 = ratio * ratio;
        let mut roll = (-(r2 * r2)).exp();
        let mut a = roll / (kf).powf(1.25f64);
        if a < 1.0e-5 { break }
        let mut ph = SINE_PH + (kf * 12.9898f64).sin() * 0.7 * t;
        set_harm(re, im, k, a, ph)
    }
}


pub(crate) fn spec_pulse(t: f64, re: &mut [f64], im: &mut [f64]) {
    let mut d = 0.5 - 0.44 * t;
    for k in 1..1025u64 {
        let mut kf = k as f64;
        let mut pkd = crate::PI * kf * d;
        let mut a = (2.0 / (kf * crate::PI)) * (pkd).sin();
        set_harm(re, im, k, a, SINE_PH - pkd)
    }
}


pub(crate) fn spec_vox(t: f64, re: &mut [f64], im: &mut [f64]) {
    let mut vf0: [f64; 5] = [730.0, 530.0, 390.0, 570.0, 440.0];
    let mut vf1: [f64; 5] = [1090.0, 1840.0, 1990.0, 840.0, 1020.0];
    let mut vf2: [f64; 5] = [2440.0, 2480.0, 2550.0, 2410.0, 2240.0];
    let mut pos = t * 4.0;
    let mut v = (3u64).min((pos).floor() as u64);
    let mut f = pos - v as f64;
    let mut f0 = lerp(vf0[(v) as usize], vf0[(v + 1) as usize], f);
    let mut f1 = lerp(vf1[(v) as usize], vf1[(v + 1) as usize], f);
    let mut f2 = lerp(vf2[(v) as usize], vf2[(v + 1) as usize], f);
    for k in 1..257u64 {
        let mut kf = k as f64;
        let mut freq = kf * 110.0;
        let mut d0 = (freq - f0) / 95.0;
        let mut d1 = (freq - f1) / 120.0;
        let mut d2 = (freq - f2) / 160.0;
        let mut g = 0.04
            + 1.0 * (-0.5f64 * d0 * d0).exp()
            + 0.55 * (-0.5f64 * d1 * d1).exp()
            + 0.32 * (-0.5f64 * d2 * d2).exp();
        set_harm(re, im, k, g / (kf).powf(0.75f64), SINE_PH)
    }
}


pub(crate) fn spec_chime(t: f64, re: &mut [f64], im: &mut [f64]) {
    let mut partials: [u64; 10] = [1, 2, 3, 5, 7, 9, 13, 16, 19, 24];
    let mut t_safe = (t).max(0.001f64);
    for j in 0..10u64 {
        let mut k = partials[(j) as usize];
        let mut jf = j as f64;
        let mut base = 1.0 / (jf + 1.0f64).powf(0.8f64);
        let mut a = base * (t_safe).powf(jf * 0.45f64);
        let mut ph_raw = jf * jf * 1.7;
        let mut ph = SINE_PH + (ph_raw - (ph_raw / crate::TAU).floor() * crate::TAU);
        set_harm(re, im, k, a, ph);
        if j > 0 && t > 0.15 {
            set_harm(re, im, k + 1, a * 0.28 * t, ph + 1.1)
        }
    }
}


pub(crate) fn wave_glitch(t: f64, re: &mut [f64], im: &mut [f64]) {
    let mut levels = lerp(40.0, 2.4, t);
    let mut hold = 1u64 + (t * 40.0f64).round() as u64;
    let mut held: f64 = 0.0;
    let mut inv_sz = crate::TAU / WT_SIZE as f64;
    for n in 0..WT_SIZE {
        if n % hold == 0 {
            let mut nf = n as f64;
            let mut x = (nf * inv_sz).sin()
                + 0.45 * t * (5.0f64 * nf * inv_sz + 1.3f64).sin()
                + 0.2 * t * (9.0f64 * nf * inv_sz + 2.6f64).sin();
            held = (x * levels).round() / levels;
        }
        re[(n) as usize] = held;
        im[(n) as usize] = 0.0;
    }
    fft(re, im, WT_SIZE, false);
}


pub(crate) fn build_frame_spectrum(table_id: i64, frame: u64, re: &mut [f64], im: &mut [f64]) {
    for i in 0..WT_SIZE {
        re[(i) as usize] = 0.0;
        im[(i) as usize] = 0.0;
    }
    let mut t = frame as f64 / (WT_FRAMES - 1) as f64;
    if table_id == TABLE_PRIME {
        spec_prime(t, re, im)
    } else if table_id == TABLE_BLOOM {
        spec_bloom(t, re, im)
    } else if table_id == TABLE_PULSE {
        spec_pulse(t, re, im)
    } else if table_id == TABLE_VOX {
        spec_vox(t, re, im)
    } else if table_id == TABLE_CHIME {
        spec_chime(t, re, im)
    } else {
        wave_glitch(t, re, im)
    }
    // Kill DC and Nyquist
    re[(0) as usize] = 0.0;
    im[(0) as usize] = 0.0;
    re[(WT_SIZE >> 1) as usize] = 0.0;
    im[(WT_SIZE >> 1) as usize] = 0.0;
}


/// Builds one procedural table for the requested frame range [f_lo..=f_hi] and mip range [m_lo..=m_hi]
/// using compact subset storage of `(f_hi - f_lo + 1) * (m_hi - m_lo + 1) * WT_SIZE` floats.
/// Uses exact mip-0 peak normalization (0.92 headroom) for every generated frame, so selective builds
/// are bit-identical to the full table on all requested frames and mips.
pub fn build_table_subset(table_id: i64, f_lo: u64, f_hi: u64, m_lo: u64, m_hi: u64) -> Wavetable {
    let mut tid = (table_id).clamp(0i64, 5i64);
    let mut fl = (f_lo).min(WT_FRAMES - 1);
    let mut fh = ((f_hi).max(fl)).min(WT_FRAMES - 1);
    let mut ml = (m_lo).min(WT_MIPS - 1);
    let mut mh = ((m_hi).max(ml)).min(WT_MIPS - 1);
    let mut n_frames = fh - fl + 1;
    let mut n_mips = mh - ml + 1;

    let mut data = vec_filled::<f32>(n_frames * n_mips * WT_SIZE, 0.0);
    let mut re = vec_filled::<f64>(WT_SIZE, 0.0);
    let mut im = vec_filled::<f64>(WT_SIZE, 0.0);
    let mut wre = vec_filled::<f64>(WT_SIZE, 0.0);
    let mut wim = vec_filled::<f64>(WT_SIZE, 0.0);

    for f in fl..fh + 1 {
        let mut fi = f - fl;
        build_frame_spectrum(tid, f, &mut re[(0) as usize..(WT_SIZE) as usize], &mut im[(0) as usize..(WT_SIZE) as usize]);
        // Always compute mip 0 first to get exact per-frame 0.92 headroom normalization.
        for i in 0..WT_SIZE {
            wre[(i) as usize] = re[(i) as usize];
            wim[(i) as usize] = im[(i) as usize];
        }
        fft(&mut wre[(0) as usize..(WT_SIZE) as usize], &mut wim[(0) as usize..(WT_SIZE) as usize], WT_SIZE, true);
        let mut peak: f64 = 1.0e-9;
        for i in 0..WT_SIZE {
            let mut a = wre[(i) as usize].abs();
            if a > peak { peak = a };
        }
        let mut scale = 0.92 / peak;
        if ml == 0 {
            let mut off0 = (fi * n_mips) * WT_SIZE;
            for i in 0..WT_SIZE {
                data[(off0 + i) as usize] = (wre[(i) as usize] * scale) as f32;
            }
        }
        let mut m_start = if ml == 0 { 1u64 } else { ml };
        for m in m_start..mh + 1 {
            let mut max_harm = 1024u64 >> m;
            for i in 0..WT_SIZE {
                wre[(i) as usize] = re[(i) as usize];
                wim[(i) as usize] = im[(i) as usize];
            }
            for k in max_harm + 1..WT_SIZE - max_harm {
                wre[(k) as usize] = 0.0;
                wim[(k) as usize] = 0.0;
            }
            fft(&mut wre[(0) as usize..(WT_SIZE) as usize], &mut wim[(0) as usize..(WT_SIZE) as usize], WT_SIZE, true);
            let mut off = (fi * n_mips + (m - ml)) * WT_SIZE;
            for i in 0..WT_SIZE {
                data[(off + i) as usize] = (wre[(i) as usize] * scale) as f32;
            }
        }
    }
    Wavetable { frames: n_frames, mips: n_mips, size: WT_SIZE, frame_base: fl, mip_base: ml, data, ..Default::default() }
}


/// Builds a complete 16-frame x 11-mip wavetable for `table_id` (0..5).
pub fn build_table(table_id: i64) -> Wavetable {
    build_table_subset(table_id, 0, WT_FRAMES - 1, 0, WT_MIPS - 1)
}


/// Builds a compact band-limited sub-square subset storing only `(m_hi - m_lo + 1) * SUBSQ_SIZE` floats.
/// Returns `(mip_base, mips, data)`.
pub fn build_sub_square_compact(m_lo: u64, m_hi: u64) -> (u64, u64, Vec<f32>) {
    let mut ml = (m_lo).min(WT_MIPS - 1);
    let mut mh = ((m_hi).max(ml)).min(WT_MIPS - 1);
    let mut n_mips = mh - ml + 1;
    let mut re = vec_filled::<f64>(SUBSQ_SIZE, 0.0);
    let mut im = vec_filled::<f64>(SUBSQ_SIZE, 0.0);
    let mut wre = vec_filled::<f64>(SUBSQ_SIZE, 0.0);
    let mut wim = vec_filled::<f64>(SUBSQ_SIZE, 0.0);
    let mut out = vec_filled::<f32>(n_mips * SUBSQ_SIZE, 0.0);
    let mut scale = 2.0 * SUBSQ_SIZE as f64 / crate::PI;
    let mut k: u64 = 1;
    while k <= 1024 {
        let mut a = scale / k as f64;
        im[(k) as usize] = -a;
        im[(SUBSQ_SIZE - k) as usize] = a;
        k += 2;
    }
    for m in ml..mh + 1 {
        let mut max_harm = 1024u64 >> m;
        for i in 0..SUBSQ_SIZE {
            wre[(i) as usize] = re[(i) as usize];
            wim[(i) as usize] = im[(i) as usize];
        }
        for h in max_harm + 1..SUBSQ_SIZE - max_harm {
            wre[(h) as usize] = 0.0;
            wim[(h) as usize] = 0.0;
        }
        fft(&mut wre[(0) as usize..(SUBSQ_SIZE) as usize], &mut wim[(0) as usize..(SUBSQ_SIZE) as usize], SUBSQ_SIZE, true);
        let mut off = (m - ml) * SUBSQ_SIZE;
        for i in 0..SUBSQ_SIZE {
            out[(off + i) as usize] = wre[(i) as usize] as f32;
        }
    }
    (ml, n_mips, out)
}


/// Builds the band-limited mipmapped sub-square table for mip range [m_lo..=m_hi] via iFFT.
/// Exact odd-harmonic 4/pi * sum(sin(2*pi*k*n/N)/k) for k = 1, 3, 5, ..., 1024 >> m.
pub fn build_sub_square_subset(m_lo: u64, m_hi: u64) -> Vec<f32> {
    let mut ml = (m_lo).min(WT_MIPS - 1);
    let mut mh = ((m_hi).max(ml)).min(WT_MIPS - 1);
    let (_, _, mut compact) = build_sub_square_compact(ml, mh);
    if ml == 0 && mh == WT_MIPS - 1 {
        return compact;
    }
    let mut out = vec_filled::<f32>(WT_MIPS * SUBSQ_SIZE, 0.0);
    let mut n_mips = mh - ml + 1;
    for m in 0..n_mips {
        let mut src_off = m * SUBSQ_SIZE;
        let mut dst_off = (ml + m) * SUBSQ_SIZE;
        for i in 0..SUBSQ_SIZE {
            out[(dst_off + i) as usize] = compact[(src_off + i) as usize];
        }
    }
    out
}


/// Builds the complete 11-mip band-limited sub-square table (11 mips x 4096 samples) via iFFT.
pub fn build_sub_square_table() -> Vec<f32> {
    build_sub_square_subset(0, WT_MIPS - 1)
}


/// Precomputes all 6 factory wavetables and the band-limited sub-square table.
impl Bank {
    pub fn new() -> Bank {
    let mut tables: Vec<Wavetable> = Vec::with_capacity((6) as usize);
    for id in 0..6i64 {
        tables.push(build_table(id))
    }
    Bank { tables, sub_square: build_sub_square_table(), ..Default::default() }
}
}


/// 4-point Cubic Hermite (Catmull-Rom) wavetable read at wrapped sample indices.
#[inline]
pub fn read_hermite_wt(data: &[f32], off: u64, ph: f64) -> f64 {
    let mut ii = (ph).floor() as i64;
    let mut f = ph - ii as f64;
    let mut idx = (((ii % 2048) + 2048) % 2048) as u64;
    let mut im1 = (idx + WT_SIZE - 1) & WT_MASK;
    let mut i1 = (idx + 1) & WT_MASK;
    let mut i2 = (idx + 2) & WT_MASK;
    let mut ym1 = data[(off + im1) as usize] as f64;
    let mut y0 = data[(off + idx) as usize] as f64;
    let mut y1 = data[(off + i1) as usize] as f64;
    let mut y2 = data[(off + i2) as usize] as f64;
    let mut c1 = 0.5 * (y1 - ym1);
    let mut c2 = ym1 - 2.5 * y0 + 2.0 * y1 - 0.5 * y2;
    let mut c3 = 0.5 * (y2 - ym1) + 1.5 * (y0 - y1);
    ((c3 * f + c2) * f + c1) * f + y0
}


/// 4-point Cubic Hermite read of the band-limited 4096-sample sub-square table.
#[inline]
pub fn read_hermite_subsq(data: &[f32], off: u64, ph: f64) -> f64 {
    let mut p = ph * SUBSQ_SIZE as f64;
    let mut ii = (p).floor() as i64;
    let mut f = p - ii as f64;
    let mut idx = (((ii % 4096) + 4096) % 4096) as u64;
    let mut im1 = (idx + SUBSQ_SIZE - 1) & SUBSQ_MASK;
    let mut i1 = (idx + 1) & SUBSQ_MASK;
    let mut i2 = (idx + 2) & SUBSQ_MASK;
    let mut ym1 = data[(off + im1) as usize] as f64;
    let mut y0 = data[(off + idx) as usize] as f64;
    let mut y1 = data[(off + i1) as usize] as f64;
    let mut y2 = data[(off + i2) as usize] as f64;
    let mut c1 = 0.5 * (y1 - ym1);
    let mut c2 = ym1 - 2.5 * y0 + 2.0 * y1 - 0.5 * y2;
    let mut c3 = 0.5 * (y2 - ym1) + 1.5 * (y0 - y1);
    ((c3 * f + c2) * f + c1) * f + y0
}


/// Selects mip level and crossfade blend for phase increment `inc` (cycles/sample) inside 0.475*sr.
#[inline]
pub fn select_mip(inc: f64, max_mips: u64) -> (u64, u64, f64) {
    if max_mips <= 1 { return (0u64, 0u64, 0.0) }
    let mut mip_f = ((inc).max(1.0e-9f64) * 1024.0 / 0.475).log2();
    let mut mip: u64 = 0;
    let mut blend: f64 = 0.0;
    if mip_f > 0.0 {
        let mut m_raw = (mip_f).ceil() as u64;
        mip = (max_mips - 1).min(m_raw);
        if mip > 0 {
            let mut over = mip_f - (mip - 1) as f64;
            if over < 0.07 {
                blend = 1.0 - over / 0.07;
            }
        }
    }
    let mut fine = if mip > 0 { mip - 1 } else { 0u64 };
    (mip, fine, blend)
}





// Pure Blood port of FableSynth WT-1 (Engine.h / Engine.cpp / DriveOs.h / Presets.cpp, AGPL-3.0):
// - Dual morphing wavetable oscillators (6 procedural tables x 16 frames x 11 FFT mip levels)
// - Up to 16 unison voices per osc with detune, stereo spread, blend energy norm, pan
// - All 10 warp modes: SYNC (4-sample cosine reset crossfade), SYNC WIN, BEND, ASYM,
//   PWM (C1 quadratic fillet), MIRROR (C1 quadratic fillet), QUANTIZE, FM, AM, RM
// - Band-limited Sub oscillator (Sine / mipmapped 4096-pt Square) + White / Kellet Pink Noise
// - Dual per-voice filter (Serial / Parallel / Split): LP12, LP24 (Finding B3 single resonant stage),
//   BP12, HP12, NOTCH, tuned COMB (Hermite bitmask delay), VOWEL (3 parallel ZDF-SVF formants)
// - 11th-order Valenzuela/Constantinides HIIR 2x oversampled ADAA1 tanh drive (DriveOs2)
// - 2 ADSR envelopes + 2 LFOs (5 shapes, tempo sync, rise, one-shot) + 4-slot mod matrix
// - Per-voice DC blocker, glide, plus optional post-voice Drive, Stereo Chorus, and 3-band EQ
// - 22 factory presets ported from Presets.cpp + warp showcases

// ---- Warp modes ----
pub const WARP_OFF: i64 = 0;
pub const WARP_SYNC: i64 = 1;
pub const WARP_SYNCWIN: i64 = 2;
pub const WARP_BEND: i64 = 3;
pub const WARP_ASYM: i64 = 4;
pub const WARP_PWM: i64 = 5;
pub const WARP_MIRROR: i64 = 6;
pub const WARP_QUANT: i64 = 7;
pub const WARP_FM: i64 = 8;
pub const WARP_AM: i64 = 9;
pub const WARP_RM: i64 = 10;

// ---- Filter types & routes ----
pub const FLT_LP12: i64 = 0;
pub const FLT_LP24: i64 = 1;
pub const FLT_BP12: i64 = 2;
pub const FLT_HP12: i64 = 3;
pub const FLT_NOTCH: i64 = 4;
pub const FLT_COMB: i64 = 5;
pub const FLT_VOWEL: i64 = 6;

pub const ROUTE_SERIAL: i64 = 0;
pub const ROUTE_PARALLEL: i64 = 1;
pub const ROUTE_SPLIT: i64 = 2;

// ---- LFO shapes ----
pub const LFO_SINE: i64 = 0;
pub const LFO_TRI: i64 = 1;
pub const LFO_SAW: i64 = 2;
pub const LFO_SQR: i64 = 3;
pub const LFO_SH: i64 = 4;

// ---- Mod sources (exact FableSynth indices) ----
pub const SRC_NONE: i64 = 0;
pub const SRC_LFO1: i64 = 1;
pub const SRC_LFO2: i64 = 2;
pub const SRC_MOD_ENV: i64 = 3;
pub const SRC_VELO: i64 = 4;
pub const SRC_NOTE: i64 = 5;
pub const SRC_RANDOM: i64 = 15;

// ---- Mod destinations (exact FableSynth indices) ----
pub const DST_NONE: i64 = 0;
pub const DST_A_POS: i64 = 1;
pub const DST_B_POS: i64 = 2;
pub const DST_F1_CUT: i64 = 3;
pub const DST_PITCH: i64 = 4;
pub const DST_AMP: i64 = 5;
pub const DST_PAN: i64 = 6;
pub const DST_A_LVL: i64 = 7;
pub const DST_B_LVL: i64 = 8;
pub const DST_F2_CUT: i64 = 9;
pub const DST_F2_RES: i64 = 10;
pub const DST_A_DETUNE: i64 = 11;
pub const DST_A_SPREAD: i64 = 12;
pub const DST_A_PAN: i64 = 13;
pub const DST_B_DETUNE: i64 = 14;
pub const DST_B_SPREAD: i64 = 15;
pub const DST_B_PAN: i64 = 16;
pub const DST_F1_RES: i64 = 17;
pub const DST_F1_DRIVE: i64 = 18;
pub const DST_F1_ENV: i64 = 19;
pub const DST_F1_KEY: i64 = 20;
pub const DST_F2_DRIVE: i64 = 21;
pub const DST_F2_ENV: i64 = 22;
pub const DST_F2_KEY: i64 = 23;
pub const DST_SUB_LVL: i64 = 24;
pub const DST_NOISE_LVL: i64 = 25;
pub const DST_A_BLEND: i64 = 26;
pub const DST_B_BLEND: i64 = 27;
pub const DST_A_WARP: i64 = 28;
pub const DST_B_WARP: i64 = 29;

// ---- Mod polarity ----
pub const POL_SRC: i64 = 0;
pub const POL_UNI: i64 = 1;
pub const POL_BI: i64 = 2;

pub(crate) const MAX_UNI: u64 = 16;
pub(crate) const CHUNK: u64 = 128;
pub(crate) const COMB_CAP: u64 = 4096;
pub(crate) const COMB_MASK: u64 = 4095;
pub(crate) const SYNC_FADE: f64 = 4.0;
pub(crate) const SYNC_HEADROOM: f64 = 1.5;
pub(crate) const SYNC_MAX_CPS: f64 = 0.25;
pub(crate) const FM_MAX_CYCLES: f64 = 2.0;
pub(crate) const SYNCWIN_GAIN: f64 = 1.63;
pub(crate) const WARP_MIP_MAX: f64 = 16.0;
pub(crate) const DC_R: f64 = 0.9998;

#[derive(Clone, Copy, Debug)]
pub struct OscPatch {
    pub on: bool,
    pub table: i64,
    pub pos: f64,
    pub oct: i64,
    pub semi: i64,
    pub fine: f64,
    pub unison: i64,
    pub detune: f64,
    pub spread: f64,
    pub blend: f64,
    pub level: f64,
    pub pan: f64,
    pub warp: i64,
    pub warp_amt: f64,
}
impl Default for OscPatch {
    fn default() -> Self {
        Self {
            on: true,
            table: 0,
            pos: 0.0,
            oct: 0,
            semi: 0,
            fine: 0.0,
            unison: 1,
            detune: 0.2,
            spread: 0.6,
            blend: 1.0,
            level: 0.75,
            pan: 0.0,
            warp: 0,
            warp_amt: 0.0,
        }
    }
}


#[derive(Clone, Copy, Debug)]
pub struct FilterPatch {
    pub on: bool,
    pub ftype: i64,
    pub cutoff: f64,
    pub res: f64,
    pub drive: f64,
    pub env: f64,
    pub key: f64,
}
impl Default for FilterPatch {
    fn default() -> Self {
        Self {
            on: true,
            ftype: 1,
            cutoff: 9000.0,
            res: 0.18,
            drive: 0.0,
            env: 0.0,
            key: 0.0,
        }
    }
}


#[derive(Clone, Copy, Debug)]
pub struct EnvPatch {
    pub a: f64,
    pub d: f64,
    pub s: f64,
    pub r: f64,
}
impl Default for EnvPatch {
    fn default() -> Self {
        Self {
            a: 0.004,
            d: 0.25,
            s: 0.8,
            r: 0.3,
        }
    }
}


#[derive(Clone, Copy, Debug)]
pub struct LfoPatch {
    pub shape: i64,
    pub rate: f64,
    pub sync: bool,
    pub sync_div: i64,
    pub rise: f64,
    pub phase: f64,
    pub oneshot: bool,
}
impl Default for LfoPatch {
    fn default() -> Self {
        Self {
            shape: 0,
            rate: 2.0,
            sync: false,
            sync_div: 2,
            rise: 0.0,
            phase: 0.0,
            oneshot: false,
        }
    }
}


#[derive(Clone, Copy, Debug)]
pub struct ModRoute {
    pub src: i64,
    pub dst: i64,
    pub amt: f64,
    pub pol: i64,
    pub curve: f64,
}
impl Default for ModRoute {
    fn default() -> Self {
        Self {
            src: 0,
            dst: 0,
            amt: 0.0,
            pol: 0,
            curve: 0.0,
        }
    }
}


/// Complete FableSynth WT-1 patch parameters.
#[derive(Clone, Copy, Debug)]
pub struct Patch {
    pub osc_a: OscPatch,
    pub osc_b: OscPatch,
    pub sub_on: bool,
    pub sub_shape: i64,
    pub sub_oct: i64,
    pub sub_level: f64,
    pub noise_on: bool,
    pub noise_type: i64,
    pub noise_level: f64,
    pub filter1: FilterPatch,
    pub filter_route: i64,
    pub filter2: FilterPatch,
    pub env1: EnvPatch,
    pub env2: EnvPatch,
    pub lfo1: LfoPatch,
    pub lfo2: LfoPatch,
    pub mod1: ModRoute,
    pub mod2: ModRoute,
    pub mod3: ModRoute,
    pub mod4: ModRoute,
    pub glide: f64,
    pub fx_drive_on: bool,
    pub fx_drive_amt: f64,
    pub fx_drive_mix: f64,
    pub fx_drive_type: i64,
    pub fx_drive_tone: f64,
    pub fx_chorus_on: bool,
    pub fx_chorus_rate: f64,
    pub fx_chorus_depth: f64,
    pub fx_chorus_mix: f64,
    pub fx_eq_on: bool,
    pub fx_eq_low: f64,
    pub fx_eq_mid: f64,
    pub fx_eq_mfreq: f64,
    pub fx_eq_high: f64,
    pub output_gain: f64,
}
impl Default for Patch {
    fn default() -> Self {
        Self {
            osc_a: OscPatch::default(),
            osc_b: OscPatch { on: false, table: 1, ..Default::default() },
            sub_on: false,
            sub_shape: 0,
            sub_oct: -1,
            sub_level: 0.5,
            noise_on: false,
            noise_type: 0,
            noise_level: 0.25,
            filter1: FilterPatch::default(),
            filter_route: 0,
            filter2: FilterPatch { on: false, ftype: 0, cutoff: 2000.0, ..Default::default() },
            env1: EnvPatch::default(),
            env2: EnvPatch { a: 0.01, d: 0.35, s: 0.0, r: 0.3, ..Default::default() },
            lfo1: LfoPatch { rate: 2.0, ..Default::default() },
            lfo2: LfoPatch { rate: 5.0, ..Default::default() },
            mod1: ModRoute::default(),
            mod2: ModRoute::default(),
            mod3: ModRoute::default(),
            mod4: ModRoute::default(),
            glide: 0.0,
            fx_drive_on: false,
            fx_drive_amt: 0.3,
            fx_drive_mix: 0.2,
            fx_drive_type: 0,
            fx_drive_tone: 0.0,
            fx_chorus_on: false,
            fx_chorus_rate: 0.6,
            fx_chorus_depth: 0.5,
            fx_chorus_mix: 0.4,
            fx_eq_on: false,
            fx_eq_low: 0.0,
            fx_eq_mid: 0.0,
            fx_eq_mfreq: 900.0,
            fx_eq_high: 0.0,
            output_gain: 0.72,
        }
    }
}


// =========================================================================
// 4x Cascaded 6th-Order Polyphase HIIR Oversampler + ADAA1 Tanh (192 kHz)
// Recomputes F1(dg * xp) at the current gain `dg` on every base sample so
// modulated drive never subtracts antiderivatives from mismatched gains.
// =========================================================================

#[derive(Clone, Copy, Debug)]
pub struct DriveOs4 {
    pub up1: crate::Halfband2xUp,
    pub up2: crate::Halfband2xUp,
    pub dn2: crate::Halfband2x,
    pub dn1: crate::Halfband2x,
    pub xp: f64,
    pub primed: bool,
}
impl Default for DriveOs4 {
    fn default() -> Self {
        Self {
            up1: crate::Halfband2xUp::default(),
            up2: crate::Halfband2xUp::default(),
            dn2: crate::Halfband2x::default(),
            dn1: crate::Halfband2x::default(),
            xp: 0.0,
            primed: false,
        }
    }
}


#[inline]
pub(crate) fn adaa1_step(a: f64, xp: f64, fp: f64, dg: f64, dcomp: f64, kf: f64, tiny: f64) -> (f64, f64) {
    let mut fa = crate::adaa_tanh_f1(dg * a);
    let mut dx = a - xp;
    let mut s = if dx.abs() <= tiny {
        let mut mid: f64 = dg * 0.5 * (a + xp);
        dcomp * mid.tanh()
    } else {
        kf * (fa - fp) / dx
    };
    (s, fa)
}


impl DriveOs4 {
    #[inline]
    pub fn run(&mut self, x: f64, engage: bool, sat_on: bool, mix: f64, dg: f64, dcomp: f64) -> f64 {
        let mut os = self;
    let mut xc = if (x).is_finite() { (x).clamp(-16.0f64, 16.0f64) } else { 0.0 };
    if !engage {
        os.xp = xc;
        os.primed = false;
        return xc;
    }
    let (mut u0, mut u1) = os.up1.upsample(xc);
    let (mut v0, mut v1) = os.up2.upsample(u0);
    let (mut v2, mut v3) = os.up2.upsample(u1);
    let mut a0 = if (v0).is_finite() { (v0).clamp(-16.0f64, 16.0f64) } else { 0.0 };
    let mut a1 = if (v1).is_finite() { (v1).clamp(-16.0f64, 16.0f64) } else { 0.0 };
    let mut a2 = if (v2).is_finite() { (v2).clamp(-16.0f64, 16.0f64) } else { 0.0 };
    let mut a3 = if (v3).is_finite() { (v3).clamp(-16.0f64, 16.0f64) } else { 0.0 };

    let mut o0 = a0;
    let mut o1 = a1;
    let mut o2 = a2;
    let mut o3 = a3;
    if sat_on {
        let mut kf = dcomp / dg;
        let mut tiny = 1.0e-5 / dg;
        let mut xp0 = if os.primed { os.xp } else { a0 };
        os.primed = true;
        // Recompute previous sample's antiderivative at the CURRENT gain `dg`.
        let mut fp0 = crate::adaa_tanh_f1(dg * xp0);
        let (mut s0, mut fa0) = adaa1_step(a0, xp0, fp0, dg, dcomp, kf, tiny);
        let (mut s1, mut fa1) = adaa1_step(a1, a0, fa0, dg, dcomp, kf, tiny);
        let (mut s2, mut fa2) = adaa1_step(a2, a1, fa1, dg, dcomp, kf, tiny);
        let (mut s3, _) = adaa1_step(a3, a2, fa2, dg, dcomp, kf, tiny);
        os.xp = a3;
        o0 = a0 + mix * (s0 - a0);
        o1 = a1 + mix * (s1 - a1);
        o2 = a2 + mix * (s2 - a2);
        o3 = a3 + mix * (s3 - a3);
    } else {
        os.xp = a3;
        os.primed = false;
    }
    let mut d0 = os.dn2.decimate(o0, o1);
    let mut d1 = os.dn2.decimate(o2, o3);
    os.dn1.decimate(d0, d1)
}
}


// =========================================================================
// Envelopes, LFOs, and Mod Matrix helpers
// =========================================================================

#[derive(Clone, Copy, Debug)]
pub struct WtEnv {
    pub state: i64,
    pub level: f64,
    pub s: f64,
    pub ca: f64,
    pub cd: f64,
    pub cr: f64,
}
impl Default for WtEnv {
    fn default() -> Self {
        Self {
            state: 1,
            level: 0.0,
            s: 0.8,
            ca: 0.01,
            cd: 0.001,
            cr: 0.001,
        }
    }
}


impl WtEnv {
    pub(crate) fn new(e: EnvPatch) -> WtEnv {
    let mut a = (0.0008f64).max(e.a);
    let mut d = (0.002f64).max(e.d / 4.5f64);
    let mut r = (0.002f64).max(e.r / 4.5f64);
    WtEnv {
        state: 1,
        level: 0.0,
        s: (e.s).clamp(0.0f64, 1.0f64),
        ca: 1.0 - (-1.0f64 / (a * crate::RATE)).exp(),
        cd: 1.0 - (-1.0f64 / (d * crate::RATE)).exp(),
        cr: 1.0 - (-1.0f64 / (r * crate::RATE)).exp(), ..Default::default() }
}
}


impl WtEnv {
    #[inline]
    pub(crate) fn release(&mut self) {
        let mut e = self;
    if e.state != 0 && e.state != 4 { e.state = 4 };
}
}


impl WtEnv {
    #[inline]
    pub(crate) fn tick(&mut self) -> f64 {
        let mut e = self;
    if e.state == 1 {
        e.level += (1.45 - e.level) * e.ca;
        if e.level >= 1.0 { e.level = 1.0; e.state = 2 };
    } else if e.state == 2 {
        e.level += (e.s - e.level) * e.cd;
        if (e.level - e.s).abs() < 0.0005 { e.level = e.s; e.state = 3 };
    } else if e.state == 3 {
        e.level = e.s;
    } else if e.state == 4 {
        e.level -= e.level * e.cr;
        if e.level < 1.0e-4 { e.level = 0.0; e.state = 0 };
    }
    e.level
}
}


impl WtEnv {
    pub(crate) fn advance_block(&mut self, n: u64) -> f64 {
        let mut e = self;
    if e.state == 0 { return 0.0 }
    if e.state == 3 { e.level = e.s; return e.s };
    for _ in 0..n { let _ = e.tick(); }
    e.level
}
}


pub(crate) fn lfo_div_factor(div: i64) -> f64 {
    let mut f: [f64; 11] = [0.25, 0.5, 1.0, 0.6666666666666666, 1.5, 2.0, 1.3333333333333333, 3.0, 4.0, 6.0, 8.0];
    let mut i = (div).clamp(0i64, 10i64) as u64;
    f[(i) as usize]
}


#[derive(Clone, Copy, Debug)]
pub struct WtLfo {
    pub phase: f64,
    pub hold: f64,
    pub elapsed: u64,
}
impl Default for WtLfo {
    fn default() -> Self {
        Self {
            phase: 0.0,
            hold: 0.0,
            elapsed: 0,
        }
    }
}


impl WtLfo {
    pub(crate) fn value(&self, lp: LfoPatch) -> f64 {
        let mut l = self;
    let mut p = l.phase + lp.phase;
    p -= (p).floor();
    let mut raw = if lp.shape == LFO_SINE {
        (crate::TAU * p).sin()
    } else if lp.shape == LFO_TRI {
        1.0 - 4.0 * (p - 0.5).abs()
    } else if lp.shape == LFO_SAW {
        1.0 - 2.0 * p
    } else if lp.shape == LFO_SQR {
        if p < 0.5 { 1.0 } else { -1.0 }
    } else {
        l.hold
    };
    let mut rise = if lp.rise <= 0.0 { 1.0 } else { (1.0f64).min(l.elapsed as f64 / (lp.rise * crate::RATE)) };
    raw * rise
}
}


impl WtLfo {
    pub(crate) fn advance(&mut self, lp: LfoPatch, bpm: f64, n: u64, rng: &mut Rng) {
        let mut l = self;
    l.elapsed += n;
    let mut hz = if lp.sync { (bpm / 60.0) * lfo_div_factor(lp.sync_div) } else { lp.rate };
    let mut d = hz * n as f64 * crate::INV_RATE;
    if lp.oneshot {
        l.phase = (1.0f64 - 1.0e-9).min(l.phase + d);
        return
    }
    l.phase += d;
    if l.phase >= 1.0 {
        l.phase -= (l.phase).floor();
        l.hold = rng.noise();
    }
}
}


pub(crate) fn source_bipolar(src: i64) -> bool {
    src == SRC_LFO1 || src == SRC_LFO2 || src == SRC_NOTE
}


pub(crate) fn route_bipolar(src: i64, pol: i64) -> bool {
    if pol == POL_UNI { false } else if pol == POL_BI { true } else { source_bipolar(src) }
}


pub(crate) fn polarize(x: f64, src: i64, pol: i64) -> f64 {
    let mut bi = route_bipolar(src, pol);
    if bi == source_bipolar(src) { x } else if bi { x * 2.0 - 1.0 } else { (x + 1.0) * 0.5 }
}


pub(crate) fn route_curve(x: f64, c: f64, bipolar: bool) -> f64 {
    if c.abs() < 1.0e-3 { return x }
    let mut k = (c).clamp(-1.0f64, 1.0f64) * 6.0;
    let mut f = (1.0f64).min(if bipolar { x.abs() } else { (0.0f64).max(x) });
    let mut y = ((k * f).exp() - 1.0) / ((k).exp() - 1.0);
    if bipolar && x < 0.0 { -y } else { y }
}


// =========================================================================
// Oscillator State & Warp Renderer
// =========================================================================

#[derive(Clone, Copy, Debug)]
pub struct OscState {
    pub phases: [f64; 16],
    pub p_incs: [f64; 16],
    pub p_gl: [f64; 16],
    pub p_gr: [f64; 16],
    pub pos_sm: f64,
    pub p_ft: f64,
    pub p_off0: u64,
    pub p_uni: u64,
    pub p_warp: i64,
    pub p_warp_w: f64,
    pub p_wf: f64,
    pub have_prev: bool,
    pub mph: f64,
    pub p_cinc: f64,
    pub p_mod_ft: f64,
    pub p_mod_off0: u64,
}
impl Default for OscState {
    fn default() -> Self {
        Self {
            phases: [0.0; 16],
            p_incs: [0.0; 16],
            p_gl: [0.0; 16],
            p_gr: [0.0; 16],
            pos_sm: -1.0,
            p_ft: 0.0,
            p_off0: 999999999,
            p_uni: 0,
            p_warp: 0,
            p_warp_w: 0.0,
            p_wf: 1.0,
            have_prev: false,
            mph: 0.0,
            p_cinc: -1.0,
            p_mod_ft: 0.0,
            p_mod_off0: 999999999,
        }
    }
}


#[derive(Clone, Copy, Debug)]
pub struct OscChunk {
    pub audible: bool,
    pub mod_ok: bool,
    pub uni: u64,
    pub off0: u64,
    pub off1: u64,
    pub off0b: u64,
    pub off1b: u64,
    pub mip_blend: f64,
    pub ft: f64,
    pub cinc: f64,
    pub warp: i64,
    pub warp_w: f64,
    pub wf: f64,
    pub incs: [f64; 16],
    pub gl: [f64; 16],
    pub gr: [f64; 16],
}
impl Default for OscChunk {
    fn default() -> Self {
        Self {
            audible: false,
            mod_ok: false,
            uni: 1,
            off0: 0,
            off1: 0,
            off0b: 0,
            off1b: 0,
            mip_blend: 0.0,
            ft: 0.0,
            cinc: 0.0,
            warp: 0,
            warp_w: 0.0,
            wf: 1.0,
            incs: [0.0; 16],
            gl: [0.0; 16],
            gr: [0.0; 16],
        }
    }
}


#[inline]
pub(crate) fn wrap_wt_phase(ph: f64) -> f64 {
    if !(ph).is_finite() { return 0.0 }
    if ph >= 0.0 && ph < 2048.0 { return ph }
    let mut r = ph - (ph / 2048.0f64).floor() * 2048.0;
    if r >= 2048.0 { 0.0 } else { r }
}


pub(crate) fn setup_osc_chunk(o: &mut OscState, op: OscPatch, other: OscPatch, pitch: f64, m_pitch: f64, m_pan: f64, pos_mod: f64, lvl_mod: f64, det_mod: f64, spr_mod: f64, pan_mod: f64, blend_mod: f64, warp_mod: f64, n: u64, want_mod: bool, layout: WtLayout) -> OscChunk {
    let mut c = OscChunk { ..Default::default() };
    if !op.on { return c }
    let mut base_pitch = pitch + op.oct as f64 * 12.0 + op.semi as f64 + op.fine / 100.0 + m_pitch * 12.0;
    let mut freq = 440.0 * ((base_pitch - 69.0f64) / 12.0f64).exp2();
    if !(freq > 0.0 && freq <= crate::RATE * 0.45) { return c }

    let mut lvl_lin = (op.level + lvl_mod).clamp(0.0f64, 1.2f64);
    let mut level = lvl_lin * lvl_lin;
    let mut audible = level >= 1.0e-5;
    if !audible && !want_mod { return c }

    let mut mode = op.warp;
    let mut amt = (op.warp_amt + warp_mod).clamp(0.0f64, 1.0f64);
    let mut w: f64 = 0.0;
    let mut wf: f64 = 1.0;
    let mut cps = freq * crate::INV_RATE;

    if mode == WARP_SYNC || mode == WARP_SYNCWIN {
        w = ((amt * 4.0f64).exp2()).min((1.0f64).max(SYNC_MAX_CPS / cps));
        wf = if mode == WARP_SYNC { w * SYNC_HEADROOM } else { w };
    } else if mode == WARP_BEND || mode == WARP_ASYM {
        w = ((amt - 0.5f64) * 6.0f64).exp2();
        wf = if w > 1.0 { w } else { 1.0 / w };
    } else if mode == WARP_PWM {
        w = 1.0 - 0.9 * amt;
        wf = 1.0 / w;
    } else if mode == WARP_MIRROR {
        w = 0.5 + 0.4 * amt;
        wf = 1.0 / (1.0 - w);
    } else if mode == WARP_QUANT {
        w = (1.0f64 + 7.0f64 * (1.0f64 - amt)).exp2();
    } else if mode == WARP_FM || mode == WARP_AM || mode == WARP_RM {
        if !other.on {
            mode = WARP_OFF;
        } else if mode == WARP_FM {
            w = amt * amt * FM_MAX_CYCLES;
            let mut semis = (other.oct - op.oct) as f64 * 12.0 + (other.semi - op.semi) as f64 + (other.fine - op.fine) / 100.0;
            wf = 1.0 + crate::TAU * w * (semis / 12.0f64).exp2();
        } else {
            w = amt;
            wf = 1.0 + (1.0f64).min(amt * 4.0f64);
        }
    } else {
        mode = WARP_OFF;
    }
    if !(wf <= WARP_MIP_MAX) { wf = WARP_MIP_MAX };
    let mut wf_mip = if o.have_prev && o.p_warp == mode { (wf).max(o.p_wf) } else { wf };

    let mut uni = (op.unison).clamp(1i64, MAX_UNI as i64) as u64;
    let mut det = (op.detune + det_mod).clamp(0.0f64, 1.0f64);
    let mut spr = (op.spread + spr_mod).clamp(0.0f64, 1.0f64);
    let mut blend = (op.blend + blend_mod).clamp(0.0f64, 1.0f64);
    let mut base_pan = (op.pan + pan_mod * 2.0f64 + m_pan).clamp(-1.0f64, 1.0f64);

    let mut pos = (op.pos + pos_mod).clamp(0.0f64, 1.0f64);
    let mut pos_tau_sr = 128.0 / 0.4307829160924542;
    if o.pos_sm < 0.0 { o.pos_sm = pos };
    o.pos_sm += (pos - o.pos_sm) * (1.0 - (-(n as f64) / pos_tau_sr).exp());

    let mut pos_f = o.pos_sm * (WT_FRAMES - 1) as f64;
    let mut f0 = (WT_FRAMES - 1).min((pos_f).floor() as u64);
    let mut f1 = (WT_FRAMES - 1).min(f0 + 1);
    let mut ft = pos_f - f0 as f64;

    let mut max_ratio = (det * 50.0f64 / 1200.0f64).exp2();
    let (mut mip, mut fine_mip, mut mip_blend) = select_mip(cps * max_ratio * wf_mip, WT_MIPS);

    c.off0 = layout.offset(f0, mip);
    c.off1 = layout.offset(f1, mip);
    c.off0b = layout.offset(f0, fine_mip);
    c.off1b = layout.offset(f1, fine_mip);
    c.mip_blend = mip_blend;
    c.ft = ft;
    c.uni = uni;
    c.warp = mode;
    c.warp_w = w;
    c.wf = wf;
    c.cinc = cps * 2048.0;
    c.audible = audible;
    c.mod_ok = true;

    let mut sum_w2: f64 = 0.0;
    let mut wl: [f64; 16] = [0.0; 16];
    let mut wr: [f64; 16] = [0.0; 16];
    let mut is_even = (uni & 1) == 0;
    let mut sprd_c = if is_even && uni > 2 { 1.0 / (uni - 1) as f64 } else { 0.0 };
    for u in 0..uni {
        let mut sprd = if uni > 1 { u as f64 / (uni - 1) as f64 * 2.0 - 1.0 } else { 0.0 };
        let mut ratio = (sprd * det * 50.0f64 / 1200.0f64).exp2();
        c.incs[(u) as usize] = cps * ratio * 2048.0;
        // Preserve the central voice (odd) or central pair (even) at unity weight even at blend == 0.
        let mut outer = if uni <= 2 {
            0.0
        } else if is_even {
            (0.0f64).max((sprd.abs() - sprd_c) / (1.0f64 - sprd_c))
        } else {
            sprd.abs()
        };
        let mut weight = 1.0 - (1.0 - blend) * outer;
        sum_w2 += weight * weight;
        let mut pan = (sprd * spr + base_pan).clamp(-1.0f64, 1.0f64);
        let mut ang = (pan + 1.0) * crate::PI * 0.25;
        wl[(u) as usize] = (ang).cos() * weight;
        wr[(u) as usize] = (ang).sin() * weight;
    }
    let mut gain = (level * 0.32) / (if sum_w2 > 0.0f64 { sum_w2 } else { 1.0f64 }).sqrt();
    for u in 0..uni {
        c.gl[(u) as usize] = wl[(u) as usize] * gain;
        c.gr[(u) as usize] = wr[(u) as usize] * gain;
    }
    c
}


#[inline]
pub(crate) fn read_osc_sample(data: &[f32], c: OscChunk, ph: f64, ft_n: f64) -> f64 {
    let mut sc0 = read_hermite_wt(data, c.off0, ph);
    let mut sc1 = read_hermite_wt(data, c.off1, ph);
    let mut s = sc0 + ft_n * (sc1 - sc0);
    if c.mip_blend >= 0.001 {
        let mut sf0 = read_hermite_wt(data, c.off0b, ph);
        let mut sf1 = read_hermite_wt(data, c.off1b, ph);
        let mut sf = sf0 + ft_n * (sf1 - sf0);
        s += c.mip_blend * (sf - s);
    }
    s
}


pub(crate) fn render_mod_signal(o: &mut OscState, c: OscChunk, data: &[f32], out: &mut [f64], n: u64) {
    let mut inv_n = 1.0 / n as f64;
    let mut ft1 = c.ft;
    let mut ft0 = if o.p_mod_off0 == c.off0 { o.p_mod_ft } else { ft1 };
    let mut d_ft = (ft1 - ft0) * inv_n;
    let mut inc1 = if (c.cinc).is_finite() && c.cinc >= 0.0 && c.cinc < 2048.0 { c.cinc } else { 0.0 };
    let mut inc0 = if o.p_cinc > 0.0 && o.p_cinc < 2048.0 { o.p_cinc } else { inc1 };
    let mut d_inc = (inc1 - inc0) * inv_n;
    let mut ph = wrap_wt_phase(o.mph);
    for i in 0..n {
        out[(i) as usize] = read_osc_sample(data, c, ph, ft0 + d_ft * i as f64);
        ph += inc0 + d_inc * i as f64;
        if ph >= 2048.0 { ph -= 2048.0 };
    }
    o.mph = wrap_wt_phase(ph);
    o.p_cinc = inc1;
    o.p_mod_ft = ft1;
    o.p_mod_off0 = c.off0;
}


pub(crate) fn render_osc_chunk(o: &mut OscState, c: OscChunk, data: &[f32], mod_buf: &[f64], has_mod: bool, out_l: &mut [f64], out_r: &mut [f64], n: u64) {
    let mut inv_n = 1.0 / n as f64;
    let mut inv_sz = 1.0 / 2048.0;
    let mut rp = o.have_prev && o.p_uni == c.uni;
    let mut ft1 = c.ft;
    let mut ft0 = if rp && o.p_off0 == c.off0 { o.p_ft } else { ft1 };
    let mut d_ft = (ft1 - ft0) * inv_n;
    let mut mode = c.warp;
    let mut w1 = c.warp_w;
    let mut w0 = if rp && o.p_warp == mode { o.p_warp_w } else { w1 };
    let mut d_w = (w1 - w0) * inv_n;

    for u in 0..c.uni {
        let mut ph = wrap_wt_phase(o.phases[(u) as usize]);
        let mut inc1 = if (c.incs[(u) as usize]).is_finite() && c.incs[(u) as usize] >= 0.0 && c.incs[(u) as usize] < 2048.0 { c.incs[(u) as usize] } else { 0.0 };
        let mut inc0 = if rp && o.p_incs[(u) as usize] >= 0.0 && o.p_incs[(u) as usize] < 2048.0 { o.p_incs[(u) as usize] } else { inc1 };
        let mut d_inc = (inc1 - inc0) * inv_n;
        let mut gl1 = c.gl[(u) as usize];
        let mut gr1 = c.gr[(u) as usize];
        let mut gl0 = if rp { o.p_gl[(u) as usize] } else { gl1 };
        let mut gr0 = if rp { o.p_gr[(u) as usize] } else { gr1 };
        let mut d_gl = (gl1 - gl0) * inv_n;
        let mut d_gr = (gr1 - gr0) * inv_n;

        if mode == WARP_OFF {
            for i in 0..n {
                let mut fi = i as f64;
                let mut s = read_osc_sample(data, c, ph, ft0 + d_ft * fi);
                out_l[(i) as usize] += s * (gl0 + d_gl * fi);
                out_r[(i) as usize] += s * (gr0 + d_gr * fi);
                ph += inc0 + d_inc * fi;
                if ph >= 2048.0 { ph -= 2048.0 };
            }
        } else {
            for i in 0..n {
                let mut fi = i as f64;
                let mut w = w0 + d_w * fi;
                let mut inc = inc0 + d_inc * fi;
                let mut pn = ph * inv_sz;
                let mut q = pn;
                let mut amp: f64 = 1.0;
                let mut edge: f64 = 0.0;
                let mut xq: f64 = 0.0;
                let mut mv = if has_mod { mod_buf[(i) as usize] } else { 0.0 };

                if mode == WARP_SYNC {
                    q = pn * w;
                    let mut h = (0.25f64).min(SYNC_FADE * 0.5f64 * inc * inv_sz);
                    if pn > 1.0 - h {
                        xq = q - w;
                        edge = 0.5 - 0.5 * (crate::PI * (pn - 1.0f64 + h) / (2.0f64 * h)).cos();
                    } else if pn < h {
                        xq = q + w;
                        edge = 0.5 + 0.5 * (crate::PI * (pn + h) / (2.0f64 * h)).cos();
                    }
                } else if mode == WARP_SYNCWIN {
                    q = pn * w;
                    amp = SYNCWIN_GAIN * (0.5 - 0.5 * (crate::TAU * pn).cos());
                } else if mode == WARP_BEND {
                    if pn < 0.5 {
                        let mut x = 2.0 * pn;
                        q = (0.5 * x) / (x + w * (1.0 - x));
                    } else {
                        let mut x = 2.0 - 2.0 * pn;
                        q = 1.0 - (0.5 * x) / (x + w * (1.0 - x));
                    }
                } else if mode == WARP_ASYM {
                    q = pn / (pn + w * (1.0 - pn));
                } else if mode == WARP_PWM {
                    if w < 1.0 - 1.0e-9 {
                        let mut h = (1.5f64 * inc * inv_sz).min(0.5 * (w).min(1.0f64 - w));
                        if h <= 1.0e-12 {
                            q = if pn < w { pn / w } else { 1.0 };
                        } else {
                            let mut inv4hw = 1.0 / (4.0 * h * w);
                            if pn < h {
                                let mut t = pn + h;
                                q = t * t * inv4hw;
                            } else if pn <= w - h {
                                q = pn / w;
                            } else if pn < w + h {
                                let mut t = (w + h) - pn;
                                q = 1.0 - t * t * inv4hw;
                            } else if pn <= 1.0 - h {
                                q = 1.0;
                            } else {
                                let mut t = pn - (1.0 - h);
                                q = t * t * inv4hw;
                            }
                        }
                    }
                } else if mode == WARP_MIRROR {
                    let mut h = (1.5f64 * inc * inv_sz).min(0.5 * (w).min(1.0f64 - w));
                    if h <= 1.0e-12 {
                        q = if pn < w { pn / w } else { (1.0 - pn) / (1.0 - w) };
                    } else {
                        let mut s1 = 1.0 / w;
                        let mut s2 = -1.0 / (1.0 - w);
                        let mut inv4h = 0.25 / h;
                        if pn < h || pn > 1.0 - h {
                            let mut t = if pn > 1.0 - h { pn - (1.0 - h) } else { pn + h };
                            q = -h * s2 + (s2 + (s1 - s2) * t * inv4h) * t;
                        } else if pn <= w - h {
                            q = pn * s1;
                        } else if pn < w + h {
                            let mut t = pn - (w - h);
                            q = (w - h) * s1 + (s1 + (s2 - s1) * t * inv4h) * t;
                        } else {
                            q = (1.0 - pn) * (-s2);
                        }
                    }
                } else if mode == WARP_QUANT {
                    q = (pn * w).floor() / w;
                } else if mode == WARP_FM {
                    q = pn + w * mv;
                } else if mode == WARP_AM {
                    amp = 1.0 - 0.5 * w + 0.5 * w * mv;
                } else {
                    amp = 1.0 - w + w * mv;
                }

                let mut rph = (q - (q).floor()) * 2048.0;
                let mut ft_n = ft0 + d_ft * fi;
                let mut s = read_osc_sample(data, c, rph, ft_n);
                if edge > 0.0 {
                    let mut xrph = (xq - (xq).floor()) * 2048.0;
                    let mut sx = read_osc_sample(data, c, xrph, ft_n);
                    s += (sx - s) * edge;
                }
                s *= amp;
                out_l[(i) as usize] += s * (gl0 + d_gl * fi);
                out_r[(i) as usize] += s * (gr0 + d_gr * fi);
                ph += inc;
                if ph >= 2048.0 { ph -= 2048.0 };
            }
        }
        o.phases[(u) as usize] = wrap_wt_phase(ph);
        o.p_incs[(u) as usize] = inc1;
        o.p_gl[(u) as usize] = gl1;
        o.p_gr[(u) as usize] = gr1;
    }
    o.p_ft = ft1;
    o.p_off0 = c.off0;
    o.p_uni = c.uni;
    o.p_warp = mode;
    o.p_warp_w = w1;
    o.p_wf = c.wf;
    o.have_prev = true;
}


// =========================================================================
// Dual Per-Voice Filter (SVF / LP24-B3 / Comb / Vowel + DriveOs2)
// =========================================================================

#[derive(Clone, Debug, Default)]
pub struct WtFilter {
    pub svf: [f64; 8],
    pub fmt: [f64; 12],
    pub comb_l: Vec<f32>,
    pub comb_r: Vec<f32>,
    pub comb_w: u64,
    pub os_l: DriveOs4,
    pub os_r: DriveOs4,
    pub cut_log_sm: f64,
    pub cut_sm: f64,
    pub cut_prev: f64,
    pub k1_prev: f64,
    pub k2_prev: f64,
    pub comb_len_prev: f64,
    pub fmt_f_prev: [f64; 3],
    pub fmt_k_prev: f64,
    pub drive_mix: f64,
    pub drive_prev: f64,
}


impl WtFilter {
    pub(crate) fn new(need_comb: bool) -> WtFilter {
    let mut cap: u64 = if need_comb { COMB_CAP } else { 4 };
    WtFilter {
        comb_l: vec_filled::<f32>(cap, 0.0),
        comb_r: vec_filled::<f32>(cap, 0.0), ..Default::default() }
}
}


#[inline]
pub(crate) fn read_hermite_comb(buf: &[f32], rd: f64) -> f64 {
    let mut ib = (rd).floor() as i64;
    let mut f = rd - ib as f64;
    let mut idx = (((ib % 4096) + 4096) % 4096) as u64;
    let mut im1 = (idx + COMB_CAP - 1) & COMB_MASK;
    let mut i1 = (idx + 1) & COMB_MASK;
    let mut i2 = (idx + 2) & COMB_MASK;
    let mut ym1 = buf[(im1) as usize] as f64;
    let mut y0 = buf[(idx) as usize] as f64;
    let mut y1 = buf[(i1) as usize] as f64;
    let mut y2 = buf[(i2) as usize] as f64;
    let mut c1 = 0.5 * (y1 - ym1);
    let mut c2 = ym1 - 2.5 * y0 + 2.0 * y1 - 0.5 * y2;
    let mut c3 = 0.5 * (y2 - ym1) + 1.5 * (y0 - y1);
    ((c3 * f + c2) * f + c1) * f + y0
}


impl WtFilter {
    pub(crate) fn process_chunk(&mut self, fp: FilterPatch, note_midi: f64, e2: f64, m_cut: f64, res_mod: f64, drive_mod: f64, env_mod: f64, key_mod: f64, force_engage_os: bool, in_l: &[f64], in_r: &[f64], out_l: &mut [f64], out_r: &mut [f64], n: u64) {
        let mut flt = self;
    let mut drive1 = (fp.drive + drive_mod).clamp(0.0f64, 1.0f64);
    let mut drive0 = if flt.drive_prev >= 0.0 { flt.drive_prev } else { drive1 };
    let mut mix1 = (drive1 / 0.1f64).clamp(0.0f64, 1.0f64);
    let mut mix0 = if flt.drive_prev >= 0.0 { flt.drive_mix } else { mix1 };
    let mut sat_on = mix0 > 0.0 || mix1 > 0.0;
    let mut engage = sat_on || force_engage_os;
    let mut dg0 = 1.0 + drive0 * 7.0;
    let mut dg1 = 1.0 + drive1 * 7.0;
    let mut dcomp0 = 1.0 / (dg0).powf(0.55f64);
    let mut dcomp1 = 1.0 / (dg1).powf(0.55f64);
    let mut inv_n = 1.0 / n as f64;

    for i in 0..n {
        let mut frac = (i + 1) as f64 * inv_n;
        let mut m = mix0 + (mix1 - mix0) * frac;
        let mut dg = dg0 + (dg1 - dg0) * frac;
        let mut dcomp = dcomp0 + (dcomp1 - dcomp0) * frac;
        out_l[(i) as usize] = flt.os_l.run(in_l[(i) as usize], engage, sat_on, m, dg, dcomp);
        out_r[(i) as usize] = flt.os_r.run(in_r[(i) as usize], engage, sat_on, m, dg, dcomp);
    }
    flt.drive_mix = mix1;
    flt.drive_prev = drive1;

    let mut env_amt = (fp.env + env_mod * 2.0f64).clamp(-1.0f64, 1.0f64);
    let mut key_amt = (fp.key + key_mod).clamp(0.0f64, 1.0f64);
    let mut exp_oct = env_amt * 4.0 * e2 + (key_amt * (note_midi - 60.0)) / 12.0 + m_cut * 5.0;
    let mut fc_raw = fp.cutoff * (exp_oct).exp2();
    let mut fc = (if (fc_raw).is_finite() { fc_raw } else { 20.0f64 }).clamp(20.0f64, crate::RATE * 0.45f64);
    let mut fc_log = (fc).log2();
    let mut cut_tau_sr = 128.0 / crate::LN2;
    if flt.cut_log_sm < 0.0 { flt.cut_log_sm = fc_log };
    flt.cut_log_sm += (fc_log - flt.cut_log_sm) * (1.0 - (-(n as f64) / cut_tau_sr).exp());
    let mut cut_target = ((flt.cut_log_sm).exp2()).clamp(20.0f64, crate::RATE * 0.45f64);
    flt.cut_sm = cut_target;

    let mut res = (fp.res + res_mod).clamp(0.0f64, 0.999f64);
    let mut ftype = fp.ftype;

    if ftype <= FLT_NOTCH {
        let mut two_pole = ftype == FLT_LP24;
        let mut k11: f64 = 2.0 - 1.93 * res;
        let mut k21: f64 = k11;
        if two_pole {
            // Finding B3: resonance in stage 1 alone, stage 2 critically damped
            let mut r2 = res * res;
            let mut res_t = res + 0.0035 * r2 * r2;
            let mut kk = 2.0 - 1.93 * res_t;
            k11 = (0.002f64).max(0.5f64 * kk * kk);
            k21 = 2.0;
        }
        let mut k10 = if flt.k1_prev > 0.0 { flt.k1_prev } else { k11 };
        let mut k20 = if flt.k2_prev > 0.0 { flt.k2_prev } else { k21 };
        let mut log_c1 = (cut_target).log2();
        let mut log_c0 = if flt.cut_prev > 0.0 { (flt.cut_prev).log2() } else { log_c1 };

        let mut at: u64 = 0;
        while at < n {
            let mut m = (8u64).min(n - at);
            let mut frac = (at + m) as f64 * inv_n;
            let mut cut = ((log_c0 + (log_c1 - log_c0) * frac).exp2()).clamp(20.0f64, crate::RATE * 0.45f64);
            let mut k1 = k10 + (k11 - k10) * frac;
            let mut k2 = k20 + (k21 - k20) * frac;
            let mut gc = (crate::PI * cut * crate::INV_RATE).tan();
            let mut a1 = 1.0 / (1.0 + gc * (gc + k1));
            let mut a2 = gc * a1;
            let mut a3 = gc * a2;
            let mut b1 = 1.0 / (1.0 + gc * (gc + k2));
            let mut b2 = gc * b1;
            let mut b3 = gc * b2;

            // Stage 1 L & R
            let mut ic1_l = flt.svf[(0) as usize];
            let mut ic2_l = flt.svf[(1) as usize];
            let mut ic1_r = flt.svf[(2) as usize];
            let mut ic2_r = flt.svf[(3) as usize];
            for i in at..at + m {
                let mut xl = out_l[(i) as usize];
                let mut v3l = xl - ic2_l;
                let mut v1l = a1 * ic1_l + a2 * v3l;
                let mut v2l = ic2_l + a2 * ic1_l + a3 * v3l;
                ic1_l = 2.0 * v1l - ic1_l;
                ic2_l = 2.0 * v2l - ic2_l;

                let mut xr = out_r[(i) as usize];
                let mut v3r = xr - ic2_r;
                let mut v1r = a1 * ic1_r + a2 * v3r;
                let mut v2r = ic2_r + a2 * ic1_r + a3 * v3r;
                ic1_r = 2.0 * v1r - ic1_r;
                ic2_r = 2.0 * v2r - ic2_r;

                if ftype == FLT_LP12 || ftype == FLT_LP24 {
                    out_l[(i) as usize] = v2l;
                    out_r[(i) as usize] = v2r;
                } else if ftype == FLT_BP12 {
                    out_l[(i) as usize] = k1 * v1l;
                    out_r[(i) as usize] = k1 * v1r;
                } else if ftype == FLT_HP12 {
                    out_l[(i) as usize] = xl - k1 * v1l - v2l;
                    out_r[(i) as usize] = xr - k1 * v1r - v2r;
                } else {
                    out_l[(i) as usize] = xl - k1 * v1l;
                    out_r[(i) as usize] = xr - k1 * v1r;
                }
            }
            flt.svf[(0) as usize] = crate::flush_denormal(ic1_l);
            flt.svf[(1) as usize] = crate::flush_denormal(ic2_l);
            flt.svf[(2) as usize] = crate::flush_denormal(ic1_r);
            flt.svf[(3) as usize] = crate::flush_denormal(ic2_r);

            if two_pole {
                let mut j1_l = flt.svf[(4) as usize];
                let mut j2_l = flt.svf[(5) as usize];
                let mut j1_r = flt.svf[(6) as usize];
                let mut j2_r = flt.svf[(7) as usize];
                for i in at..at + m {
                    let mut xl = out_l[(i) as usize];
                    let mut v3l = xl - j2_l;
                    let mut v1l = b1 * j1_l + b2 * v3l;
                    let mut v2l = j2_l + b2 * j1_l + b3 * v3l;
                    j1_l = 2.0 * v1l - j1_l;
                    j2_l = 2.0 * v2l - j2_l;
                    out_l[(i) as usize] = v2l;

                    let mut xr = out_r[(i) as usize];
                    let mut v3r = xr - j2_r;
                    let mut v1r = b1 * j1_r + b2 * v3r;
                    let mut v2r = j2_r + b2 * j1_r + b3 * v3r;
                    j1_r = 2.0 * v1r - j1_r;
                    j2_r = 2.0 * v2r - j2_r;
                    out_r[(i) as usize] = v2r;
                }
                flt.svf[(4) as usize] = crate::flush_denormal(j1_l);
                flt.svf[(5) as usize] = crate::flush_denormal(j2_l);
                flt.svf[(6) as usize] = crate::flush_denormal(j1_r);
                flt.svf[(7) as usize] = crate::flush_denormal(j2_r);
            }
            at += m;
        }
        flt.cut_prev = cut_target;
        flt.k1_prev = k11;
        flt.k2_prev = k21;
    } else if ftype == FLT_COMB {
        if (flt.comb_l.len() as u64) < COMB_CAP { return }
        let mut max_len = (COMB_CAP - 3) as f64;
        let mut len1 = (crate::RATE / cut_target).clamp(2.0f64, max_len);
        let mut len0 = if flt.comb_len_prev > 0.0 { (flt.comb_len_prev).clamp(2.0f64, max_len) } else { len1 };
        let mut d_len = (len1 - len0) * inv_n;
        let mut fb = res * 0.97;
        let mut g0 = 1.0 - fb;
        let mut w = flt.comb_w & COMB_MASK;
        for i in 0..n {
            let mut len = (len0 + d_len * (i + 1) as f64).clamp(2.0f64, max_len);
            let mut rd = w as f64 - len;
            let mut dl = read_hermite_comb(&flt.comb_l, rd);
            let mut dr = read_hermite_comb(&flt.comb_r, rd);
            let mut yl = crate::flush_denormal(g0 * out_l[(i) as usize] + fb * dl);
            let mut yr = crate::flush_denormal(g0 * out_r[(i) as usize] + fb * dr);
            flt.comb_l[(w) as usize] = yl as f32;
            flt.comb_r[(w) as usize] = yr as f32;
            out_l[(i) as usize] = yl;
            out_r[(i) as usize] = yr;
            w = (w + 1) & COMB_MASK;
        }
        flt.comb_w = w;
        flt.comb_len_prev = len1;
    } else {
        // VOWEL: 3 parallel Cytomic TPT ZDF-SVF bandpass formants morphing A-E-I-O-U
        let mut vf0: [f64; 5] = [730.0, 530.0, 390.0, 570.0, 440.0];
        let mut vf1: [f64; 5] = [1090.0, 1840.0, 1990.0, 840.0, 1020.0];
        let mut vf2: [f64; 5] = [2440.0, 2480.0, 2550.0, 2410.0, 2240.0];
        let mut norm = ((cut_target / 20.0f64).ln() / (1000.0f64).ln()).clamp(0.0f64, 0.999f64);
        let mut pos = norm * 4.0;
        let mut vi = (3u64).min((pos).floor() as u64);
        let mut fr = pos - vi as f64;
        let mut f_tgt: [f64; 3] = [
            (vf0[(vi) as usize] + (vf0[(vi + 1) as usize] - vf0[(vi) as usize]) * fr).clamp(20.0f64, crate::RATE * 0.45f64),
            (vf1[(vi) as usize] + (vf1[(vi + 1) as usize] - vf1[(vi) as usize]) * fr).clamp(20.0f64, crate::RATE * 0.45f64),
            (vf2[(vi) as usize] + (vf2[(vi + 1) as usize] - vf2[(vi) as usize]) * fr).clamp(20.0f64, crate::RATE * 0.45f64),
        ];
        let mut k1 = 1.0 / (2.0 + res * 22.0);
        let mut k0 = if flt.fmt_k_prev > 0.0 { flt.fmt_k_prev } else { k1 };
        let mut lf1: [f64; 3] = [(f_tgt[(0) as usize]).log2(), (f_tgt[(1) as usize]).log2(), (f_tgt[(2) as usize]).log2()];
        let mut lf0: [f64; 3] = [
            if flt.fmt_f_prev[(0) as usize] > 0.0 { (flt.fmt_f_prev[(0) as usize]).log2() } else { lf1[(0) as usize] },
            if flt.fmt_f_prev[(1) as usize] > 0.0 { (flt.fmt_f_prev[(1) as usize]).log2() } else { lf1[(1) as usize] },
            if flt.fmt_f_prev[(2) as usize] > 0.0 { (flt.fmt_f_prev[(2) as usize]).log2() } else { lf1[(2) as usize] },
        ];

        let mut at: u64 = 0;
        while at < n {
            let mut m = (8u64).min(n - at);
            let mut frac = (at + m) as f64 * inv_n;
            let mut k = k0 + (k1 - k0) * frac;
            let mut a1: [f64; 3] = [0.0; 3];
            let mut a2: [f64; 3] = [0.0; 3];
            let mut a3: [f64; 3] = [0.0; 3];
            for j in 0..3u64 {
                let mut f0 = ((lf0[(j) as usize] + (lf1[(j) as usize] - lf0[(j) as usize]) * frac).exp2()).clamp(20.0f64, crate::RATE * 0.45f64);
                let mut g = (crate::PI * f0 * crate::INV_RATE).tan();
                a1[(j) as usize] = 1.0 / (1.0 + g * (g + k));
                a2[(j) as usize] = g * a1[(j) as usize];
                a3[(j) as usize] = g * a2[(j) as usize];
            }
            for ch in 0..2u64 {
                let mut zb = ch * 6;
                let mut i1_0 = flt.fmt[(zb + 0) as usize];
                let mut i2_0 = flt.fmt[(zb + 1) as usize];
                let mut i1_1 = flt.fmt[(zb + 2) as usize];
                let mut i2_1 = flt.fmt[(zb + 3) as usize];
                let mut i1_2 = flt.fmt[(zb + 4) as usize];
                let mut i2_2 = flt.fmt[(zb + 5) as usize];
                for i in at..at + m {
                    let mut x = if ch == 0 { out_l[(i) as usize] } else { out_r[(i) as usize] };
                    let mut v3 = x - i2_0;
                    let mut v1 = a1[(0) as usize] * i1_0 + a2[(0) as usize] * v3;
                    let mut v2 = i2_0 + a2[(0) as usize] * i1_0 + a3[(0) as usize] * v3;
                    i1_0 = 2.0 * v1 - i1_0;
                    i2_0 = 2.0 * v2 - i2_0;
                    let mut acc = 0.04 * x + 1.0 * (k * v1);

                    v3 = x - i2_1;
                    v1 = a1[(1) as usize] * i1_1 + a2[(1) as usize] * v3;
                    v2 = i2_1 + a2[(1) as usize] * i1_1 + a3[(1) as usize] * v3;
                    i1_1 = 2.0 * v1 - i1_1;
                    i2_1 = 2.0 * v2 - i2_1;
                    acc += 0.55 * (k * v1);

                    v3 = x - i2_2;
                    v1 = a1[(2) as usize] * i1_2 + a2[(2) as usize] * v3;
                    v2 = i2_2 + a2[(2) as usize] * i1_2 + a3[(2) as usize] * v3;
                    i1_2 = 2.0 * v1 - i1_2;
                    i2_2 = 2.0 * v2 - i2_2;
                    acc += 0.32 * (k * v1);

                    let mut y = acc * 0.8;
                    if ch == 0 { out_l[(i) as usize] = y } else { out_r[(i) as usize] = y };
                }
                flt.fmt[(zb + 0) as usize] = crate::flush_denormal(i1_0);
                flt.fmt[(zb + 1) as usize] = crate::flush_denormal(i2_0);
                flt.fmt[(zb + 2) as usize] = crate::flush_denormal(i1_1);
                flt.fmt[(zb + 3) as usize] = crate::flush_denormal(i2_1);
                flt.fmt[(zb + 4) as usize] = crate::flush_denormal(i1_2);
                flt.fmt[(zb + 5) as usize] = crate::flush_denormal(i2_2);
            }
            at += m;
        }
        flt.fmt_k_prev = k1;
        flt.fmt_f_prev[(0) as usize] = f_tgt[(0) as usize];
        flt.fmt_f_prev[(1) as usize] = f_tgt[(1) as usize];
        flt.fmt_f_prev[(2) as usize] = f_tgt[(2) as usize];
    }
}
}


// =========================================================================
// Post-Voice FX (Chorus + 3-band EQ + Drive)
// =========================================================================

#[derive(Clone, Debug)]
pub struct StereoChorus {
    pub dl_l: crate::DelayLine,
    pub dl_r: crate::DelayLine,
    pub phase: f64,
}
impl Default for StereoChorus {
    fn default() -> Self {
        Self {
            dl_l: Default::default(),
            dl_r: Default::default(),
            phase: 0.0,
        }
    }
}


impl StereoChorus {
    pub(crate) fn new() -> StereoChorus {
    StereoChorus {
        dl_l: crate::DelayLine::new(2048),
        dl_r: crate::DelayLine::new(2048), ..Default::default() }
}
}


impl StereoChorus {
    pub(crate) fn step(&mut self, l: f64, r: f64, rate: f64, depth: f64, mix: f64) -> (f64, f64) {
        let mut ch = self;
    ch.dl_l.write(l);
    ch.dl_r.write(r);
    ch.phase = crate::wrap_phase(ch.phase + rate * crate::INV_RATE);
    let mut base_ms = 7.5;
    let mut mod_ms = 4.2 * depth;
    let mut s1 = (crate::TAU * ch.phase).sin();
    let mut s2 = (crate::TAU * ch.phase).cos();
    let mut d_l = (base_ms + mod_ms * s1) * 48.0;
    let mut d_r = (base_ms + mod_ms * s2) * 48.0;
    let mut wl = ch.dl_l.read_hermite(d_l);
    let mut wr = ch.dl_r.read_hermite(d_r);
    (l + mix * (wl - l), r + mix * (wr - r))
}
}


pub(crate) fn make_low_shelf(freq_hz: f64, gain_db: f64, q: f64) -> crate::Biquad {
    let mut b = crate::Biquad { ..Default::default() };
    if gain_db.abs() < 1.0e-4 { return b }
    let mut a = (10.0f64).powf(gain_db / 40.0f64);
    let mut w0 = crate::TAU * (freq_hz).clamp(20.0f64, 20000.0f64) * crate::INV_RATE;
    let mut cw = (w0).cos();
    let mut alpha = (w0).sin() / (2.0 * q);
    let mut tsa = 2.0 * (a).sqrt() * alpha;
    let mut a0 = (a + 1.0) + (a - 1.0) * cw + tsa;
    b.b0 = a * ((a + 1.0) - (a - 1.0) * cw + tsa) / a0;
    b.b1 = 2.0 * a * ((a - 1.0) - (a + 1.0) * cw) / a0;
    b.b2 = a * ((a + 1.0) - (a - 1.0) * cw - tsa) / a0;
    b.a1 = -2.0 * ((a - 1.0) + (a + 1.0) * cw) / a0;
    b.a2 = ((a + 1.0) + (a - 1.0) * cw - tsa) / a0;
    b
}


pub(crate) fn make_high_shelf(freq_hz: f64, gain_db: f64, q: f64) -> crate::Biquad {
    let mut b = crate::Biquad { ..Default::default() };
    if gain_db.abs() < 1.0e-4 { return b }
    let mut a = (10.0f64).powf(gain_db / 40.0f64);
    let mut w0 = crate::TAU * (freq_hz).clamp(20.0f64, 20000.0f64) * crate::INV_RATE;
    let mut cw = (w0).cos();
    let mut alpha = (w0).sin() / (2.0 * q);
    let mut tsa = 2.0 * (a).sqrt() * alpha;
    let mut a0 = (a + 1.0) - (a - 1.0) * cw + tsa;
    b.b0 = a * ((a + 1.0) + (a - 1.0) * cw + tsa) / a0;
    b.b1 = -2.0 * a * ((a - 1.0) + (a + 1.0) * cw) / a0;
    b.b2 = a * ((a + 1.0) + (a - 1.0) * cw - tsa) / a0;
    b.a1 = 2.0 * ((a - 1.0) - (a + 1.0) * cw) / a0;
    b.a2 = ((a + 1.0) - (a - 1.0) * cw - tsa) / a0;
    b
}


pub(crate) fn make_peaking(freq_hz: f64, gain_db: f64, q: f64) -> crate::Biquad {
    let mut b = crate::Biquad { ..Default::default() };
    if gain_db.abs() < 1.0e-4 { return b }
    let mut a = (10.0f64).powf(gain_db / 40.0f64);
    let mut w0 = crate::TAU * (freq_hz).clamp(20.0f64, 20000.0f64) * crate::INV_RATE;
    let mut cw = (w0).cos();
    let mut alpha = (w0).sin() / (2.0 * q);
    let mut a0 = 1.0 + alpha / a;
    b.b0 = (1.0 + alpha * a) / a0;
    b.b1 = (-2.0 * cw) / a0;
    b.b2 = (1.0 - alpha * a) / a0;
    b.a1 = (-2.0 * cw) / a0;
    b.a2 = (1.0 - alpha / a) / a0;
    b
}


#[derive(Clone, Copy, Debug)]
pub struct StereoEq3 {
    pub low_l: crate::Biquad,
    pub low_r: crate::Biquad,
    pub mid_l: crate::Biquad,
    pub mid_r: crate::Biquad,
    pub hi_l: crate::Biquad,
    pub hi_r: crate::Biquad,
}
impl Default for StereoEq3 {
    fn default() -> Self {
        Self {
            low_l: crate::Biquad::default(),
            low_r: crate::Biquad::default(),
            mid_l: crate::Biquad::default(),
            mid_r: crate::Biquad::default(),
            hi_l: crate::Biquad::default(),
            hi_r: crate::Biquad::default(),
        }
    }
}


impl StereoEq3 {
    pub(crate) fn new(low_db: f64, mid_db: f64, mfreq: f64, high_db: f64) -> StereoEq3 {
    let mut mf = (mfreq).clamp(80.0f64, 12000.0f64);
    StereoEq3 {
        low_l: make_low_shelf(120.0, low_db, 0.70710678),
        low_r: make_low_shelf(120.0, low_db, 0.70710678),
        mid_l: make_peaking(mf, mid_db, 0.9),
        mid_r: make_peaking(mf, mid_db, 0.9),
        hi_l: make_high_shelf(6000.0, high_db, 0.70710678),
        hi_r: make_high_shelf(6000.0, high_db, 0.70710678), ..Default::default() }
}
}


impl StereoEq3 {
    #[inline]
    pub(crate) fn step(&mut self, l: f64, r: f64) -> (f64, f64) {
        let mut eq = self;
    let mut xl = eq.hi_l.process(eq.mid_l.process(eq.low_l.process(l)));
    let mut xr = eq.hi_r.process(eq.mid_r.process(eq.low_r.process(r)));
    (xl, xr)
}
}


// =========================================================================
// Voice State & Core Renderer
// =========================================================================

#[derive(Clone, Debug)]
pub struct WtVoice {
    pub note_midi: f64,
    pub cur_midi: f64,
    pub vel: f64,
    pub vel_gain: f64,
    pub rand_val: f64,
    pub env1: WtEnv,
    pub env2: WtEnv,
    pub lfo1: WtLfo,
    pub lfo2: WtLfo,
    pub oa: OscState,
    pub ob: OscState,
    pub sub_phase: f64,
    pub sub_inc_prev: f64,
    pub pb: [f64; 7],
    pub f1: WtFilter,
    pub f2: WtFilter,
    pub dcx_l: f64,
    pub dcx_r: f64,
    pub dcy_l: f64,
    pub dcy_r: f64,
    pub amp_sm: f64,
    pub amp_fac_prev: f64,
    pub rng: Rng,
}
impl Default for WtVoice {
    fn default() -> Self {
        Self {
            note_midi: 0.0,
            cur_midi: 0.0,
            vel: 0.0,
            vel_gain: 0.0,
            rand_val: 0.0,
            env1: Default::default(),
            env2: Default::default(),
            lfo1: Default::default(),
            lfo2: Default::default(),
            oa: Default::default(),
            ob: Default::default(),
            sub_phase: 0.0,
            sub_inc_prev: -1.0,
            pb: [0.0; 7],
            f1: Default::default(),
            f2: Default::default(),
            dcx_l: 0.0,
            dcx_r: 0.0,
            dcy_l: 0.0,
            dcy_r: 0.0,
            amp_sm: 0.0,
            amp_fac_prev: -1.0,
            rng: Default::default(),
        }
    }
}


impl WtVoice {
    pub(crate) fn new(target_midi: f64, start_midi: f64, vel: f64, note_gain: f64, seed: u64, p: Patch) -> WtVoice {
    let mut rng = Rng::new(seed);
    let mut oa = OscState { ..Default::default() };
    let mut ob = OscState { ..Default::default() };
    let mut rand_a = !(p.osc_a.warp >= WARP_FM && p.osc_a.unison <= 1);
    let mut rand_b = !(p.osc_b.warp >= WARP_FM && p.osc_b.unison <= 1);
    for i in 0..MAX_UNI {
        oa.phases[(i) as usize] = if rand_a { rng.unit() * 2048.0 } else { 0.0 };
        ob.phases[(i) as usize] = if rand_b { rng.unit() * 2048.0 } else { 0.0 };
    }
    let mut l1 = WtLfo { phase: 0.0, hold: rng.noise(), elapsed: 0, ..Default::default() };
    let mut l2 = WtLfo { phase: 0.0, hold: rng.noise(), elapsed: 0, ..Default::default() };
    let mut rand_val = rng.unit();
    WtVoice {
        note_midi: target_midi,
        cur_midi: start_midi,
        vel,
        vel_gain: note_gain,
        rand_val,
        env1: WtEnv::new(p.env1),
        env2: WtEnv::new(p.env2),
        lfo1: l1,
        lfo2: l2,
        oa,
        ob,
        f1: WtFilter::new(p.filter1.on && p.filter1.ftype == FLT_COMB),
        f2: WtFilter::new(p.filter2.on && p.filter2.ftype == FLT_COMB),
        rng, ..Default::default() }
}
}


pub(crate) fn route_eval(r: ModRoute, l1: f64, l2: f64, e2: f64, vel: f64, note_n: f64, rnd: f64) -> f64 {
    if r.src == SRC_NONE || r.dst == DST_NONE || r.amt == 0.0 { return 0.0 }
    let mut raw = if r.src == SRC_LFO1 { l1 }
        else if r.src == SRC_LFO2 { l2 }
        else if r.src == SRC_MOD_ENV { e2 }
        else if r.src == SRC_VELO { vel }
        else if r.src == SRC_NOTE { note_n }
        else if r.src == SRC_RANDOM { rnd }
        else { 0.0 };
    let mut pol_v = polarize(raw, r.src, r.pol);
    let mut curved = route_curve(pol_v, r.curve, route_bipolar(r.src, r.pol));
    curved * r.amt
}


pub(crate) fn osc_needs_full_frames(p: Patch, dst_pos: i64) -> bool {
    p.mod1.dst == dst_pos || p.mod2.dst == dst_pos || p.mod3.dst == dst_pos || p.mod4.dst == dst_pos
}


pub(crate) fn osc_frame_bounds(op: OscPatch, full: bool) -> (u64, u64) {
    if full { return (0, WT_FRAMES - 1) }
    let mut pos_f = (op.pos).clamp(0.0f64, 1.0f64) * (WT_FRAMES - 1) as f64;
    let mut f0 = (WT_FRAMES - 1).min((pos_f).floor() as u64);
    let mut f1 = (WT_FRAMES - 1).min(f0 + 1);
    (f0, f1)
}


pub(crate) fn pitch_mod_semis(p: Patch) -> f64 {
    let mut extra: f64 = 0.0;
    if p.mod1.src != SRC_NONE && p.mod1.dst == DST_PITCH { extra += p.mod1.amt.abs() * 12.0 };
    if p.mod2.src != SRC_NONE && p.mod2.dst == DST_PITCH { extra += p.mod2.amt.abs() * 12.0 };
    if p.mod3.src != SRC_NONE && p.mod3.dst == DST_PITCH { extra += p.mod3.amt.abs() * 12.0 };
    if p.mod4.src != SRC_NONE && p.mod4.dst == DST_PITCH { extra += p.mod4.amt.abs() * 12.0 };
    extra
}


pub(crate) fn osc_mip_bounds(op: OscPatch, lo_midi: f64, hi_midi: f64, pitch_extra: f64) -> (u64, u64) {
    let mut shift = op.oct as f64 * 12.0 + op.semi as f64 + op.fine / 100.0;
    let mut f_lo = crate::midi_to_hz(lo_midi + shift - 12.0 - pitch_extra);
    let mut f_hi = crate::midi_to_hz(hi_midi + shift + 24.0 + pitch_extra);
    let mut wf_max: f64 = if op.warp == WARP_OFF { 1.0 } else { WARP_MIP_MAX };
    let (mut m_lo, _, _) = select_mip(f_lo * crate::INV_RATE, WT_MIPS);
    let (mut m_hi, _, _) = select_mip(f_hi * crate::INV_RATE * wf_max, WT_MIPS);
    let mut lo = if m_lo > 1 { m_lo - 1 } else { 0u64 };
    let mut hi = (WT_MIPS - 1).min(m_hi + 1);
    (lo, hi)
}


pub(crate) fn render_core(t: Trigger, p: Patch, wt_a: &[f32], layout_a: WtLayout, wt_b: &[f32], layout_b: WtLayout, sub_sq: &[f32], sub_mip_base: u64, sub_mips: u64, has_sub_sq: bool) -> Sound {
    let mut freqs: Vec<f64> = if t.hz.is_empty() { vec![261.6255653] } else { t.hz.clone() };
    let mut n_voices = freqs.len() as u64;
    let mut norm = 1.0 / (n_voices as f64).sqrt();
    // WtEnv decays from 1.0 to 1e-4 (-80 dB) in ln(1e4)/4.5 * r ~= 2.047 * r.
    // Allocate >= 2.15 * r + 0.12 so normal release tails reach silence cleanly.
    let mut tail = (p.env1.r * 2.15f64 + 0.12f64).clamp(0.18f64, 12.0f64);
    let mut natural_frames = ((t.gate + tail).max(0.0f64) * crate::RATE).round() as u64;
    let mut out = Sound::new_capped(t.gate + tail, t.max_frames);
    let mut n_frames = out.frames();
    let mut gate_frames = ((0.0f64).max(t.gate) * crate::RATE).round() as u64;
    let mut bpm = if t.beat > 0.05 { (60.0f64 / t.beat).clamp(40.0f64, 300.0f64) } else { 120.0 };

    let mut note_gain = (0.0f64).max(t.gain);
    let mut vel = (t.gain).clamp(0.0f64, 1.0f64);
    let mut voices: Vec<WtVoice> = Vec::with_capacity((n_voices) as usize);
    for k in 0..n_voices {
        let mut target_m = crate::hz_to_midi(freqs[(k) as usize]);
        let mut start_m = if t.from_hz > 0.0 && k == 0 { crate::hz_to_midi(t.from_hz) } else { target_m };
        voices.push(WtVoice::new(target_m, start_m, vel, note_gain, crate::mix_seed(t.seed, k + 1), p))
    }

    let mut slew_k = 1.0 - (-1.0f64 / (0.0003f64 * crate::RATE)).exp();
    let mut glide_sec = if p.glide > 0.001 { p.glide * 0.3 } else if t.from_hz > 0.0 { 0.08 } else { 0.0 };

    let mut tmp_l = vec_filled::<f64>(CHUNK, 0.0);
    let mut tmp_r = vec_filled::<f64>(CHUNK, 0.0);
    let mut b_l = vec_filled::<f64>(CHUNK, 0.0);
    let mut b_r = vec_filled::<f64>(CHUNK, 0.0);
    let mut mod_a = vec_filled::<f64>(CHUNK, 0.0);
    let mut mod_b = vec_filled::<f64>(CHUNK, 0.0);
    let mut f1_l = vec_filled::<f64>(CHUNK, 0.0);
    let mut f1_r = vec_filled::<f64>(CHUNK, 0.0);
    let mut f2_l = vec_filled::<f64>(CHUNK, 0.0);
    let mut f2_r = vec_filled::<f64>(CHUNK, 0.0);
    let mut mix_l = vec_filled::<f64>(CHUNK, 0.0);
    let mut mix_r = vec_filled::<f64>(CHUNK, 0.0);

    let mut fx_drive_l = DriveOs4 { ..Default::default() };
    let mut fx_drive_r = DriveOs4 { ..Default::default() };
    let mut fx_chorus = StereoChorus::new();
    let mut fx_eq = StereoEq3::new(p.fx_eq_low, p.fx_eq_mid, p.fx_eq_mfreq, p.fx_eq_high);
    let mut tone_hz = if p.fx_drive_tone >= 0.0 { 1800.0 } else { 1800.0 * (p.fx_drive_tone * 2.2f64).exp2() };
    let mut fx_tone_l = crate::OnePole::new(tone_hz);
    let mut fx_tone_r = crate::OnePole::new(tone_hz);

    let mut off: u64 = 0;
    while off < n_frames {
        let mut run = (CHUNK).min(natural_frames - off);
        // Split at gate release so noteOff lands cleanly on its exact sample.
        if off < gate_frames && off + run > gate_frames {
            run = gate_frames - off;
        }
        let mut write_n = (run).min(n_frames - off);
        if off == gate_frames {
            for k in 0..n_voices {
                voices[(k) as usize].env1.release();
                voices[(k) as usize].env2.release()
            }
        }
        for i in 0..run {
            mix_l[(i) as usize] = 0.0;
            mix_r[(i) as usize] = 0.0;
        }

        let mut tr_level: f64 = 0.0;
        let mut tr_cut1: f64 = p.filter1.cutoff;
        let mut tr_cut2: f64 = p.filter2.cutoff;
        let mut tr_pos: f64 = p.osc_a.pos;

        for k in 0..n_voices {
            if glide_sec > 0.0005 {
                let mut gc = 1.0 - (-(run as f64) / (glide_sec * crate::RATE + 1.0)).exp();
                voices[(k) as usize].cur_midi += (voices[(k) as usize].note_midi - voices[(k) as usize].cur_midi) * gc;
            } else {
                voices[(k) as usize].cur_midi = voices[(k) as usize].note_midi;
            }

            let mut l1 = voices[(k) as usize].lfo1.value(p.lfo1);
            let mut l2 = voices[(k) as usize].lfo2.value(p.lfo2);
            let mut e2 = voices[(k) as usize].env2.level;
            let mut note_n = (voices[(k) as usize].note_midi - 60.0) / 24.0;
            let mut rv = voices[(k) as usize].rand_val;

            let mut routes: [ModRoute; 4] = [p.mod1, p.mod2, p.mod3, p.mod4];
            let mut m_a_pos: f64 = 0.0;
            let mut m_b_pos: f64 = 0.0;
            let mut m_f1_cut: f64 = 0.0;
            let mut m_pitch: f64 = 0.0;
            let mut m_amp: f64 = 0.0;
            let mut m_pan: f64 = 0.0;
            let mut m_a_lvl: f64 = 0.0;
            let mut m_b_lvl: f64 = 0.0;
            let mut m_f2_cut: f64 = 0.0;
            let mut m_f2_res: f64 = 0.0;
            let mut m_a_det: f64 = 0.0;
            let mut m_a_spr: f64 = 0.0;
            let mut m_a_pan: f64 = 0.0;
            let mut m_b_det: f64 = 0.0;
            let mut m_b_spr: f64 = 0.0;
            let mut m_b_pan: f64 = 0.0;
            let mut m_f1_res: f64 = 0.0;
            let mut m_f1_drv: f64 = 0.0;
            let mut m_f1_env: f64 = 0.0;
            let mut m_f1_key: f64 = 0.0;
            let mut m_f2_drv: f64 = 0.0;
            let mut m_f2_env: f64 = 0.0;
            let mut m_f2_key: f64 = 0.0;
            let mut m_sub_lvl: f64 = 0.0;
            let mut m_noise_lvl: f64 = 0.0;
            let mut m_a_blend: f64 = 0.0;
            let mut m_b_blend: f64 = 0.0;
            let mut m_a_warp: f64 = 0.0;
            let mut m_b_warp: f64 = 0.0;

            for r in routes {
                let mut x = route_eval(r, l1, l2, e2, voices[(k) as usize].vel, note_n, rv);
                if x == 0.0 { continue }
                let mut d = r.dst;
                if d == DST_A_POS { m_a_pos += x }
                else if d == DST_B_POS { m_b_pos += x }
                else if d == DST_F1_CUT { m_f1_cut += x }
                else if d == DST_PITCH { m_pitch += x }
                else if d == DST_AMP { m_amp += x }
                else if d == DST_PAN { m_pan += x }
                else if d == DST_A_LVL { m_a_lvl += x }
                else if d == DST_B_LVL { m_b_lvl += x }
                else if d == DST_F2_CUT { m_f2_cut += x }
                else if d == DST_F2_RES { m_f2_res += x }
                else if d == DST_A_DETUNE { m_a_det += x }
                else if d == DST_A_SPREAD { m_a_spr += x }
                else if d == DST_A_PAN { m_a_pan += x }
                else if d == DST_B_DETUNE { m_b_det += x }
                else if d == DST_B_SPREAD { m_b_spr += x }
                else if d == DST_B_PAN { m_b_pan += x }
                else if d == DST_F1_RES { m_f1_res += x }
                else if d == DST_F1_DRIVE { m_f1_drv += x }
                else if d == DST_F1_ENV { m_f1_env += x }
                else if d == DST_F1_KEY { m_f1_key += x }
                else if d == DST_F2_DRIVE { m_f2_drv += x }
                else if d == DST_F2_ENV { m_f2_env += x }
                else if d == DST_F2_KEY { m_f2_key += x }
                else if d == DST_SUB_LVL { m_sub_lvl += x }
                else if d == DST_NOISE_LVL { m_noise_lvl += x }
                else if d == DST_A_BLEND { m_a_blend += x }
                else if d == DST_B_BLEND { m_b_blend += x }
                else if d == DST_A_WARP { m_a_warp += x }
                else if d == DST_B_WARP { m_b_warp += x };
            }

            let mut split = p.filter_route == ROUTE_SPLIT;
            for i in 0..run {
                tmp_l[(i) as usize] = 0.0;
                tmp_r[(i) as usize] = 0.0;
                if split { b_l[(i) as usize] = 0.0; b_r[(i) as usize] = 0.0 };
            }

            let mut cur_midi = voices[(k) as usize].cur_midi;
            let mut ca = setup_osc_chunk(&mut voices[(k) as usize].oa, p.osc_a, p.osc_b, cur_midi,
                m_pitch, m_pan, m_a_pos, m_a_lvl, m_a_det, m_a_spr, m_a_pan, m_a_blend, m_a_warp, run, p.osc_b.warp >= WARP_FM, layout_a);
            let mut cb = setup_osc_chunk(&mut voices[(k) as usize].ob, p.osc_b, p.osc_a, cur_midi,
                m_pitch, m_pan, m_b_pos, m_b_lvl, m_b_det, m_b_spr, m_b_pan, m_b_blend, m_b_warp, run, p.osc_a.warp >= WARP_FM, layout_b);

            let mut has_mod_a = ca.audible && ca.warp >= WARP_FM && cb.mod_ok;
            let mut has_mod_b = cb.audible && cb.warp >= WARP_FM && ca.mod_ok;
            if has_mod_a { render_mod_signal(&mut voices[(k) as usize].ob, cb, wt_b, &mut mod_a[(0) as usize..(run) as usize], run) }
            if has_mod_b { render_mod_signal(&mut voices[(k) as usize].oa, ca, wt_a, &mut mod_b[(0) as usize..(run) as usize], run) }

            if ca.audible {
                render_osc_chunk(&mut voices[(k) as usize].oa, ca, wt_a, &mod_a, has_mod_a, &mut tmp_l[(0) as usize..(run) as usize], &mut tmp_r[(0) as usize..(run) as usize], run)
            }
            if cb.audible {
                if split {
                    render_osc_chunk(&mut voices[(k) as usize].ob, cb, wt_b, &mod_b, has_mod_b, &mut b_l[(0) as usize..(run) as usize], &mut b_r[(0) as usize..(run) as usize], run)
                } else {
                    render_osc_chunk(&mut voices[(k) as usize].ob, cb, wt_b, &mod_b, has_mod_b, &mut tmp_l[(0) as usize..(run) as usize], &mut tmp_r[(0) as usize..(run) as usize], run)
                }
            }

            // Sub oscillator
            if p.sub_on {
                let mut sl = (p.sub_level + m_sub_lvl).clamp(0.0f64, 1.2f64);
                let mut lvl = sl * sl * 0.3;
                if lvl > 1.0e-6 {
                    let mut sf = 440.0 * ((cur_midi + p.sub_oct as f64 * 12.0 + m_pitch * 12.0 - 69.0) / 12.0).exp2();
                    let mut inc1 = sf * crate::INV_RATE;
                    if inc1 > 0.0 && inc1 < 0.45 {
                        let mut inc0 = if voices[(k) as usize].sub_inc_prev > 0.0 && voices[(k) as usize].sub_inc_prev < 0.45 { voices[(k) as usize].sub_inc_prev } else { inc1 };
                        let mut d_inc = (inc1 - inc0) / run as f64;
                        let mut ph = voices[(k) as usize].sub_phase;
                        let (mut smip, mut sfine, mut sblend) = select_mip((inc0).max(inc1), WT_MIPS);
                        let mut sm_idx = if !has_sub_sq || sub_mips == 0 || smip <= sub_mip_base { 0u64 } else { (smip - sub_mip_base).min(sub_mips - 1) };
                        let mut sf_idx = if !has_sub_sq || sub_mips == 0 || sfine <= sub_mip_base { 0u64 } else { (sfine - sub_mip_base).min(sub_mips - 1) };
                        let mut soff0 = sm_idx * SUBSQ_SIZE;
                        let mut soff1 = sf_idx * SUBSQ_SIZE;
                        for i in 0..run {
                            let mut inc = inc0 + d_inc * i as f64;
                            let mut s = if p.sub_shape == 1 {
                                if has_sub_sq {
                                    let mut sc = read_hermite_subsq(sub_sq, soff0, ph);
                                    let mut sv = if sblend >= 0.001 {
                                        sc + sblend * (read_hermite_subsq(sub_sq, soff1, ph) - sc)
                                    } else { sc };
                                    sv * 0.7
                                } else {
                                    let mut raw_sq: f64 = if ph < 0.5 { 1.0 } else { -1.0 };
                                    let mut blep_sq = raw_sq + crate::poly_blep(ph, inc) - crate::poly_blep(crate::wrap_phase(ph + 0.5), inc);
                                    blep_sq * 0.7
                                }
                            } else {
                                (crate::TAU * ph).sin()
                            };
                            let mut o = s * lvl;
                            tmp_l[(i) as usize] += o;
                            tmp_r[(i) as usize] += o;
                            ph += inc;
                            if ph >= 1.0 { ph -= 1.0 };
                        }
                        voices[(k) as usize].sub_phase = ph;
                        voices[(k) as usize].sub_inc_prev = inc1;
                    }
                }
            }

            // Noise layer (White or Kellet Pink)
            if p.noise_on {
                let mut nl = (p.noise_level + m_noise_lvl).clamp(0.0f64, 1.2f64);
                let mut lvl = nl * nl * 0.35;
                if lvl > 1.0e-6 {
                    if p.noise_type == 1 {
                        let mut b0 = voices[(k) as usize].pb[(0) as usize];
                        let mut b1 = voices[(k) as usize].pb[(1) as usize];
                        let mut b2 = voices[(k) as usize].pb[(2) as usize];
                        let mut b3 = voices[(k) as usize].pb[(3) as usize];
                        let mut b4 = voices[(k) as usize].pb[(4) as usize];
                        let mut b5 = voices[(k) as usize].pb[(5) as usize];
                        let mut b6 = voices[(k) as usize].pb[(6) as usize];
                        for i in 0..run {
                            let mut w = voices[(k) as usize].rng.noise();
                            b0 = 0.99886 * b0 + w * 0.0555179;
                            b1 = 0.99332 * b1 + w * 0.0750759;
                            b2 = 0.96900 * b2 + w * 0.1538520;
                            b3 = 0.86650 * b3 + w * 0.3104856;
                            b4 = 0.55000 * b4 + w * 0.5329522;
                            b5 = -0.7616 * b5 - w * 0.0168980;
                            let mut pink = (b0 + b1 + b2 + b3 + b4 + b5 + b6 + w * 0.5362) * 0.11;
                            b6 = w * 0.115926;
                            let mut o = pink * lvl;
                            tmp_l[(i) as usize] += o;
                            tmp_r[(i) as usize] += o;
                        }
                        voices[(k) as usize].pb[(0) as usize] = crate::flush_denormal(b0);
                        voices[(k) as usize].pb[(1) as usize] = crate::flush_denormal(b1);
                        voices[(k) as usize].pb[(2) as usize] = crate::flush_denormal(b2);
                        voices[(k) as usize].pb[(3) as usize] = crate::flush_denormal(b3);
                        voices[(k) as usize].pb[(4) as usize] = crate::flush_denormal(b4);
                        voices[(k) as usize].pb[(5) as usize] = crate::flush_denormal(b5);
                        voices[(k) as usize].pb[(6) as usize] = crate::flush_denormal(b6);
                    } else {
                        for i in 0..run {
                            let mut o = voices[(k) as usize].rng.noise() * lvl;
                            tmp_l[(i) as usize] += o;
                            tmp_r[(i) as usize] += o;
                        }
                    }
                }
            }

            // Dual Filter Section (Serial / Parallel / Split)
            let mut f1_on = p.filter1.on;
            let mut f2_on = p.filter2.on;
            if p.filter_route == ROUTE_SPLIT {
                if f1_on {
                    voices[(k) as usize].f1.process_chunk(p.filter1, cur_midi, e2, m_f1_cut, m_f1_res, m_f1_drv, m_f1_env, m_f1_key, false, &tmp_l, &tmp_r, &mut f1_l[(0) as usize..(run) as usize], &mut f1_r[(0) as usize..(run) as usize], run)
                } else {
                    for i in 0..run { f1_l[(i) as usize] = tmp_l[(i) as usize]; f1_r[(i) as usize] = tmp_r[(i) as usize] };
                }
                if f2_on {
                    voices[(k) as usize].f2.process_chunk(p.filter2, cur_midi, e2, m_f2_cut, m_f2_res, m_f2_drv, m_f2_env, m_f2_key, false, &b_l, &b_r, &mut f2_l[(0) as usize..(run) as usize], &mut f2_r[(0) as usize..(run) as usize], run)
                } else {
                    for i in 0..run { f2_l[(i) as usize] = b_l[(i) as usize]; f2_r[(i) as usize] = b_r[(i) as usize] };
                }
                for i in 0..run {
                    tmp_l[(i) as usize] = f1_l[(i) as usize] + f2_l[(i) as usize];
                    tmp_r[(i) as usize] = f1_r[(i) as usize] + f2_r[(i) as usize];
                }
            } else if p.filter_route == ROUTE_PARALLEL {
                let mut par_os = f1_on && f2_on && (
                    p.filter1.drive > 0.0 || m_f1_drv > 0.0 || voices[(k) as usize].f1.drive_mix > 0.0 || voices[(k) as usize].f1.drive_prev > 0.0
                    || p.filter2.drive > 0.0 || m_f2_drv > 0.0 || voices[(k) as usize].f2.drive_mix > 0.0 || voices[(k) as usize].f2.drive_prev > 0.0
                );
                if f1_on {
                    voices[(k) as usize].f1.process_chunk(p.filter1, cur_midi, e2, m_f1_cut, m_f1_res, m_f1_drv, m_f1_env, m_f1_key, par_os, &tmp_l, &tmp_r, &mut f1_l[(0) as usize..(run) as usize], &mut f1_r[(0) as usize..(run) as usize], run)
                }
                if f2_on {
                    voices[(k) as usize].f2.process_chunk(p.filter2, cur_midi, e2, m_f2_cut, m_f2_res, m_f2_drv, m_f2_env, m_f2_key, par_os, &tmp_l, &tmp_r, &mut f2_l[(0) as usize..(run) as usize], &mut f2_r[(0) as usize..(run) as usize], run)
                }
                if f1_on && f2_on {
                    for i in 0..run { tmp_l[(i) as usize] = f1_l[(i) as usize] + f2_l[(i) as usize]; tmp_r[(i) as usize] = f1_r[(i) as usize] + f2_r[(i) as usize] };
                } else if f1_on {
                    for i in 0..run { tmp_l[(i) as usize] = f1_l[(i) as usize]; tmp_r[(i) as usize] = f1_r[(i) as usize] };
                } else if f2_on {
                    for i in 0..run { tmp_l[(i) as usize] = f2_l[(i) as usize]; tmp_r[(i) as usize] = f2_r[(i) as usize] };
                }
            } else {
                if f1_on {
                    voices[(k) as usize].f1.process_chunk(p.filter1, cur_midi, e2, m_f1_cut, m_f1_res, m_f1_drv, m_f1_env, m_f1_key, false, &tmp_l, &tmp_r, &mut f1_l[(0) as usize..(run) as usize], &mut f1_r[(0) as usize..(run) as usize], run);
                    for i in 0..run { tmp_l[(i) as usize] = f1_l[(i) as usize]; tmp_r[(i) as usize] = f1_r[(i) as usize] };
                }
                if f2_on {
                    voices[(k) as usize].f2.process_chunk(p.filter2, cur_midi, e2, m_f2_cut, m_f2_res, m_f2_drv, m_f2_env, m_f2_key, false, &tmp_l, &tmp_r, &mut f2_l[(0) as usize..(run) as usize], &mut f2_r[(0) as usize..(run) as usize], run);
                    for i in 0..run { tmp_l[(i) as usize] = f2_l[(i) as usize]; tmp_r[(i) as usize] = f2_r[(i) as usize] };
                }
            }

            // Per-voice DC blocker + slewed amp envelope + AMP mod ramp
            let mut amp_factor = (1.0f64 + m_amp).clamp(0.0f64, 2.0f64);
            let mut af0 = if voices[(k) as usize].amp_fac_prev >= 0.0 { voices[(k) as usize].amp_fac_prev } else { amp_factor };
            let mut d_af = (amp_factor - af0) / run as f64;
            let mut dcx_l = voices[(k) as usize].dcx_l;
            let mut dcx_r = voices[(k) as usize].dcx_r;
            let mut dcy_l = voices[(k) as usize].dcy_l;
            let mut dcy_r = voices[(k) as usize].dcy_r;
            let mut amp_sm = voices[(k) as usize].amp_sm;
            let mut vg = voices[(k) as usize].vel_gain;
            for i in 0..run {
                let mut sl = tmp_l[(i) as usize];
                let mut sr = tmp_r[(i) as usize];
                let mut yl = sl - dcx_l + DC_R * dcy_l;
                let mut yr = sr - dcx_r + DC_R * dcy_r;
                dcx_l = sl;
                dcy_l = yl;
                dcx_r = sr;
                dcy_r = yr;
                let mut env_v = voices[(k) as usize].env1.tick();
                amp_sm += (env_v - amp_sm) * slew_k;
                let mut amp = amp_sm * vg * (af0 + d_af * i as f64);
                mix_l[(i) as usize] += yl * amp;
                mix_r[(i) as usize] += yr * amp;
            }
            voices[(k) as usize].dcx_l = dcx_l;
            voices[(k) as usize].dcx_r = dcx_r;
            voices[(k) as usize].dcy_l = crate::flush_denormal(dcy_l);
            voices[(k) as usize].dcy_r = crate::flush_denormal(dcy_r);
            voices[(k) as usize].amp_sm = crate::flush_denormal(amp_sm);
            voices[(k) as usize].amp_fac_prev = amp_factor;

            let mut voice_rng = voices[(k) as usize].rng;
            voices[(k) as usize].lfo1.advance(p.lfo1, bpm, run, &mut voice_rng);
            voices[(k) as usize].lfo2.advance(p.lfo2, bpm, run, &mut voice_rng);
            voices[(k) as usize].rng = voice_rng;
            let _ = voices[(k) as usize].env2.advance_block(run);

            let mut eff_hz = crate::midi_to_hz(cur_midi + m_pitch * 12.0);
            for i in 0..write_n {
                let mut idx = off + i;
                if n_voices == 1 {
                    out.trace("pitch", "Hz", idx, eff_hz)
                } else {
                    out.trace_note(k, "pitch", "Hz", idx, eff_hz)
                }
            }
            if k == 0 {
                tr_level = amp_sm * note_gain;
                tr_cut1 = voices[(k) as usize].f1.cut_sm;
                tr_cut2 = voices[(k) as usize].f2.cut_sm;
                tr_pos = if voices[(k) as usize].oa.pos_sm >= 0.0 { voices[(k) as usize].oa.pos_sm } else { p.osc_a.pos };
            }
        }

        // Post-voice FX bus: EQ -> Drive (2x HIIR ADAA1) -> Stereo Chorus -> soft-knee safety
        let mut drv_amt = (0.0f64).max(p.fx_drive_amt);
        let mut drv_dg = 1.0 + drv_amt * (if p.fx_drive_type == 2 { 14.0 } else if p.fx_drive_type == 1 { 6.0 } else { 8.0 });
        let mut drv_comp = 1.0 / (drv_dg).powf(0.55f64);
        for i in 0..write_n {
            let mut l = mix_l[(i) as usize] * norm;
            let mut r = mix_r[(i) as usize] * norm;
            if p.fx_eq_on {
                let (mut el, mut er) = fx_eq.step(l, r);
                l = el;
                r = er;
            }
            if p.fx_drive_on && p.fx_drive_mix > 0.0 {
                let mut dl = fx_drive_l.run(l, true, true, p.fx_drive_mix, drv_dg, drv_comp);
                let mut dr = fx_drive_r.run(r, true, true, p.fx_drive_mix, drv_dg, drv_comp);
                if p.fx_drive_tone < -0.02 {
                    let mut tl = fx_tone_l.lp(dl);
                    let mut tr = fx_tone_r.lp(dr);
                    let mut w = (-p.fx_drive_tone).clamp(0.0f64, 1.0f64);
                    l = dl + w * (tl - dl);
                    r = dr + w * (tr - dr);
                } else if p.fx_drive_tone > 0.02 {
                    let mut tl = fx_tone_l.lp(dl);
                    let mut tr = fx_tone_r.lp(dr);
                    let mut w = (p.fx_drive_tone).clamp(0.0f64, 1.0f64);
                    l = dl * (1.0 - 0.15 * w) + (dl - tl) * (0.85 * w);
                    r = dr * (1.0 - 0.15 * w) + (dr - tr) * (0.85 * w);
                } else {
                    l = dl;
                    r = dr;
                }
            }
            if p.fx_chorus_on && p.fx_chorus_mix > 0.0 {
                let (mut cl, mut cr) = fx_chorus.step(l, r, p.fx_chorus_rate, p.fx_chorus_depth, p.fx_chorus_mix);
                l = cl;
                r = cr;
            }
            let mut gain = p.output_gain * 1.45;
            let mut idx = off + i;
            // Protective 5 ms cosine fade-out at natural buffer end (prevents any residual step on extreme releases
            // while keeping capped renders bit-identical to full renders over [0..n_frames)).
            let mut end_fade: f64 = if natural_frames > 240 && idx + 240 >= natural_frames {
                let mut rem = (natural_frames - 1 - idx) as f64 / 240.0;
                0.5 - 0.5 * (crate::PI * rem).cos()
            } else {
                1.0
            };
            let mut ol = crate::soft_knee_limit(l * gain * end_fade, 0.56, 0.68);
            let mut or_s = crate::soft_knee_limit(r * gain * end_fade, 0.56, 0.68);
            out.set(idx, ol, or_s);
            out.trace("level", "", idx, tr_level);
            if p.filter1.on { out.trace("cutoff", "Hz", idx, tr_cut1) }
            if p.filter2.on { out.trace("f2_cutoff", "Hz", idx, tr_cut2) }
            out.trace("wt_pos", "", idx, tr_pos)
        }
        off += run;
    }
    out
}


/// Renders one WT-1 note or chord using a precomputed `Bank` (fastest for multi-note songs).
pub fn play_bank(t: Trigger, p: Patch, bank: Bank) -> Sound {
    let mut ta = (p.osc_a.table).clamp(0i64, 5i64) as u64;
    let mut tb = (p.osc_b.table).clamp(0i64, 5i64) as u64;
    render_core(
        t, p,
        &bank.tables[(ta) as usize].data, bank.tables[(ta) as usize].layout(),
        &bank.tables[(tb) as usize].data, bank.tables[(tb) as usize].layout(),
        &bank.sub_square, 0, WT_MIPS, true,
    )
}


/// Renders one WT-1 note or chord standalone (selectively synthesizes compact subsets of only the active frames and mips).
pub fn play(t: Trigger, p: Patch) -> Sound {
    let mut lo_midi: f64 = 127.0;
    let mut hi_midi: f64 = 0.0;
    if t.hz.is_empty() {
        lo_midi = 60.0;
        hi_midi = 60.0;
    } else {
        for h in &t.hz {
            let mut m = crate::hz_to_midi(*h);
            if m < lo_midi { lo_midi = m };
            if m > hi_midi { hi_midi = m };
        }
    }
    if t.from_hz > 0.0 {
        let mut fm = crate::hz_to_midi(t.from_hz);
        if fm < lo_midi { lo_midi = fm };
        if fm > hi_midi { hi_midi = fm };
    }

    let mut pitch_extra = pitch_mod_semis(p);
    let mut need_sub_sq = p.sub_on && p.sub_shape == 1;
    let mut sub_mip_base: u64 = 0;
    let mut sub_mips: u64 = 0;
    let mut sub_sq: Vec<f32> = if need_sub_sq {
        let mut sub_shift = p.sub_oct as f64 * 12.0;
        let mut sf_lo = crate::midi_to_hz(lo_midi + sub_shift - 12.0 - pitch_extra);
        let mut sf_hi = crate::midi_to_hz(hi_midi + sub_shift + 24.0 + pitch_extra);
        let (mut sm_lo, _, _) = select_mip(sf_lo * crate::INV_RATE, WT_MIPS);
        let (mut sm_hi, _, _) = select_mip(sf_hi * crate::INV_RATE, WT_MIPS);
        let mut sl = if sm_lo > 1 { sm_lo - 1 } else { 0u64 };
        let mut sh = (WT_MIPS - 1).min(sm_hi + 1);
        let (mut sb, mut sm, mut data) = build_sub_square_compact(sl, sh);
        sub_mip_base = sb;
        sub_mips = sm;
        data
    } else { Vec::new() };

    let mut full_a = osc_needs_full_frames(p, DST_A_POS);
    let mut full_b = osc_needs_full_frames(p, DST_B_POS);
    let (mut fa0, mut fa1) = osc_frame_bounds(p.osc_a, full_a);
    let (mut ma0, mut ma1) = osc_mip_bounds(p.osc_a, lo_midi, hi_midi, pitch_extra);

    let mut same_table = p.osc_a.on && p.osc_b.on && p.osc_a.table == p.osc_b.table;
    if same_table {
        let (mut fb0, mut fb1) = osc_frame_bounds(p.osc_b, full_b);
        let (mut mb0, mut mb1) = osc_mip_bounds(p.osc_b, lo_midi, hi_midi, pitch_extra);
        let mut wt = build_table_subset(p.osc_a.table, (fa0).min(fb0), (fa1).max(fb1), (ma0).min(mb0), (ma1).max(mb1));
        let mut lay = wt.layout();
        return render_core(t, p, &wt.data, lay, &wt.data, lay, &sub_sq, sub_mip_base, sub_mips, need_sub_sq);
    }

    let mut wt_a = if p.osc_a.on {
        build_table_subset(p.osc_a.table, fa0, fa1, ma0, ma1)
    } else {
        Wavetable { frames: 0, mips: 0, size: 0, data: Vec::new(), ..Default::default() }
    };
    let mut wt_b = if p.osc_b.on {
        let (mut fb0, mut fb1) = osc_frame_bounds(p.osc_b, full_b);
        let (mut mb0, mut mb1) = osc_mip_bounds(p.osc_b, lo_midi, hi_midi, pitch_extra);
        build_table_subset(p.osc_b.table, fb0, fb1, mb0, mb1)
    } else {
        Wavetable { frames: 0, mips: 0, size: 0, data: Vec::new(), ..Default::default() }
    };
    render_core(t, p, &wt_a.data, wt_a.layout(), &wt_b.data, wt_b.layout(), &sub_sq, sub_mip_base, sub_mips, need_sub_sq)
}


// =========================================================================
// 22 Factory Presets (ported from FableSynth Presets.cpp + Warp Showcases)
// =========================================================================

pub fn init() -> Patch { Patch { ..Default::default() } }


pub fn velvet_pad() -> Patch {
    Patch {
        osc_a: OscPatch { table: TABLE_BLOOM, pos: 0.34, unison: 5, detune: 0.28, spread: 0.85, level: 0.7, ..Default::default() },
        osc_b: OscPatch { on: true, table: TABLE_VOX, pos: 0.22, fine: 6.0, unison: 3, detune: 0.2, level: 0.42, ..Default::default() },
        filter1: FilterPatch { ftype: FLT_LP24, cutoff: 1400.0, res: 0.12, env: 0.35, key: 0.3, ..Default::default() },
        env1: EnvPatch { a: 0.9, d: 1.2, s: 0.82, r: 1.8, ..Default::default() },
        env2: EnvPatch { a: 1.6, d: 2.5, s: 0.55, r: 2.2, ..Default::default() },
        lfo1: LfoPatch { rate: 0.13, ..Default::default() },
        lfo2: LfoPatch { rate: 0.21, ..Default::default() },
        mod1: ModRoute { src: SRC_LFO1, dst: DST_A_POS, amt: 0.3, ..Default::default() },
        mod2: ModRoute { src: SRC_LFO2, dst: DST_PAN, amt: 0.25, ..Default::default() },
        fx_chorus_on: true, fx_chorus_mix: 0.55,
        fx_eq_on: true, fx_eq_low: -2.0, fx_eq_mid: -1.1, fx_eq_mfreq: 405.0, fx_eq_high: 3.1, ..Default::default() }
}


pub fn acid_line() -> Patch {
    Patch {
        osc_a: OscPatch { table: TABLE_PRIME, pos: 0.66, level: 0.85, ..Default::default() },
        sub_on: true, sub_level: 0.4, sub_oct: -1,
        filter1: FilterPatch { ftype: FLT_LP24, cutoff: 240.0, res: 0.78, env: 0.85, drive: 0.35, ..Default::default() },
        env1: EnvPatch { a: 0.002, d: 0.3, s: 0.45, r: 0.08, ..Default::default() },
        env2: EnvPatch { a: 0.001, d: 0.19, s: 0.0, r: 0.12, ..Default::default() },
        glide: 0.06,
        fx_drive_on: true, fx_drive_amt: 0.45, fx_drive_mix: 0.2,
        fx_eq_on: true, fx_eq_low: -3.0, fx_eq_mid: -3.0, fx_eq_mfreq: 263.0, fx_eq_high: 3.5, ..Default::default() }
}


pub fn crystal_pluck() -> Patch {
    Patch {
        osc_a: OscPatch { table: TABLE_CHIME, pos: 0.72, oct: 1, unison: 2, detune: 0.1, spread: 0.5, level: 0.8, ..Default::default() },
        filter1: FilterPatch { ftype: FLT_LP12, cutoff: 3200.0, res: 0.2, env: 0.6, key: 0.6, ..Default::default() },
        env1: EnvPatch { a: 0.001, d: 0.5, s: 0.0, r: 0.6, ..Default::default() },
        env2: EnvPatch { a: 0.001, d: 0.32, s: 0.0, r: 0.3, ..Default::default() },
        mod1: ModRoute { src: SRC_VELO, dst: DST_F1_CUT, amt: 0.35, ..Default::default() },
        mod2: ModRoute { src: SRC_MOD_ENV, dst: DST_A_POS, amt: -0.4, ..Default::default() }, ..Default::default() }
}


pub fn hyper_saw() -> Patch {
    Patch {
        osc_a: OscPatch { table: TABLE_PRIME, pos: 0.66, unison: 7, detune: 0.42, spread: 1.0, level: 0.8, ..Default::default() },
        osc_b: OscPatch { on: true, table: TABLE_PRIME, pos: 0.66, oct: 1, unison: 5, detune: 0.35, spread: 0.9, level: 0.45, ..Default::default() },
        sub_on: true, sub_level: 0.45,
        filter1: FilterPatch { ftype: FLT_LP12, cutoff: 12000.0, res: 0.05, ..Default::default() },
        env1: EnvPatch { a: 0.01, d: 0.4, s: 0.9, r: 0.5, ..Default::default() },
        fx_chorus_on: true, fx_chorus_rate: 0.4, fx_chorus_mix: 0.4, ..Default::default() }
}


pub fn vowel_talk() -> Patch {
    Patch {
        osc_a: OscPatch { table: TABLE_VOX, pos: 0.1, unison: 3, detune: 0.12, spread: 0.6, level: 0.85, ..Default::default() },
        sub_on: true, sub_level: 0.5, sub_oct: -1,
        filter1: FilterPatch { ftype: FLT_LP12, cutoff: 4500.0, res: 0.25, ..Default::default() },
        env1: EnvPatch { a: 0.01, d: 0.3, s: 0.85, r: 0.25, ..Default::default() },
        lfo1: LfoPatch { shape: LFO_TRI, rate: 0.6, ..Default::default() },
        mod1: ModRoute { src: SRC_LFO1, dst: DST_A_POS, amt: 0.55, ..Default::default() },
        mod2: ModRoute { src: SRC_NOTE, dst: DST_A_POS, amt: 0.3, ..Default::default() },
        fx_drive_on: true, fx_drive_amt: 0.22, fx_drive_mix: 0.2, ..Default::default() }
}


pub fn cathedral_bell() -> Patch {
    Patch {
        osc_a: OscPatch { table: TABLE_CHIME, pos: 1.0, oct: 1, level: 0.75, ..Default::default() },
        osc_b: OscPatch { on: true, table: TABLE_CHIME, pos: 0.5, oct: 2, fine: 9.0, level: 0.3, ..Default::default() },
        filter1: FilterPatch { ftype: FLT_LP12, cutoff: 9000.0, res: 0.05, key: 0.5, ..Default::default() },
        env1: EnvPatch { a: 0.001, d: 2.8, s: 0.12, r: 2.5, ..Default::default() },
        env2: EnvPatch { a: 0.001, d: 1.8, s: 0.0, r: 1.5, ..Default::default() },
        lfo2: LfoPatch { rate: 4.6, ..Default::default() },
        mod1: ModRoute { src: SRC_MOD_ENV, dst: DST_A_POS, amt: -0.5, ..Default::default() },
        mod2: ModRoute { src: SRC_LFO2, dst: DST_PITCH, amt: 0.015, ..Default::default() }, ..Default::default() }
}


pub fn neuro_wobble() -> Patch {
    Patch {
        osc_a: OscPatch { table: TABLE_GLITCH, pos: 0.3, level: 0.8, ..Default::default() },
        osc_b: OscPatch { on: true, table: TABLE_PRIME, pos: 1.0, oct: -1, level: 0.55, ..Default::default() },
        sub_on: true, sub_level: 0.55, sub_oct: -1,
        filter1: FilterPatch { ftype: FLT_LP24, cutoff: 700.0, res: 0.45, drive: 0.4, ..Default::default() },
        env1: EnvPatch { a: 0.003, d: 0.3, s: 0.9, r: 0.15, ..Default::default() },
        lfo1: LfoPatch { shape: LFO_SINE, rate: 2.2, ..Default::default() },
        mod1: ModRoute { src: SRC_LFO1, dst: DST_F1_CUT, amt: 0.55, ..Default::default() },
        mod2: ModRoute { src: SRC_LFO1, dst: DST_A_POS, amt: 0.5, ..Default::default() },
        mod3: ModRoute { src: SRC_LFO1, dst: DST_B_POS, amt: -0.35, ..Default::default() },
        fx_drive_on: true, fx_drive_amt: 0.5, fx_drive_mix: 0.2, ..Default::default() }
}


pub fn reese_bass() -> Patch {
    Patch {
        osc_a: OscPatch { table: TABLE_PRIME, pos: 0.66, unison: 4, detune: 0.5, spread: 0.35, level: 0.85, ..Default::default() },
        osc_b: OscPatch { on: true, table: TABLE_PRIME, pos: 0.66, semi: -12, unison: 2, detune: 0.28, level: 0.5, ..Default::default() },
        sub_on: true, sub_level: 0.5, sub_oct: -1,
        filter1: FilterPatch { ftype: FLT_LP24, cutoff: 520.0, res: 0.26, drive: 0.3, key: 0.2, ..Default::default() },
        env1: EnvPatch { a: 0.005, d: 0.4, s: 0.85, r: 0.18, ..Default::default() },
        lfo1: LfoPatch { shape: LFO_SINE, rate: 0.16, ..Default::default() },
        mod1: ModRoute { src: SRC_LFO1, dst: DST_F1_CUT, amt: 0.18, ..Default::default() },
        mod2: ModRoute { src: SRC_LFO1, dst: DST_A_POS, amt: 0.12, ..Default::default() },
        fx_drive_on: true, fx_drive_amt: 0.35, fx_drive_mix: 0.2, ..Default::default() }
}


pub fn power_fifths() -> Patch {
    Patch {
        osc_a: OscPatch { table: TABLE_PRIME, pos: 0.66, unison: 3, detune: 0.22, spread: 0.7, level: 0.7, ..Default::default() },
        osc_b: OscPatch { on: true, table: TABLE_PRIME, pos: 0.66, semi: 7, unison: 3, detune: 0.22, spread: 0.7, level: 0.55, ..Default::default() },
        sub_on: true, sub_level: 0.35,
        filter1: FilterPatch { ftype: FLT_LP12, cutoff: 6500.0, res: 0.12, env: 0.3, key: 0.3, ..Default::default() },
        env1: EnvPatch { a: 0.005, d: 0.6, s: 0.8, r: 0.35, ..Default::default() },
        env2: EnvPatch { a: 0.005, d: 0.3, s: 0.0, r: 0.2, ..Default::default() },
        fx_drive_on: true, fx_drive_amt: 0.18, fx_drive_mix: 0.2, fx_drive_type: 1, fx_drive_tone: -0.18,
        fx_chorus_on: true, fx_chorus_mix: 0.35, ..Default::default() }
}


pub fn growl_bass() -> Patch {
    Patch {
        osc_a: OscPatch { table: TABLE_VOX, pos: 0.15, unison: 2, detune: 0.14, spread: 0.5, level: 0.85, ..Default::default() },
        osc_b: OscPatch { on: true, table: TABLE_PRIME, pos: 0.66, oct: -1, level: 0.5, ..Default::default() },
        sub_on: true, sub_level: 0.55, sub_oct: -1,
        filter1: FilterPatch { ftype: FLT_LP24, cutoff: 650.0, res: 0.45, drive: 0.5, ..Default::default() },
        env1: EnvPatch { a: 0.004, d: 0.3, s: 0.9, r: 0.12, ..Default::default() },
        lfo1: LfoPatch { shape: LFO_TRI, rate: 5.5, ..Default::default() },
        mod1: ModRoute { src: SRC_LFO1, dst: DST_A_POS, amt: 0.7, ..Default::default() },
        mod2: ModRoute { src: SRC_LFO1, dst: DST_F1_CUT, amt: 0.4, ..Default::default() },
        fx_drive_on: true, fx_drive_amt: 0.55, fx_drive_mix: 0.2, ..Default::default() }
}


pub fn future_chord() -> Patch {
    Patch {
        osc_a: OscPatch { table: TABLE_PRIME, pos: 0.66, unison: 7, detune: 0.32, spread: 1.0, level: 0.72, ..Default::default() },
        osc_b: OscPatch { on: true, table: TABLE_BLOOM, pos: 0.4, unison: 3, detune: 0.24, spread: 0.8, level: 0.4, ..Default::default() },
        filter1: FilterPatch { ftype: FLT_LP12, cutoff: 8000.0, res: 0.08, env: 0.25, key: 0.2, ..Default::default() },
        env1: EnvPatch { a: 0.02, d: 0.5, s: 0.85, r: 0.6, ..Default::default() },
        lfo1: LfoPatch { shape: LFO_SINE, rate: 0.5, ..Default::default() },
        mod1: ModRoute { src: SRC_LFO1, dst: DST_A_POS, amt: 0.3, ..Default::default() },
        mod2: ModRoute { src: SRC_LFO1, dst: DST_F1_CUT, amt: 0.2, ..Default::default() },
        fx_chorus_on: true, fx_chorus_rate: 0.5, fx_chorus_mix: 0.5, ..Default::default() }
}


pub fn screech_lead() -> Patch {
    Patch {
        osc_a: OscPatch { table: TABLE_PULSE, pos: 0.7, unison: 3, detune: 0.3, spread: 0.7, level: 0.78, ..Default::default() },
        osc_b: OscPatch { on: true, table: TABLE_GLITCH, pos: 0.4, level: 0.4, ..Default::default() },
        filter1: FilterPatch { ftype: FLT_BP12, cutoff: 1800.0, res: 0.6, drive: 0.4, ..Default::default() },
        env1: EnvPatch { a: 0.004, d: 0.4, s: 0.85, r: 0.15, ..Default::default() },
        lfo1: LfoPatch { shape: LFO_SQR, rate: 8.0, ..Default::default() },
        mod1: ModRoute { src: SRC_LFO1, dst: DST_F1_CUT, amt: 0.5, ..Default::default() },
        mod2: ModRoute { src: SRC_LFO1, dst: DST_B_POS, amt: 0.4, ..Default::default() },
        mod3: ModRoute { src: SRC_VELO, dst: DST_F1_CUT, amt: 0.3, ..Default::default() },
        fx_drive_on: true, fx_drive_amt: 0.6, fx_drive_mix: 0.2, ..Default::default() }
}


pub fn donk_stab() -> Patch {
    Patch {
        osc_a: OscPatch { table: TABLE_PULSE, pos: 0.25, level: 0.85, ..Default::default() },
        osc_b: OscPatch { on: true, table: TABLE_PRIME, pos: 1.0, oct: 1, level: 0.28, ..Default::default() },
        sub_on: true, sub_level: 0.4,
        filter1: FilterPatch { ftype: FLT_LP12, cutoff: 3500.0, res: 0.3, env: 0.5, key: 0.3, ..Default::default() },
        env1: EnvPatch { a: 0.002, d: 0.16, s: 0.0, r: 0.1, ..Default::default() },
        env2: EnvPatch { a: 0.002, d: 0.05, s: 0.0, r: 0.05, ..Default::default() },
        mod1: ModRoute { src: SRC_MOD_ENV, dst: DST_PITCH, amt: 0.25, ..Default::default() },
        fx_drive_on: true, fx_drive_amt: 0.3, fx_drive_mix: 0.2, ..Default::default() }
}


pub fn harpsi_comb() -> Patch {
    Patch {
        osc_a: OscPatch { table: TABLE_PRIME, pos: 0.0, level: 0.45, ..Default::default() },
        noise_on: true, noise_level: 0.85,
        filter1: FilterPatch { ftype: FLT_COMB, cutoff: 262.0, res: 0.88, key: 1.0, ..Default::default() },
        env1: EnvPatch { a: 0.001, d: 1.1, s: 0.0, r: 0.9, ..Default::default() }, ..Default::default() }
}


pub fn ghost_choir() -> Patch {
    Patch {
        osc_a: OscPatch { table: TABLE_BLOOM, pos: 0.5, unison: 5, detune: 0.22, spread: 0.9, level: 0.9, ..Default::default() },
        osc_b: OscPatch { on: true, table: TABLE_VOX, pos: 0.35, fine: -7.0, level: 0.5, ..Default::default() },
        filter1: FilterPatch { ftype: FLT_VOWEL, cutoff: 700.0, res: 0.4, ..Default::default() },
        env1: EnvPatch { a: 0.75, d: 1.8, s: 0.8, r: 1.6, ..Default::default() },
        lfo1: LfoPatch { rate: 0.09, ..Default::default() },
        lfo2: LfoPatch { rate: 0.13, ..Default::default() },
        mod1: ModRoute { src: SRC_LFO1, dst: DST_F1_CUT, amt: 0.35, ..Default::default() },
        mod2: ModRoute { src: SRC_LFO2, dst: DST_PAN, amt: 0.25, ..Default::default() },
        fx_chorus_on: true, fx_chorus_mix: 0.45,
        fx_eq_on: true, fx_eq_low: 4.5, fx_eq_mid: -2.0, fx_eq_mfreq: 582.0, fx_eq_high: -3.5,
        output_gain: 1.35, ..Default::default() }
}


pub fn twin_sky() -> Patch {
    Patch {
        osc_a: OscPatch { table: TABLE_PRIME, pos: 0.62, unison: 6, detune: 0.28, spread: 1.0, level: 0.65, ..Default::default() },
        osc_b: OscPatch { on: true, table: TABLE_PRIME, pos: 0.66, oct: 1, unison: 3, detune: 0.2, spread: 0.8, level: 0.4, ..Default::default() },
        filter_route: ROUTE_SPLIT,
        filter1: FilterPatch { ftype: FLT_LP12, cutoff: 900.0, res: 0.2, ..Default::default() },
        filter2: FilterPatch { on: true, ftype: FLT_HP12, cutoff: 2500.0, res: 0.25, ..Default::default() },
        env1: EnvPatch { a: 0.8, d: 1.5, s: 0.85, r: 1.6, ..Default::default() },
        lfo1: LfoPatch { rate: 0.15, ..Default::default() },
        lfo2: LfoPatch { rate: 0.11, ..Default::default() },
        mod1: ModRoute { src: SRC_LFO1, dst: DST_F1_CUT, amt: 0.4, ..Default::default() },
        mod2: ModRoute { src: SRC_LFO2, dst: DST_F2_CUT, amt: -0.4, ..Default::default() },
        fx_chorus_on: true, fx_chorus_mix: 0.5, ..Default::default() }
}


pub fn talkbox_bass() -> Patch {
    Patch {
        osc_a: OscPatch { table: TABLE_PRIME, pos: 0.66, level: 1.0, ..Default::default() },
        sub_on: true, sub_shape: 1, sub_level: 0.65, sub_oct: -1,
        filter1: FilterPatch { ftype: FLT_VOWEL, cutoff: 500.0, res: 0.45, ..Default::default() },
        env1: EnvPatch { a: 0.003, d: 0.3, s: 0.9, r: 0.12, ..Default::default() },
        env2: EnvPatch { a: 0.005, d: 0.28, s: 0.0, r: 0.15, ..Default::default() },
        lfo1: LfoPatch { shape: LFO_TRI, rate: 4.5, ..Default::default() },
        mod1: ModRoute { src: SRC_MOD_ENV, dst: DST_F1_CUT, amt: 0.5, ..Default::default() },
        mod2: ModRoute { src: SRC_LFO1, dst: DST_F1_CUT, amt: 0.25, ..Default::default() },
        fx_drive_on: true, fx_drive_amt: 0.4, fx_drive_mix: 0.2, ..Default::default() }
}


pub fn glass_morph() -> Patch {
    Patch {
        osc_a: OscPatch { table: TABLE_BLOOM, pos: 0.05, unison: 4, detune: 0.22, spread: 0.9, level: 0.72, ..Default::default() },
        osc_b: OscPatch { on: true, table: TABLE_CHIME, pos: 0.2, oct: 1, fine: -7.0, unison: 2, detune: 0.15, level: 0.28, ..Default::default() },
        filter1: FilterPatch { ftype: FLT_LP24, cutoff: 3200.0, res: 0.16, key: 0.3, ..Default::default() },
        env1: EnvPatch { a: 0.6, d: 2.0, s: 0.8, r: 1.8, ..Default::default() },
        env2: EnvPatch { a: 3.0, d: 2.5, s: 0.7, r: 2.0, ..Default::default() },
        lfo1: LfoPatch { rate: 0.18, ..Default::default() },
        mod1: ModRoute { src: SRC_MOD_ENV, dst: DST_A_POS, amt: 0.8, ..Default::default() },
        mod2: ModRoute { src: SRC_MOD_ENV, dst: DST_B_POS, amt: 0.6, ..Default::default() },
        mod3: ModRoute { src: SRC_LFO1, dst: DST_F1_CUT, amt: 0.12, ..Default::default() },
        fx_chorus_on: true, fx_chorus_mix: 0.4, ..Default::default() }
}


pub fn blade_brass() -> Patch {
    Patch {
        osc_a: OscPatch { table: TABLE_PRIME, pos: 0.66, unison: 2, detune: 0.1, spread: 0.4, level: 0.8, ..Default::default() },
        osc_b: OscPatch { on: true, table: TABLE_PULSE, pos: 0.25, fine: 9.0, level: 0.5, ..Default::default() },
        filter1: FilterPatch { ftype: FLT_LP12, cutoff: 900.0, res: 0.2, env: 0.6, key: 0.3, ..Default::default() },
        env1: EnvPatch { a: 0.15, d: 0.8, s: 0.85, r: 1.4, ..Default::default() },
        env2: EnvPatch { a: 0.25, d: 1.2, s: 0.6, r: 1.0, ..Default::default() },
        glide: 0.09,
        lfo1: LfoPatch { rate: 4.2, rise: 1.2, ..Default::default() },
        mod1: ModRoute { src: SRC_LFO1, dst: DST_PITCH, amt: 0.006, ..Default::default() },
        fx_chorus_on: true, fx_chorus_mix: 0.3, ..Default::default() }
}


pub fn notch_sweep() -> Patch {
    Patch {
        osc_a: OscPatch { table: TABLE_PRIME, pos: 0.66, unison: 3, detune: 0.18, spread: 0.5, level: 0.82, ..Default::default() },
        sub_on: true, sub_level: 0.45, sub_oct: -1,
        filter1: FilterPatch { ftype: FLT_NOTCH, cutoff: 700.0, res: 0.55, key: 0.4, ..Default::default() },
        filter2: FilterPatch { on: true, ftype: FLT_LP24, cutoff: 2400.0, res: 0.1, ..Default::default() },
        env1: EnvPatch { a: 0.004, d: 0.4, s: 0.9, r: 0.15, ..Default::default() },
        lfo1: LfoPatch { shape: LFO_TRI, sync: true, sync_div: 1, ..Default::default() },
        mod1: ModRoute { src: SRC_LFO1, dst: DST_F1_CUT, amt: 0.45, ..Default::default() },
        fx_drive_on: true, fx_drive_amt: 0.35, fx_drive_mix: 0.2, ..Default::default() }
}


/// Hard-sync lead showcasing WT-1's band-limited WARP_SYNC with envelope sweep.
pub fn sync_lead() -> Patch {
    Patch {
        osc_a: OscPatch { table: TABLE_PRIME, pos: 0.66, unison: 2, detune: 0.12, spread: 0.45, level: 0.82, warp: WARP_SYNC, warp_amt: 0.18, ..Default::default() },
        filter1: FilterPatch { ftype: FLT_LP24, cutoff: 2600.0, res: 0.28, env: 0.35, drive: 0.22, key: 0.4, ..Default::default() },
        env1: EnvPatch { a: 0.004, d: 0.4, s: 0.78, r: 0.22, ..Default::default() },
        env2: EnvPatch { a: 0.005, d: 0.35, s: 0.15, r: 0.2, ..Default::default() },
        mod1: ModRoute { src: SRC_MOD_ENV, dst: DST_A_WARP, amt: 0.55, ..Default::default() },
        glide: 0.06,
        fx_chorus_on: true, fx_chorus_mix: 0.25, ..Default::default() }
}


/// Cross-oscillator FM bell showcasing WT-1's WARP_FM (Osc B modulating Osc A).
pub fn fm_bell() -> Patch {
    Patch {
        osc_a: OscPatch { table: TABLE_PRIME, pos: 0.0, level: 0.85, warp: WARP_FM, warp_amt: 0.15, ..Default::default() },
        osc_b: OscPatch { on: true, table: TABLE_PRIME, pos: 0.0, oct: 1, semi: 7, level: 0.0, ..Default::default() },
        filter1: FilterPatch { ftype: FLT_LP12, cutoff: 8500.0, res: 0.08, key: 0.5, ..Default::default() },
        env1: EnvPatch { a: 0.001, d: 1.8, s: 0.05, r: 1.4, ..Default::default() },
        env2: EnvPatch { a: 0.001, d: 0.65, s: 0.0, r: 0.5, ..Default::default() },
        mod1: ModRoute { src: SRC_MOD_ENV, dst: DST_A_WARP, amt: 0.52, ..Default::default() },
        fx_chorus_on: true, fx_chorus_mix: 0.28, ..Default::default() }
}
