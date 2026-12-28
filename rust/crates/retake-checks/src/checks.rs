//! Measurements of rendered audio and of the mixer. Audio is 48 kHz interleaved stereo f32.
//! Every check returns a result with one plain sentence.

use retake_mixer::{
    energy_to_lufs, find_control, gain_to_db, true_peak, Entry, KWeight, MixerState, Scope, OFF_DB,
};

const RATE: u64 = 48000;

pub struct CheckResult {
    /// Stable id: "loudness", "true_peak", "clipping", "broken_numbers", "silence", "tail", "held".
    pub name: String,
    pub passed: bool,
    /// The measured number; its unit is in the sentence.
    pub value: f32,
    pub sentence: String,
}

fn result(name: &str, passed: bool, value: f32, sentence: String) -> CheckResult {
    CheckResult {
        name: name.to_string(),
        passed,
        value,
        sentence,
    }
}

fn one_decimal(v: f32) -> String {
    let n = (v * 10.0).round() as i64;
    let mut out = if n < 0 { String::from("-") } else { String::new() };
    let a = if n < 0 { -n } else { n };
    out.push_str(&(a / 10).to_string());
    out.push('.');
    out.push_str(&(a % 10).to_string());
    out
}

fn at_time(frame: u64) -> String {
    format!("{} s", one_decimal(frame as f32 / 48000.0))
}

/// Integrated loudness in LUFS, ITU-R BS.1770-4: K-weighting, 400 ms blocks with 75% overlap,
/// gates at -70 LUFS and 10 LU below. `mixer.OFF_DB` for silence or less than 400 ms.
pub fn integrated_loudness(samples: &[f32]) -> f32 {
    let frames = samples.len() as u64 / 2;
    let hop = RATE / 10;
    let mut left = KWeight::new();
    let mut right = KWeight::new();
    let mut hops: Vec<f64> = Vec::new();
    let mut acc = 0.0f64;
    for i in 0..frames {
        let l = left.step(samples[(i * 2) as usize] as f64);
        let r = right.step(samples[(i * 2 + 1) as usize] as f64);
        acc = acc + l * l + r * r;
        if (i + 1) % hop == 0 {
            hops.push(acc / hop as f64);
            acc = 0.0;
        }
    }
    let mut blocks: Vec<f64> = Vec::new();
    for i in 3..(hops.len() as u64).max(3) {
        blocks.push(
            (hops[(i - 3) as usize] + hops[(i - 2) as usize] + hops[(i - 1) as usize] + hops[i as usize])
                / 4.0,
        );
    }
    let absolute = gated_mean(&blocks, -70.0);
    gated_mean_lufs(&blocks, (energy_to_lufs(absolute) - 10.0).max(-70.0))
}

fn gated_mean(blocks: &[f64], gate: f32) -> f64 {
    let mut sum = 0.0f64;
    let mut n = 0u64;
    for &b in blocks {
        if energy_to_lufs(b) > gate {
            sum = sum + b;
            n = n + 1;
        }
    }
    if n == 0 {
        0.0
    } else {
        sum / n as f64
    }
}

fn gated_mean_lufs(blocks: &[f64], gate: f32) -> f32 {
    energy_to_lufs(gated_mean(blocks, gate))
}

/// Informs; fails only when there is nothing to hear.
pub fn check_loudness(samples: &[f32]) -> CheckResult {
    let l = integrated_loudness(samples);
    if l <= OFF_DB {
        return result(
            "loudness",
            false,
            l,
            "There is no measurable sound.".to_string(),
        );
    }
    result(
        "loudness",
        true,
        l,
        format!("The loudness is {} LUFS.", one_decimal(l)),
    )
}

/// Peak between the samples (4x oversampling) in dBTP.
pub fn true_peak_db(samples: &[f32]) -> f32 {
    gain_to_db(true_peak(samples))
}

pub fn check_true_peak(samples: &[f32], ceiling_db: f32) -> CheckResult {
    let p = true_peak_db(samples);
    let ok = p <= ceiling_db + 0.001;
    let said = if p <= OFF_DB {
        "The audio is silent.".to_string()
    } else if ok {
        format!(
            "The true peak is {} dB, under the {} dB limit.",
            one_decimal(p),
            one_decimal(ceiling_db)
        )
    } else {
        format!(
            "The true peak is {} dB, over the {} dB limit.",
            one_decimal(p),
            one_decimal(ceiling_db)
        )
    };
    result("true_peak", ok, p, said)
}

/// Counts samples at or beyond full scale.
pub fn check_clipping(samples: &[f32]) -> CheckResult {
    let mut count = 0u64;
    let mut first = 0u64;
    for i in 0..samples.len() as u64 {
        if samples[i as usize].abs() >= 1.0 {
            if count == 0 {
                first = i / 2;
            }
            count = count + 1;
        }
    }
    let said = if count == 0 {
        "Nothing clips.".to_string()
    } else {
        format!("{} samples clip, the first at {}.", count, at_time(first))
    };
    result("clipping", count == 0, count as f32, said)
}

/// NaN and infinity.
pub fn check_broken_numbers(samples: &[f32]) -> CheckResult {
    let mut count = 0u64;
    let mut first = 0u64;
    for i in 0..samples.len() as u64 {
        if !samples[i as usize].is_finite() {
            if count == 0 {
                first = i / 2;
            }
            count = count + 1;
        }
    }
    let said = if count == 0 {
        "All samples are valid numbers.".to_string()
    } else {
        format!(
            "{} samples are not numbers, the first at {}.",
            count,
            at_time(first)
        )
    };
    result("broken_numbers", count == 0, count as f32, said)
}

fn mean_square(x: &[f32], from: u64, to: u64) -> f64 {
    let mut sum = 0.0f64;
    for i in from * 2..(to * 2).min(x.len() as u64) {
        sum = sum + x[i as usize] as f64 * x[i as usize] as f64;
    }
    sum / ((to - from) * 2) as f64
}

/// Silence where there was sound: 100 ms windows above -60 dBFS before and below -70 dBFS after.
/// `value` is the number of seconds lost.
pub fn check_silence(before: &[f32], after: &[f32]) -> CheckResult {
    let window = RATE / 10;
    let frames = before.len() as u64 / 2;
    let mut lost = 0u64;
    let mut first = 0u64;
    let mut at = 0u64;
    while at < frames {
        let end = (at + window).min(frames);
        if mean_square(before, at, end) > 0.000001 && mean_square(after, at, end) < 0.0000001 {
            if lost == 0 {
                first = at;
            }
            lost = lost + (end - at);
        }
        at = end;
    }
    let seconds = lost as f32 / 48000.0;
    let said = if lost == 0 {
        "Everything that sounded still sounds.".to_string()
    } else {
        format!(
            "{} s of sound is now silent, starting at {}.",
            one_decimal(seconds),
            at_time(first)
        )
    };
    result("silence", lost == 0, seconds, said)
}

/// How long an event still sounds after `end_frame`: until the last sample within 40 dB of the
/// event's peak (never below -60 dBFS). Use the dry lane; search stops at `until_frame`.
pub fn tail_seconds(samples: &[f32], start_frame: u64, end_frame: u64, until_frame: u64) -> f32 {
    let frames = samples.len() as u64 / 2;
    let stop = until_frame.min(frames);
    let mut peak = 0.0f32;
    for i in start_frame * 2..(end_frame * 2).min(samples.len() as u64) {
        peak = peak.max(samples[i as usize].abs());
    }
    let floor = (peak * 0.01).max(0.001);
    let mut last = end_frame;
    for i in end_frame..stop {
        if samples[(i * 2) as usize].abs() >= floor || samples[(i * 2 + 1) as usize].abs() >= floor {
            last = i + 1;
        }
    }
    (last - end_frame) as f32 / 48000.0
}

pub fn check_tail(
    samples: &[f32],
    start_frame: u64,
    end_frame: u64,
    until_frame: u64,
    limit_s: f32,
) -> CheckResult {
    let t = tail_seconds(samples, start_frame, end_frame, until_frame);
    let ok = t <= limit_s;
    let said = if ok {
        format!(
            "The tail lasts {} s, within {} s.",
            one_decimal(t),
            one_decimal(limit_s)
        )
    } else {
        format!(
            "The tail lasts {} s, longer than {} s.",
            one_decimal(t),
            one_decimal(limit_s)
        )
    };
    result("tail", ok, t, said)
}

/// Every value a person set by hand must be exactly as they left it. `value` counts violations.
pub fn check_held(before: &MixerState, after: &MixerState) -> CheckResult {
    let mut count = 0u64;
    let mut held = 0u64;
    let mut first = String::new();
    for key in before.master.keys() {
        if let Some(w) = before.master.get(key) {
            if w.held {
                held = held + 1;
                if !same(*w, after.master.get(key).copied()) {
                    if count == 0 {
                        first = format!(
                            "The master {} was held at {} and changed.",
                            key,
                            value_text(Scope::Master, key, w.value)
                        );
                    }
                    count = count + 1;
                }
            }
        }
    }
    for lane in before.lanes.keys() {
        if let Some(strip) = before.lanes.get(lane) {
            for key in strip.keys() {
                if let Some(w) = strip.get(key) {
                    if w.held {
                        held = held + 1;
                        let now: Option<Entry> =
                            after.lanes.get(lane).and_then(|s| s.get(key).copied());
                        if !same(*w, now) {
                            if count == 0 {
                                first = format!(
                                    "The {} {} was held at {} and changed.",
                                    lane,
                                    key,
                                    value_text(Scope::Lane, key, w.value)
                                );
                            }
                            count = count + 1;
                        }
                    }
                }
            }
        }
    }
    let said = if count == 0 {
        format!("All {} values you set by hand are unchanged.", held)
    } else {
        first
    };
    result("held", count == 0, count as f32, said)
}

fn same(was: Entry, now: Option<Entry>) -> bool {
    if let Some(n) = now {
        n.held && n.value.to_bits() == was.value.to_bits()
    } else {
        false
    }
}

fn value_text(scope: Scope, key: &str, value: f32) -> String {
    if let Some(c) = find_control(scope, key) {
        c.spec().format(value)
    } else {
        one_decimal(value)
    }
}

/// The audio contract of a new take against the one it replaces.
pub fn check_audio(before: &[f32], after: &[f32], ceiling_db: f32) -> Vec<CheckResult> {
    vec![
        check_broken_numbers(after),
        check_clipping(after),
        check_silence(before, after),
        check_true_peak(after, ceiling_db),
        check_loudness(after),
    ]
}
