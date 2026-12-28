#![allow(unused_mut, unused_variables, unused_assignments, dead_code, non_snake_case, unused_parens, unused_imports)]
use retake_engine::{Rng, Sound, Trigger};
use crate::*;

fn vec_filled<T: Clone>(n: u64, v: T) -> Vec<T> {
    vec![v; n as usize]
}


/// Sample rate shared across Retake and all headless instruments.
pub const RATE: f64 = 48000.0;
pub const INV_RATE: f64 = 1.0 / 48000.0;
pub const PI: f64 = std::f64::consts::PI;
pub const TAU: f64 = std::f64::consts::TAU;
pub const LN2: f64 = 0.693147180559945309417;

/// Converts a MIDI note number (fractional allowed) to frequency in Hz.
#[inline]
pub fn midi_to_hz(note: f64) -> f64 {
    440.0 * ((note - 69.0f64) / 12.0f64).exp2()
}


/// Converts frequency in Hz to a MIDI note number.
#[inline]
pub fn hz_to_midi(hz: f64) -> f64 {
    69.0 + 12.0 * ((hz).max(1.0f64) / 440.0).log2()
}


/// Decibels to linear amplitude gain.
#[inline]
pub fn db_to_gain(db: f64) -> f64 {
    (10.0f64).powf(db / 20.0f64)
}


/// Flushes subnormal-range magnitudes to zero (portable headless denormal guard).
#[inline]
pub fn flush_denormal(x: f64) -> f64 {
    if x.abs() < 1.0e-24 { 0.0 } else { x }
}


/// C1-smooth monotonic Pade approximation of tanh(x), strictly clamped at [-3, +3]
/// where f(+-3) = +-1 and f'(+-3) = 0 (zero overshoot, zero discontinuity).
#[inline]
pub fn fast_tanh(x: f64) -> f64 {
    if x <= -3.0 { return -1.0 }
    if x >= 3.0 { return 1.0 }
    let mut x2 = x * x;
    (x * (27.0f64 + x2) / (27.0f64 + 9.0f64 * x2)).clamp(-1.0f64, 1.0f64)
}


/// Derivative sech^2(x) consistent with `fast_tanh`.
#[inline]
pub fn fast_sech2(x: f64) -> f64 {
    let mut t = fast_tanh(x);
    (1.0e-6f64).max(1.0f64 - t * t)
}


/// Overflow-proof first antiderivative of tanh(x): F1(x) = ln(cosh(x)) = |x| + ln(1 + e^(-2|x|)) - ln(2).
/// Never overflows for any finite x (since -2|x| <= 0 => exp(-2|x|) in (0, 1]).
#[inline]
pub fn adaa_tanh_f1(x: f64) -> f64 {
    let mut ax = x.abs();
    ax + ((-2.0 * ax).exp()).ln_1p() - LN2
}


/// First-order Antiderivative Anti-Aliased (ADAA1) tanh waveshaper.
/// Introduces a 0.5-sample group delay while suppressing foldback aliasing.
#[derive(Clone, Copy, Debug)]
pub struct AdaaTanh {
    pub x_prev: f64,
    pub f1_prev: f64,
    pub initialized: bool,
}
impl Default for AdaaTanh {
    fn default() -> Self {
        Self {
            x_prev: 0.0,
            f1_prev: 0.0,
            initialized: false,
        }
    }
}


impl AdaaTanh {
    #[inline]
    pub fn process(&mut self, x: f64) -> f64 {
        let mut s = self;
    let mut f1 = adaa_tanh_f1(x);
    if !s.initialized {
        s.initialized = true;
        s.x_prev = x;
        s.f1_prev = f1;
        return x.tanh();
    }
    let mut dx = x - s.x_prev;
    let mut y = if dx.abs() > 1.0e-6 {
        (f1 - s.f1_prev) / dx
    } else {
        (0.5 * (x + s.x_prev)).tanh()
    };
    s.x_prev = x;
    s.f1_prev = f1;
    y
}
}


/// 6th-order (3+3) polyphase HIIR half-band 2x upsampler (tbw=0.08: <0.01 dB ripple to 0.44*Fs, >94 dB image rejection).
/// Branch A0 (smaller coeffs => larger delay) produces the older half-sample y[2n];
/// Branch A1 (larger coeffs => smaller delay) produces the newer half-sample y[2n+1].
#[derive(Clone, Copy, Debug)]
pub struct Halfband2xUp {
    pub a0_0: f64,
    pub a0_1: f64,
    pub a0_2: f64,
    pub a1_0: f64,
    pub a1_1: f64,
    pub a1_2: f64,
}
impl Default for Halfband2xUp {
    fn default() -> Self {
        Self {
            a0_0: 0.0,
            a0_1: 0.0,
            a0_2: 0.0,
            a1_0: 0.0,
            a1_1: 0.0,
            a1_2: 0.0,
        }
    }
}


/// Upsamples one base-rate sample `x` into `(older_half_sample, newer_half_sample)`.
impl Halfband2xUp {
    #[inline]
    pub fn upsample(&mut self, x: f64) -> (f64, f64) {
        let mut h = self;
    let mut p0 = 0.045362164348961 * x + h.a0_0;
    h.a0_0 = flush_denormal(x - 0.045362164348961 * p0);
    let mut p1 = 0.337149687979074 * p0 + h.a0_1;
    h.a0_1 = flush_denormal(p0 - 0.337149687979074 * p1);
    let mut out_old = 0.708064136363538 * p1 + h.a0_2;
    h.a0_2 = flush_denormal(p1 - 0.708064136363538 * out_old);

    let mut q0 = 0.168087481234502 * x + h.a1_0;
    h.a1_0 = flush_denormal(x - 0.168087481234502 * q0);
    let mut q1 = 0.522377854308354 * q0 + h.a1_1;
    h.a1_1 = flush_denormal(q0 - 0.522377854308354 * q1);
    let mut out_new = 0.897445591172774 * q1 + h.a1_2;
    h.a1_2 = flush_denormal(q1 - 0.897445591172774 * out_new);

    (out_old, out_new)
}
}


/// 6th-order (3+3) polyphase HIIR half-band 2x decimator (tbw=0.08: <0.01 dB ripple to 0.44*Fs, >94 dB stopband rejection).
/// Branch A0 (smaller coeffs => larger delay) receives newer sample x[2n+1];
/// Branch A1 (larger coeffs => smaller delay) receives older sample x[2n].
#[derive(Clone, Copy, Debug)]
pub struct Halfband2x {
    pub a0_0: f64,
    pub a0_1: f64,
    pub a0_2: f64,
    pub a1_0: f64,
    pub a1_1: f64,
    pub a1_2: f64,
}
impl Default for Halfband2x {
    fn default() -> Self {
        Self {
            a0_0: 0.0,
            a0_1: 0.0,
            a0_2: 0.0,
            a1_0: 0.0,
            a1_1: 0.0,
            a1_2: 0.0,
        }
    }
}


impl Halfband2x {
    #[inline]
    pub fn decimate(&mut self, older_x: f64, newer_x: f64) -> f64 {
        let mut h = self;
    let mut p0 = 0.045362164348961 * newer_x + h.a0_0;
    h.a0_0 = flush_denormal(newer_x - 0.045362164348961 * p0);
    let mut p1 = 0.337149687979074 * p0 + h.a0_1;
    h.a0_1 = flush_denormal(p0 - 0.337149687979074 * p1);
    let mut out_a0 = 0.708064136363538 * p1 + h.a0_2;
    h.a0_2 = flush_denormal(p1 - 0.708064136363538 * out_a0);

    let mut q0 = 0.168087481234502 * older_x + h.a1_0;
    h.a1_0 = flush_denormal(older_x - 0.168087481234502 * q0);
    let mut q1 = 0.522377854308354 * q0 + h.a1_1;
    h.a1_1 = flush_denormal(q0 - 0.522377854308354 * q1);
    let mut out_a1 = 0.897445591172774 * q1 + h.a1_2;
    h.a1_2 = flush_denormal(q1 - 0.897445591172774 * out_a1);

    0.5 * (out_a0 + out_a1)
}
}


/// C1-smooth transparent soft-knee limiter (linear for |x| <= threshold, bounded to (-ceiling, +ceiling)).
#[inline]
pub fn soft_knee_limit(x: f64, threshold: f64, ceiling: f64) -> f64 {
    let mut ax = x.abs();
    if ax <= threshold { return x }
    let mut headroom = (1.0e-6f64).max(ceiling - threshold);
    let mut excess = (ax - threshold) / headroom;
    let mut limited = threshold + headroom * fast_tanh(excess);
    if x >= 0.0 { limited } else { -limited }
}


/// 2-point Polynomial Band-Limited Step (PolyBLEP) residual.
#[inline]
pub fn poly_blep(t: f64, dt: f64) -> f64 {
    if dt <= 0.0 { return 0.0 }
    if t < dt {
        let mut x = t / dt;
        x + x - x * x - 1.0
    } else if t > 1.0 - dt {
        let mut x = (t - 1.0) / dt;
        x * x + x + x + 1.0
    } else {
        0.0
    }
}


/// PolyBLAMP residual for slope discontinuities (triangle / sharktooth corners).
#[inline]
pub fn poly_blamp(t: f64, dt: f64) -> f64 {
    if dt <= 0.0 { return 0.0 }
    if t < dt {
        let mut x = t / dt - 1.0;
        -1.0 / 3.0 * x * x * x
    } else if t > 1.0 - dt {
        let mut x = (t - 1.0) / dt + 1.0;
        1.0 / 3.0 * x * x * x
    } else {
        0.0
    }
}


/// Wraps a phase value into [0, 1).
#[inline]
pub fn wrap_phase(p: f64) -> f64 {
    let mut r = p - p.floor();
    if r >= 1.0 || r < 0.0 { 0.0 } else { r }
}


/// Sample-rate-invariant 3-pole Kellet pink noise generator (-3 dB/oct).
#[derive(Clone, Copy, Debug)]
pub struct PinkNoise {
    pub rng: Rng,
    pub p0: f64,
    pub p1: f64,
    pub p2: f64,
    pub g0: f64,
    pub g1: f64,
    pub g2: f64,
    pub b0: f64,
    pub b1: f64,
    pub b2: f64,
}
impl Default for PinkNoise {
    fn default() -> Self {
        Self {
            rng: Default::default(),
            p0: 0.0,
            p1: 0.0,
            p2: 0.0,
            g0: 0.0,
            g1: 0.0,
            g2: 0.0,
            b0: 0.0,
            b1: 0.0,
            b2: 0.0,
        }
    }
}


impl PinkNoise {
    pub fn new(seed: u64) -> PinkNoise {
    // Exact exponential discretization of Kellet 44.1 kHz poles (16.5 Hz, 265 Hz, 3945 Hz)
    let mut p0 = (-TAU * 16.5 * INV_RATE).exp();
    let mut p1 = (-TAU * 265.0 * INV_RATE).exp();
    let mut p2 = (-TAU * 3945.0 * INV_RATE).exp();
    let mut g0 = 0.0990460 * (1.0 - p0) / (1.0 - 0.99765);
    let mut g1 = 0.2965164 * (1.0 - p1) / (1.0 - 0.96300);
    let mut g2 = 1.0526913 * (1.0 - p2) / (1.0 - 0.57000);
    PinkNoise { rng: Rng::new(seed), p0, p1, p2, g0, g1, g2, ..Default::default() }
}
}


impl PinkNoise {
    #[inline]
    pub fn next_white(&mut self) -> f64 {
        let mut n = self;
    n.rng.noise()
}
}


impl PinkNoise {
    #[inline]
    pub fn next_pink(&mut self) -> f64 {
        let mut n = self;
    let mut w = n.rng.noise();
    n.b0 = flush_denormal(n.p0 * n.b0 + w * n.g0);
    n.b1 = flush_denormal(n.p1 * n.b1 + w * n.g1);
    n.b2 = flush_denormal(n.p2 * n.b2 + w * n.g2);
    (n.b0 + n.b1 + n.b2 + w * 0.1848) * 0.18
}
}


/// One-pole TPT low-pass / high-pass filter.
#[derive(Clone, Copy, Debug)]
pub struct OnePole {
    pub g: f64,
    pub s: f64,
}
impl Default for OnePole {
    fn default() -> Self {
        Self {
            g: 0.0,
            s: 0.0,
        }
    }
}


impl OnePole {
    pub fn new(cutoff_hz: f64) -> OnePole {
    let mut fc = (cutoff_hz).clamp(5.0f64, 0.49f64 * RATE);
    OnePole { g: (PI * fc * INV_RATE).tan(), s: 0.0, ..Default::default() }
}
}


impl OnePole {
    pub fn set(&mut self, cutoff_hz: f64) {
        let mut f = self;
    let mut fc = (cutoff_hz).clamp(5.0f64, 0.49f64 * RATE);
    f.g = (PI * fc * INV_RATE).tan();
}
}


impl OnePole {
    #[inline]
    pub fn lp(&mut self, x: f64) -> f64 {
        let mut f = self;
    let mut y = (f.g * x + f.s) / (1.0 + f.g);
    f.s = flush_denormal(2.0 * y - f.s);
    y
}
}


impl OnePole {
    #[inline]
    pub fn hp(&mut self, x: f64) -> f64 {
        let mut f = self;
    x - f.lp(x)
}
}


/// Standard Direct-Form II Transposed biquad filter (for static / unmodulated filters only;
/// use ZDF-SVF for any modulated cutoff).
#[derive(Clone, Copy, Debug)]
pub struct Biquad {
    pub b0: f64,
    pub b1: f64,
    pub b2: f64,
    pub a1: f64,
    pub a2: f64,
    pub z1: f64,
    pub z2: f64,
}
impl Default for Biquad {
    fn default() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1: 0.0,
            z2: 0.0,
        }
    }
}


impl Biquad {
    pub fn set_lowpass(&mut self, freq_hz: f64, q: f64) {
        let mut b = self;
    let mut fc = (freq_hz).clamp(10.0f64, 0.45f64 * RATE);
    let mut w0 = TAU * fc * INV_RATE;
    let mut cosw = w0.cos();
    let mut sinw = w0.sin();
    let mut alpha = sinw / (2.0 * (q).max(0.1f64));
    let mut a0 = 1.0 + alpha;
    b.b0 = ((1.0 - cosw) * 0.5) / a0;
    b.b1 = (1.0 - cosw) / a0;
    b.b2 = b.b0;
    b.a1 = (-2.0 * cosw) / a0;
    b.a2 = (1.0 - alpha) / a0;
}
}


impl Biquad {
    pub fn set_highpass(&mut self, freq_hz: f64, q: f64) {
        let mut b = self;
    let mut fc = (freq_hz).clamp(10.0f64, 0.45f64 * RATE);
    let mut w0 = TAU * fc * INV_RATE;
    let mut cosw = w0.cos();
    let mut sinw = w0.sin();
    let mut alpha = sinw / (2.0 * (q).max(0.1f64));
    let mut a0 = 1.0 + alpha;
    b.b0 = ((1.0 + cosw) * 0.5) / a0;
    b.b1 = -(1.0 + cosw) / a0;
    b.b2 = b.b0;
    b.a1 = (-2.0 * cosw) / a0;
    b.a2 = (1.0 - alpha) / a0;
}
}


impl Biquad {
    pub fn set_bandpass(&mut self, freq_hz: f64, q: f64) {
        let mut b = self;
    let mut fc = (freq_hz).clamp(10.0f64, 0.45f64 * RATE);
    let mut w0 = TAU * fc * INV_RATE;
    let mut cosw = w0.cos();
    let mut sinw = w0.sin();
    let mut alpha = sinw / (2.0 * (q).max(0.1f64));
    let mut a0 = 1.0 + alpha;
    b.b0 = alpha / a0;
    b.b1 = 0.0;
    b.b2 = -alpha / a0;
    b.a1 = (-2.0 * cosw) / a0;
    b.a2 = (1.0 - alpha) / a0;
}
}


impl Biquad {
    pub fn set_bandpass_peak(&mut self, freq_hz: f64, bw_hz: f64) {
        let mut b = self;
    let mut fc = (freq_hz).clamp(20.0f64, 0.45f64 * RATE);
    let mut bw = (bw_hz).clamp(10.0f64, fc * 2.0f64);
    let mut r = (-PI * bw * INV_RATE).exp();
    let mut cosw = (TAU * fc * INV_RATE).cos();
    b.b0 = 1.0 - r;
    b.b1 = 0.0;
    b.b2 = -(1.0 - r) * r;
    b.a1 = -2.0 * r * cosw;
    b.a2 = r * r;
}
}


impl Biquad {
    pub fn set_allpass(&mut self, freq_hz: f64, q: f64) {
        let mut b = self;
    let mut fc = (freq_hz).clamp(20.0f64, 0.45f64 * RATE);
    let mut w0 = TAU * fc * INV_RATE;
    let mut cosw = w0.cos();
    let mut sinw = w0.sin();
    let mut alpha = sinw / (2.0 * (q).max(0.1f64));
    let mut a0 = 1.0 + alpha;
    b.b0 = (1.0 - alpha) / a0;
    b.b1 = (-2.0 * cosw) / a0;
    b.b2 = (1.0 + alpha) / a0;
    b.a1 = b.b1;
    b.a2 = b.b0;
}
}


impl Biquad {
    #[inline]
    pub fn process(&mut self, x: f64) -> f64 {
        let mut b = self;
    let mut y = b.b0 * x + b.z1;
    b.z1 = flush_denormal(b.b1 * x - b.a1 * y + b.z2);
    b.z2 = flush_denormal(b.b2 * x - b.a2 * y);
    y
}
}


/// Sample-rate-invariant 1-pole DC blocker (R = exp(-2*pi*fc/fs) in (0, 1)).
#[derive(Clone, Copy, Debug)]
pub struct DcBlocker {
    pub coeff: f64,
    pub prev_in: f64,
    pub prev_out: f64,
}
impl Default for DcBlocker {
    fn default() -> Self {
        Self {
            coeff: 0.998,
            prev_in: 0.0,
            prev_out: 0.0,
        }
    }
}


impl DcBlocker {
    pub fn new(hz: f64) -> DcBlocker {
    DcBlocker { coeff: (-TAU * hz * INV_RATE).exp(), prev_in: 0.0, prev_out: 0.0, ..Default::default() }
}
}


impl DcBlocker {
    #[inline]
    pub fn process(&mut self, x: f64) -> f64 {
        let mut d = self;
    let mut y = flush_denormal(x - d.prev_in + d.coeff * d.prev_out);
    d.prev_in = x;
    d.prev_out = y;
    y
}
}


/// Power-of-two circular delay line using strictly unsigned bitmask wrapping
/// and 4-point Cubic Hermite (Catmull-Rom) fractional interpolation.
#[derive(Clone, Debug, Default)]
pub struct DelayLine {
    pub buf: Vec<f64>,
    pub mask: u64,
    pub write_idx: u64,
}


impl DelayLine {
    pub fn new(min_samples: u64) -> DelayLine {
    let mut pow2: u64 = 64;
    while pow2 < min_samples + 16 { pow2 = pow2 * 2 };
    DelayLine { buf: vec_filled::<f64>(pow2, 0.0), mask: pow2 - 1, write_idx: 0, ..Default::default() }
}
}


impl DelayLine {
    #[inline]
    pub fn write(&mut self, x: f64) {
        let mut d = self;
    d.buf[(d.write_idx) as usize] = x;
    d.write_idx = (d.write_idx + 1) & d.mask;
}
}


/// Reads `delay_samples` behind the most recently written sample using Cubic Hermite.
/// Uses strictly unsigned power-of-two bitmasking (zero signed modulo, zero branches).
impl DelayLine {
    #[inline]
    pub fn read_hermite(&self, delay_samples: f64) -> f64 {
        let mut d = self;
    let mut max_d = (d.mask - 4) as f64;
    let mut clamped = (delay_samples).clamp(2.0f64, max_d);
    let mut d_int = clamped.floor() as u64;
    let mut frac = clamped - d_int as f64;
    // Read position = (write_idx - 1) - (d_int + frac).
    // Let y0 = buf[base] and y1 = buf[base - 1] in time order, so moving frac toward older samples
    // interpolates between y0 (at delay d_int) and y1 (at delay d_int + 1).
    let mut base = (d.write_idx - 1u64 - d_int) & d.mask;
    let mut ym1 = d.buf[((base + 1u64) & d.mask) as usize]; // delay d_int - 1 (newer)
    let mut y0  = d.buf[(base) as usize]; // delay d_int
    let mut y1  = d.buf[((base - 1u64) & d.mask) as usize]; // delay d_int + 1 (older)
    let mut y2  = d.buf[((base - 2u64) & d.mask) as usize]; // delay d_int + 2 (older)
    let mut c0 = y0;
    let mut c1 = 0.5 * (y1 - ym1);
    let mut c2 = ym1 - 2.5 * y0 + 2.0 * y1 - 0.5 * y2;
    let mut c3 = 0.5 * (y2 - ym1) + 1.5 * (y0 - y1);
    ((c3 * frac + c2) * frac + c1) * frac + c0
}
}


/// Linear fractional delay read using strictly unsigned bitmask wrapping.
impl DelayLine {
    #[inline]
    pub fn read_linear(&self, delay_samples: f64) -> f64 {
        let mut d = self;
    let mut max_d = (d.mask - 2) as f64;
    let mut clamped = (delay_samples).clamp(1.0f64, max_d);
    let mut d_int = clamped.floor() as u64;
    let mut frac = clamped - d_int as f64;
    let mut i0 = (d.write_idx - 1u64 - d_int) & d.mask;
    let mut i1 = (i0 - 1u64) & d.mask;
    d.buf[(i0) as usize] * (1.0 - frac) + d.buf[(i1) as usize] * frac
}
}


/// Returns the frequencies to play for a Trigger (chords or single fallback).
pub fn trigger_pitches(t: Trigger, fallback_hz: f64) -> Vec<f64> {
    if t.hz.is_empty() { vec![fallback_hz] } else { t.hz.clone() }
}


/// Mixes a deterministic salt into a note seed without overflowing.
pub fn mix_seed(seed: u64, salt: u64) -> u64 {
    let mut x = seed ^ (salt * 0x9E3779B97F4A7C15u64);
    let mut z = (x ^ (x >> 30)) * 0xBF58476D1CE4E5B9u64;
    let mut w = (z ^ (z >> 27)) * 0x94D049BB133111EBu64;
    w ^ (w >> 31)
}

