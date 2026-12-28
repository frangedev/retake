//! K-weighting (ITU-R BS.1770-4) and 4x oversampling, shared by the limiter, the meters and checks.

use crate::controls::OFF_DB;

pub fn db_to_gain(db: f32) -> f32 {
    10.0f32.powf(db / 20.0)
}

pub fn gain_to_db(gain: f32) -> f32 {
    if gain <= 0.000001 {
        OFF_DB
    } else {
        20.0 * gain.log10()
    }
}

/// The two K-weighting biquads for one channel at 48 kHz (coefficients from BS.1770-4).
#[derive(Clone, Copy, Debug)]
pub struct KWeight {
    x1: f64,
    x2: f64,
    y1: f64,
    y2: f64,
    z1: f64,
    z2: f64,
}

impl KWeight {
    pub fn new() -> Self {
        Self {
            x1: 0.0,
            x2: 0.0,
            y1: 0.0,
            y2: 0.0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    pub fn step(&mut self, x: f64) -> f64 {
        // Stage 1: high shelf.
        let y = 1.53512485958697 * x - 2.69169618940638 * self.x1 + 1.19839281085285 * self.x2
            + 1.69065929318241 * self.y1
            - 0.73248077421585 * self.y2;
        // Stage 2: high-pass.
        let z = y - 2.0 * self.y1 + self.y2 + 1.99004745483398 * self.z1 - 0.99007225036621 * self.z2;
        self.x2 = self.x1;
        self.x1 = x;
        self.y2 = self.y1;
        self.y1 = y;
        self.z2 = self.z1;
        self.z1 = z;
        z
    }
}

impl Default for KWeight {
    fn default() -> Self {
        Self::new()
    }
}

/// Loudness in LUFS of a summed (L+R) mean square.
pub fn energy_to_lufs(energy: f64) -> f32 {
    if energy <= 0.0000000001 {
        OFF_DB
    } else {
        (-0.691 + 10.0 * energy.log10()) as f32
    }
}

pub const TP_TAPS: u64 = 32;
/// The detector reports the interval that starts this many samples before the newest one.
pub const TP_DELAY: u64 = 16;

fn bessel_i0(x: f64) -> f64 {
    let mut sum = 1.0f64;
    let mut term = 1.0f64;
    for k in 1..30u64 {
        let f = x / (2.0 * k as f64);
        term = term * f * f;
        sum += term;
    }
    sum
}

/// 4x polyphase windowed-sinc interpolator for one channel. Allocates only in `new`.
#[derive(Clone, Debug)]
pub struct TruePeak {
    taps: Vec<f32>,
    ring: Vec<f32>,
    at: u64,
}

impl TruePeak {
    pub fn new() -> Self {
        let mut taps = vec![0.0f32; (TP_TAPS * 3) as usize];
        let beta = 8.0f64;
        for phase in 0..3u64 {
            let frac = (phase + 1) as f64 / 4.0;
            let mut sum = 0.0f64;
            for j in 0..TP_TAPS {
                let d = j as f64 - (TP_TAPS - TP_DELAY - 1) as f64 - frac;
                let x = 3.141592653589793 * d;
                let r = d / 16.0;
                let w = if r * r >= 1.0 {
                    0.0f64
                } else {
                    bessel_i0(beta * (1.0 - r * r).sqrt()) / bessel_i0(beta)
                };
                let h = x.sin() / x * w;
                sum += h;
                taps[(phase * TP_TAPS + j) as usize] = h as f32;
            }
            for j in 0..TP_TAPS {
                let i = (phase * TP_TAPS + j) as usize;
                taps[i] /= sum as f32;
            }
        }
        Self {
            taps,
            ring: vec![0.0f32; (TP_TAPS * 2) as usize],
            at: 0,
        }
    }

    /// Pushes a sample; returns the absolute peak of the 4x points in [n-16, n-15).
    pub fn push(&mut self, x: f32) -> f32 {
        self.ring[self.at as usize] = x;
        self.ring[(self.at + TP_TAPS) as usize] = x;
        self.at = (self.at + 1) % TP_TAPS;
        let start = self.at as usize;
        let window = &self.ring[start..start + TP_TAPS as usize];
        let taps = &self.taps[0..(TP_TAPS * 3) as usize];
        let mut p0 = 0.0f32;
        let mut p1 = 0.0f32;
        let mut p2 = 0.0f32;
        for j in 0..TP_TAPS as usize {
            let s = window[j];
            p0 += s * taps[j];
            p1 += s * taps[TP_TAPS as usize + j];
            p2 += s * taps[TP_TAPS as usize * 2 + j];
        }
        let peak = window[(TP_TAPS - TP_DELAY - 1) as usize].abs();
        peak.max(p0.abs().max(p1.abs().max(p2.abs())))
    }
}

impl Default for TruePeak {
    fn default() -> Self {
        Self::new()
    }
}

/// Streaming momentary / short-term / integrated loudness. No allocation after `new`.
/// Integrated uses a 0.1 LU histogram; `retake.checks` computes the exact gated value.
#[derive(Clone, Debug)]
pub struct LoudnessMeter {
    left: KWeight,
    right: KWeight,
    acc: f64,
    count: u64,
    hops: Vec<f64>,
    filled: u64,
    at: u64,
    bin_energy: Vec<f64>,
    bin_count: Vec<u64>,
    pub momentary: f32,
    pub short_term: f32,
    pub integrated: f32,
}

const HOP: u64 = 4800;
const HOPS: u64 = 30;
const BINS: u64 = 1000;

impl LoudnessMeter {
    pub fn new() -> Self {
        Self {
            left: KWeight::new(),
            right: KWeight::new(),
            acc: 0.0,
            count: 0,
            hops: vec![0.0f64; HOPS as usize],
            filled: 0,
            at: 0,
            bin_energy: vec![0.0f64; BINS as usize],
            bin_count: vec![0u64; BINS as usize],
            momentary: OFF_DB,
            short_term: OFF_DB,
            integrated: OFF_DB,
        }
    }

    pub fn reset_integrated(&mut self) {
        for i in 0..BINS as usize {
            self.bin_energy[i] = 0.0;
            self.bin_count[i] = 0;
        }
        self.integrated = OFF_DB;
    }

    pub fn push(&mut self, l: f32, r: f32) {
        let a = self.left.step(l as f64);
        let b = self.right.step(r as f64);
        self.acc += a * a + b * b;
        self.count += 1;
        if self.count == HOP {
            self.hop();
        }
    }

    fn mean(&self, n: u64) -> f64 {
        let mut sum = 0.0f64;
        for i in 0..n {
            sum += self.hops[((self.at + HOPS - 1 - i) % HOPS) as usize];
        }
        sum / n as f64
    }

    fn hop(&mut self) {
        self.hops[self.at as usize] = self.acc / HOP as f64;
        self.at = (self.at + 1) % HOPS;
        self.acc = 0.0;
        self.count = 0;
        if self.filled < HOPS {
            self.filled += 1;
        }
        if self.filled < 4 {
            return;
        }
        let block = self.mean(4);
        self.momentary = energy_to_lufs(block);
        self.short_term = energy_to_lufs(self.mean(self.filled));
        if self.momentary <= -70.0 {
            return;
        }
        let bin = (((self.momentary + 70.0) * 10.0) as u64).min(BINS - 1);
        self.bin_energy[bin as usize] += block;
        self.bin_count[bin as usize] += 1;
        let mut sum = 0.0f64;
        let mut n = 0u64;
        for i in 0..BINS as usize {
            sum += self.bin_energy[i];
            n += self.bin_count[i];
        }
        let gate = energy_to_lufs(sum / n as f64) - 10.0;
        let first = if gate <= -70.0 {
            0u64
        } else {
            (((gate + 70.0) * 10.0) as u64).min(BINS - 1)
        };
        let mut kept = 0.0f64;
        let mut kn = 0u64;
        for i in first as usize..BINS as usize {
            kept += self.bin_energy[i];
            kn += self.bin_count[i];
        }
        self.integrated = if kn == 0 {
            OFF_DB
        } else {
            energy_to_lufs(kept / kn as f64)
        };
    }
}

impl Default for LoudnessMeter {
    fn default() -> Self {
        Self::new()
    }
}

/// Linear true peak (4x) of interleaved stereo.
pub fn true_peak(samples: &[f32]) -> f32 {
    let mut left = TruePeak::new();
    let mut right = TruePeak::new();
    let frames = samples.len() as u64 / 2;
    let mut peak = 0.0f32;
    for i in 0..frames + TP_TAPS {
        let mut l = 0.0f32;
        let mut r = 0.0f32;
        if i < frames {
            l = samples[(i * 2) as usize];
            r = samples[(i * 2 + 1) as usize];
        }
        peak = peak.max(left.push(l).max(right.push(r)));
    }
    peak
}
