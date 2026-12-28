//! Single audio producer, UI consumer. Keep a second window of headroom so the
//! producer can continue to write while the UI reads the last complete window.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};

use crate::controls::OFF_DB;
use crate::live::Mixer;
use crate::measure::gain_to_db;

const FFT_N: u64 = 4096;
const RING: u64 = FFT_N * 2;
pub const SPECTRUM_BINS: u64 = 120;

pub(crate) struct Monitor {
    pub enabled: AtomicBool,
    pub end: AtomicU64,
    samples: Vec<AtomicU32>,
    levels: Vec<AtomicU32>,
}

impl Monitor {
    pub(crate) fn new() -> Self {
        let mut samples = Vec::with_capacity((RING * 2) as usize);
        for _ in 0..RING * 2 {
            samples.push(AtomicU32::new(0));
        }
        let mut levels = Vec::with_capacity(11);
        for _ in 0..11u64 {
            levels.push(AtomicU32::new(0));
        }
        Self {
            enabled: AtomicBool::new(false),
            end: AtomicU64::new(0),
            samples,
            levels,
        }
    }

    pub(crate) fn publish(&self, m: &Mixer, out: &[f32]) {
        let end = self.end.load(Ordering::Relaxed);
        let n = out.len() as u64 / 2;
        for i in 0..n {
            let j = (((end + i) % RING) * 2) as usize;
            crate::live::put(&self.samples[j], out[(2 * i) as usize]);
            crate::live::put(&self.samples[j + 1], out[(2 * i + 1) as usize]);
        }
        let o = &m.fx.ott;
        for i in 0..3u64 {
            let gain = if o.depth.cur > 0.0 && o.bands[i as usize].det.env > 0.00001 {
                gain_to_db(
                    1.0 + o.depth.cur
                        * (crate::measure::db_to_gain(o.bands[i as usize].reduction) - 1.0),
                )
            } else {
                0.0
            };
            crate::live::put(&self.levels[i as usize], gain);
        }
        // Hold brief reductions and peaks long enough to see between UI frames.
        let release = n as f32 / 48000.0 * 36.0;
        let values: [f32; 7] = [
            m.block.comp,
            m.limiter.reduction,
            m.block.clip,
            m.block.finish_in,
            m.block.limiter_in,
            m.block.send,
            m.block.wet,
        ];
        for i in 0..7u64 {
            let db = gain_to_db(values[i as usize]);
            let old = if end == 0 {
                db
            } else {
                crate::live::take(&self.levels[(i + 3) as usize])
            };
            crate::live::put(
                &self.levels[(i + 3) as usize],
                if i < 3 {
                    db.min(old + release)
                } else {
                    db.max(old - release)
                },
            );
        }
        crate::live::put(&self.levels[10], gain_to_db(m.fx.comp.det.env));
        self.end.store(end + n, Ordering::Release);
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct BlockLevels {
    pub comp: f32,
    pub clip: f32,
    pub limiter_in: f32,
    pub send: f32,
    pub wet: f32,
    pub finish_in: f32,
}

impl Default for BlockLevels {
    fn default() -> Self {
        Self {
            comp: 1.0,
            clip: 1.0,
            limiter_in: 0.0,
            send: 0.0,
            wet: 0.0,
            finish_in: 0.0,
        }
    }
}

#[derive(Clone, Debug)]
pub struct RackMeters {
    pub bands: [f32; 3],
    pub comp: f32,
    pub limiter: f32,
    pub clip: f32,
    pub detector: f32,
    pub before: f32,
    pub after: f32,
    pub send: f32,
    pub wet: f32,
    pub spectrum: [f32; 120],
}

impl Default for RackMeters {
    fn default() -> Self {
        Self {
            bands: [0.0; 3],
            comp: 0.0,
            limiter: 0.0,
            clip: 0.0,
            detector: OFF_DB,
            before: OFF_DB,
            after: OFF_DB,
            send: OFF_DB,
            wet: OFF_DB,
            spectrum: [OFF_DB; 120],
        }
    }
}

/// Hann-windowed FFT on the UI thread only. Pack left and right as real and
/// imaginary parts. Summing both mirror bins preserves anti-phase content.
pub(crate) fn read_rack(monitor: &Monitor, meters: &mut RackMeters) {
    let end = monitor.end.load(Ordering::Acquire);
    if end == 0 {
        return;
    }
    for i in 0..3usize {
        meters.bands[i] = crate::live::take(&monitor.levels[i]);
    }
    meters.comp = crate::live::take(&monitor.levels[3]);
    meters.limiter = crate::live::take(&monitor.levels[4]);
    meters.clip = crate::live::take(&monitor.levels[5]);
    meters.detector = crate::live::take(&monitor.levels[10]);
    meters.before = crate::live::take(&monitor.levels[6]);
    meters.after = crate::live::take(&monitor.levels[7]);
    meters.send = crate::live::take(&monitor.levels[8]);
    meters.wet = crate::live::take(&monitor.levels[9]);
    let mut re = vec![0.0f32; FFT_N as usize];
    let mut im = vec![0.0f32; FFT_N as usize];
    let mut j = 0u64;
    for i in 0..FFT_N {
        let k = (((end + RING - FFT_N + i) % RING) * 2) as usize;
        let win = if end + i < FFT_N {
            0.0
        } else {
            0.5 - 0.5 * (2.0 * std::f32::consts::PI * i as f32 / FFT_N as f32).cos()
        };
        re[j as usize] = crate::live::take(&monitor.samples[k]) * win;
        im[j as usize] = crate::live::take(&monitor.samples[k + 1]) * win;
        let mut bit = FFT_N / 2;
        while bit > 0 && j >= bit {
            j -= bit;
            bit /= 2;
        }
        j += bit;
    }
    let mut half = 1u64;
    while half < FFT_N {
        for i in 0..half {
            let angle = -std::f32::consts::PI * i as f32 / half as f32;
            let x = angle.cos();
            let y = angle.sin();
            let mut k = i;
            while k < FFT_N {
                let b = (k + half) as usize;
                let u = x * re[b] - y * im[b];
                let v = y * re[b] + x * im[b];
                re[b] = re[k as usize] - u;
                im[b] = im[k as usize] - v;
                re[k as usize] += u;
                im[k as usize] += v;
                k += half * 2;
            }
        }
        half *= 2;
    }
    for i in 0..SPECTRUM_BINS {
        let hz = 20.0 * 1000.0f32.powf(i as f32 / 119.0);
        let bin = hz * FFT_N as f32 / 48000.0;
        let lo = (bin * 0.9716).round() as u64;
        let hi = (bin * 1.0292).round() as u64;
        let mut power = 0.0f32;
        for k in lo..=hi {
            let b = FFT_N - k;
            power = power.max(
                re[k as usize] * re[k as usize]
                    + im[k as usize] * im[k as usize]
                    + re[b as usize] * re[b as usize]
                    + im[b as usize] * im[b as usize],
            );
        }
        let db = gain_to_db(2.0 * power.sqrt() / FFT_N as f32);
        meters.spectrum[i as usize] = db.max(meters.spectrum[i as usize] - 2.0);
    }
}
