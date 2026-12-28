//! Offline "render the mix" on the same graph, and WAV output.

use std::fs;
use std::io::{self, Write};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::controls::{SAMPLE_RATE, OFF_DB};
use crate::dsp::LIMITER_LATENCY;
use crate::live::{
    prime_borrowed, process_borrowed_primed, run_chunk_sets, Controls, LaneSet, Mixer, CHUNK,
};
use crate::measure::LoudnessMeter;
use crate::state::MixerState;

/// The mix of `lanes` with `state`: `frames + tail` stereo frames, limiter delay removed.
pub fn render_mix<S: AsRef<str>>(
    lanes: &LaneSet,
    state: &MixerState,
    lane_ids: &[S],
    tempo: f32,
    tail: u64,
) -> Vec<f32> {
    let total = lanes.frames + tail;
    if total == 0 {
        return Vec::new();
    }
    let controls = Controls::new();
    controls.apply(state, lane_ids);
    controls.set_tempo(tempo);
    let mut mixer = Mixer::new(LaneSet::empty());
    controls.play();
    mixer.start_at(&controls, 0);
    prime_borrowed(&mut mixer, &controls, total);
    let empty_set = LaneSet::empty();
    let empty_live: &[f32] = &[];
    let mut scratch = vec![0.0f32; (CHUNK * 2) as usize];
    let mut skip = LIMITER_LATENCY;
    while skip > 0 {
        let n = CHUNK.min(skip);
        run_chunk_sets(
            &mut mixer,
            &controls,
            lanes,
            total,
            &empty_set,
            0,
            None,
            empty_live,
            &mut scratch[..(n * 2) as usize],
        );
        skip -= n;
    }
    let mut out = vec![0.0f32; (total * 2) as usize];
    process_borrowed_primed(
        &mut mixer,
        &controls,
        lanes,
        total,
        &empty_set,
        empty_live,
        &mut out,
    );
    out
}

/// Streams `lanes` through the mix graph in fixed chunks without cloning lane buffers or
/// allocating a full-song stereo mix, computing waveform peaks and integrated LUFS.
/// When `check_cancel` is true, aborts early and returns `None` if `rev != want_rev`.
fn measure_mix_stream_inner<S: AsRef<str>>(
    lanes: &LaneSet,
    state: &MixerState,
    lane_ids: &[S],
    tempo: f32,
    peaks_per_sec: u64,
    check_cancel: bool,
    rev: &AtomicU64,
    want_rev: u64,
) -> Option<(Vec<f32>, f32)> {
    let total = lanes.frames;
    if total == 0 {
        return Some((Vec::new(), OFF_DB));
    }
    let step = 1u64.max(SAMPLE_RATE / peaks_per_sec.max(1));
    let controls = Controls::new();
    controls.apply(state, lane_ids);
    controls.set_tempo(tempo);
    let mut mixer = Mixer::new(LaneSet::empty());
    controls.play();
    mixer.start_at(&controls, 0);
    prime_borrowed(&mut mixer, &controls, total);
    let empty_set = LaneSet::empty();
    let empty_live: &[f32] = &[];
    let mut meter = LoudnessMeter::new();
    let mut peaks = Vec::with_capacity((total / step + 1) as usize);
    let mut buf = vec![0.0f32; (CHUNK * 2) as usize];
    let mut skip = LIMITER_LATENCY;
    while skip > 0 {
        if check_cancel && rev.load(Ordering::Acquire) != want_rev {
            return None;
        }
        let n = CHUNK.min(skip);
        run_chunk_sets(
            &mut mixer,
            &controls,
            lanes,
            total,
            &empty_set,
            0,
            None,
            empty_live,
            &mut buf[..(n * 2) as usize],
        );
        skip -= n;
    }
    let mut best = 0.0f32;
    let mut in_bin = 0u64;
    let mut done = 0u64;
    while done < total {
        if check_cancel && rev.load(Ordering::Acquire) != want_rev {
            return None;
        }
        let n = CHUNK.min(total - done);
        run_chunk_sets(
            &mut mixer,
            &controls,
            lanes,
            total,
            &empty_set,
            0,
            None,
            empty_live,
            &mut buf[..(n * 2) as usize],
        );
        for i in 0..n as usize {
            let l = buf[i * 2];
            let r = buf[i * 2 + 1];
            meter.push(l, r);
            best = best.max(l.abs().max(r.abs()));
            in_bin += 1;
            if in_bin == step {
                peaks.push(best);
                best = 0.0;
                in_bin = 0;
            }
        }
        done += n;
    }
    Some((peaks, meter.integrated))
}

/// Zero-clone streaming waveform peaks (`peaks_per_sec`, e.g. 500 -> 2 ms / 96 frames) and integrated LUFS.
pub fn measure_mix_stream<S: AsRef<str>>(
    lanes: &LaneSet,
    state: &MixerState,
    lane_ids: &[S],
    tempo: f32,
    peaks_per_sec: u64,
) -> (Vec<f32>, f32) {
    let dummy = AtomicU64::new(0);
    match measure_mix_stream_inner(lanes, state, lane_ids, tempo, peaks_per_sec, false, &dummy, 0) {
        Some(res) => res,
        None => (Vec::new(), OFF_DB),
    }
}

/// Cancellable zero-clone streaming waveform peaks and integrated LUFS.
/// Returns `None` as soon as `rev.load(Acquire) != want_rev`.
pub fn measure_mix_stream_cancel<S: AsRef<str>>(
    lanes: &LaneSet,
    state: &MixerState,
    lane_ids: &[S],
    tempo: f32,
    peaks_per_sec: u64,
    rev: &AtomicU64,
    want_rev: u64,
) -> Option<(Vec<f32>, f32)> {
    measure_mix_stream_inner(
        lanes,
        state,
        lane_ids,
        tempo,
        peaks_per_sec,
        true,
        rev,
        want_rev,
    )
}

/// A 32-bit float stereo WAV file.
pub fn wav_bytes(samples: &[f32]) -> Vec<u8> {
    let data = samples.len() * 4;
    let mut b = Vec::with_capacity(data + 44);
    b.extend_from_slice(b"RIFF");
    b.extend_from_slice(&((data + 36) as u32).to_le_bytes());
    b.extend_from_slice(b"WAVEfmt ");
    b.extend_from_slice(&16u32.to_le_bytes());
    b.extend_from_slice(&3u16.to_le_bytes()); // IEEE float
    b.extend_from_slice(&2u16.to_le_bytes());
    b.extend_from_slice(&(SAMPLE_RATE as u32).to_le_bytes());
    b.extend_from_slice(&((SAMPLE_RATE * 8) as u32).to_le_bytes());
    b.extend_from_slice(&8u16.to_le_bytes());
    b.extend_from_slice(&32u16.to_le_bytes());
    b.extend_from_slice(b"data");
    b.extend_from_slice(&(data as u32).to_le_bytes());
    for x in samples {
        b.extend_from_slice(&x.to_bits().to_le_bytes());
    }
    b
}

pub fn write_wav(path: &str, samples: &[f32]) -> io::Result<()> {
    let bytes = wav_bytes(samples);
    let dir = Path::new(path)
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_default();
    if !dir.as_os_str().is_empty() {
        fs::create_dir_all(&dir)?;
    }
    let tmp = format!("{path}.tmp");
    {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(&bytes)?;
        f.sync_all()?;
    }
    fs::rename(&tmp, path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        e
    })?;
    Ok(())
}
