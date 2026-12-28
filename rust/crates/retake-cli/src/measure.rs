//! Load a render and measure the marked range.

use std::collections::HashMap;
use std::path::Path;

use retake_checks::{integrated_loudness, true_peak_db};
use retake_mixer::OFF_DB;
use retake_song::{load_render, read_f32, Events, Mark};

use crate::text::{line, stop, Stop};

/// One lane of a render, read from its folder.
#[derive(Clone, Debug)]
pub struct LaneAudio {
    pub id: String,
    pub samples: Vec<f32>,
}

pub fn load_lanes(cache: &str) -> Result<Vec<LaneAudio>, Stop> {
    let info = load_render(cache).map_err(|_| {
        stop(format!(
            "the render in {} is unreadable; delete the cache folder",
            line(cache)
        ))
    })?;
    let mut out = Vec::new();
    for l in info.lanes {
        if l.file != format!("{}.f32", l.id) || l.id.contains('/') || l.id.contains('.') {
            return Err(stop("render.json names a file outside its folder"));
        }
        let samples = read_f32(&Path::new(cache).join(&l.file).to_string_lossy()).map_err(|_| {
            stop(format!(
                "the render in {} is unreadable; delete the cache folder",
                line(cache)
            ))
        })?;
        out.push(LaneAudio {
            id: l.id,
            samples,
        });
    }
    Ok(out)
}

fn round2(x: f64) -> f64 {
    (x * 100.0).round() / 100.0
}

/// Loudness and true peak of the dry sum of the marked lanes in the range, and how long each
/// marked sound rings.
pub fn measure(mark: &Mark, lanes: &[LaneAudio], events: &Events) -> HashMap<String, f64> {
    let mut out = HashMap::new();
    if mark.range.seconds.len() != 2 || lanes.is_empty() {
        return out;
    }
    let frames = (lanes[0].samples.len() / 2) as u64;
    let from = mark.range.seconds[0].frames().min(frames);
    let to = mark.range.seconds[1].frames().max(from + 1).min(frames);
    let wide = to.max(from + 19200).min(frames);
    let mut sum = vec![0.0f32; ((wide - from) * 2) as usize];
    for l in lanes {
        if !mark.lanes.is_empty() && !mark.lanes.iter().any(|id| id == &l.id) {
            continue;
        }
        for i in 0..sum.len() {
            let at = (from * 2) as usize + i;
            if at < l.samples.len() {
                sum[i] += l.samples[at];
            }
        }
    }
    let loudness = integrated_loudness(&sum);
    if loudness > OFF_DB {
        out.insert("loudness".into(), round2(loudness as f64));
    }
    let peak_len = ((to - from) * 2) as usize;
    let peak_slice = if peak_len <= sum.len() {
        &sum[..peak_len]
    } else {
        &sum[..]
    };
    let peak = true_peak_db(peak_slice);
    if peak > OFF_DB {
        out.insert("peak".into(), round2(peak as f64));
    }
    for e in &events.events {
        if !mark.lanes.is_empty() && !mark.lanes.iter().any(|id| id == &e.lane) {
            continue;
        }
        if !(e.start_frame < to && e.end_frame > from) {
            continue;
        }
        if let Some(r) = e.ring_s {
            let key = format!("{}_tail_s", e.sound);
            let longest = out.get(&key).copied().unwrap_or(0.0).max(round2(r));
            out.insert(key, longest);
        }
    }
    out
}
