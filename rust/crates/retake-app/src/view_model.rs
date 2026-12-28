//! Timeline geometry, waveform peaks, and clock text.

use retake_song::SAMPLE_RATE;

pub const PEAK_HZ: f32 = 500.0;
pub const NAME_W: f32 = 0.0;

#[derive(Clone, Copy, Debug)]
pub struct Span {
    pub t0: f32,
    pub dur: f32,
}

impl Span {
    pub fn fit(song_s: f32) -> Self {
        Self {
            t0: 0.0,
            dur: song_s.max(0.5),
        }
    }

    pub fn x(self, t: f32, width: f32) -> f32 {
        (t - self.t0) / self.dur.max(0.001) * width
    }

    pub fn time(self, x: f32, width: f32) -> f32 {
        self.t0 + x / width.max(1.0) * self.dur
    }
}

pub fn zoom_at(s: Span, factor: f32, frac: f32, song_s: f32) -> Span {
    if song_s <= 0.0 {
        return Span {
            t0: 0.0,
            dur: s.dur.max(0.5),
        };
    }
    let min_dur = 0.5f32.min(song_s);
    let dur = (s.dur * factor).clamp(min_dur, song_s);
    let t = s.t0 + frac * s.dur;
    Span {
        t0: (t - frac * dur).clamp(0.0, (song_s - dur).max(0.0)),
        dur,
    }
}

pub fn pan_by(s: Span, seconds: f32, song_s: f32) -> Span {
    Span {
        t0: (s.t0 + seconds).clamp(0.0, (song_s - s.dur).max(0.0)),
        dur: s.dur,
    }
}

pub fn clock_text(seconds: f32) -> String {
    let s = seconds.max(0.0);
    let m = (s / 60.0).floor() as u64;
    let rest = s - (m as f32) * 60.0;
    format!("{m}:{rest:05.2}")
}

pub fn bar_text(tempo: f64, beats_per_bar: u64, seconds: f32) -> String {
    let beat_s = 60.0 / tempo.max(1.0);
    let beats = seconds as f64 / beat_s;
    let bar = (beats / beats_per_bar.max(1) as f64).floor() as u64 + 1;
    let beat = (beats % beats_per_bar.max(1) as f64).floor() as u64 + 1;
    format!("{bar}.{beat}")
}

/// Peak envelope of interleaved stereo audio, `PEAK_HZ` values per second.
pub fn peaks_of(samples: &[f32]) -> Vec<f32> {
    let frames = samples.len() / 2;
    if frames == 0 {
        return Vec::new();
    }
    let hop = ((SAMPLE_RATE as f32) / PEAK_HZ).round().max(1.0) as usize;
    let mut out = Vec::with_capacity(frames / hop + 1);
    let mut i = 0usize;
    while i < frames {
        let end = (i + hop).min(frames);
        let mut peak = 0.0f32;
        for f in i..end {
            peak = peak.max(samples[f * 2].abs()).max(samples[f * 2 + 1].abs());
        }
        out.push(peak);
        i = end;
    }
    out
}

pub fn column_peak(peaks: &[f32], t: f32, dur: f32) -> f32 {
    if peaks.is_empty() || dur <= 0.0 {
        return 0.0;
    }
    let a = ((t * PEAK_HZ).floor() as isize).max(0) as usize;
    let b = (((t + dur) * PEAK_HZ).ceil() as usize).min(peaks.len());
    let mut peak = 0.0f32;
    for i in a..b.max(a + 1).min(peaks.len()) {
        peak = peak.max(peaks[i]);
    }
    peak
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zoom_keeps_the_focus_time() {
        let span = Span { t0: 0.0, dur: 8.0 };
        let next = zoom_at(span, 0.5, 0.5, 8.0);
        assert!((next.dur - 4.0).abs() < 0.001);
        assert!((next.t0 - 2.0).abs() < 0.001);
    }

    #[test]
    fn peaks_follow_the_loudest_sample() {
        let mut samples = vec![0.0f32; 192 * 2];
        samples[10] = 0.4;
        samples[96 * 2 + 1] = -0.8;
        let peaks = peaks_of(&samples);
        assert!(peaks.len() >= 2);
        assert!(peaks[0] >= 0.4);
        assert!(peaks[1] >= 0.8);
    }
}
