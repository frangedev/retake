use std::collections::{HashMap, HashSet};
use std::path::Path;

use rayon::prelude::*;
use retake_song::{
    load_song, save_curves, save_events, save_render, write_f32, Curves, Event, Events, Loaded,
    RenderInfo, RenderLane, SongError, SAMPLE_RATE,
};

use crate::curves::{curves_of, symbol_line, trace_line};
use crate::dsp::{SvfCoeff, SvfState};
use crate::events::{clips, plan, Hit};
use crate::voice::{ControlCursor, ControlLane, Kit, Sound, SoundInfo, Trigger, TRACE_EVERY};

/// Time after the last bar in which tails ring out, in frames.
pub const TAIL_FRAMES: u64 = 48000;
const FADE: u64 = 144;

/// A rendered note's hit index, how long it rings, how many frames it wrote, and its curves.
#[derive(Clone, Debug)]
pub struct Played {
    pub hit: u64,
    pub ring_s: f64,
    pub frames: u64,
    pub curves: Vec<retake_song::Curve>,
}

/// A rendered lane and what each of its notes did.
#[derive(Clone, Debug)]
pub struct Lane {
    pub audio: Vec<f32>,
    pub notes: Vec<Played>,
}

/// Renders one lane: its notes summed, in time order, into dry interleaved stereo.
pub fn render_lane<K: Kit>(kit: &K, hits: &[Hit], lane: &str, frames: u64) -> Vec<f32> {
    render_lane_rings(kit, hits, lane, frames).audio
}

fn ring(sound: &Sound, n: u64) -> f64 {
    let mut peak = 0.0f32;
    for i in 0..(n * 2) as usize {
        peak = peak.max(sound.samples[i].abs());
    }
    let floor = (peak * 0.01).max(0.0001);
    let mut last = n;
    while last > 0 {
        let idx = ((last - 1) * 2) as usize;
        if sound.samples[idx].abs() >= floor || sound.samples[idx + 1].abs() >= floor {
            break;
        }
        last -= 1;
    }
    last as f64 / 48000.0
}

fn apply_controls(sound: &mut Sound, controls: &[ControlLane], n: u64) {
    if controls.is_empty() || n == 0 {
        return;
    }
    let mut vol_i: Option<usize> = None;
    let mut exp_i: Option<usize> = None;
    let mut pan_i: Option<usize> = None;
    let mut cut_i: Option<usize> = None;
    let mut res_i: Option<usize> = None;
    for i in 0..controls.len() {
        let c = &controls[i];
        if c.cc == Some(7) || c.name == "volume" {
            vol_i = Some(i);
        } else if c.cc == Some(11) || c.name == "expression" {
            exp_i = Some(i);
        } else if c.cc == Some(10) || c.name == "pan" {
            pan_i = Some(i);
        } else if c.cc == Some(74) || c.name == "cutoff" {
            cut_i = Some(i);
        } else if c.cc == Some(71) || c.name == "resonance" {
            res_i = Some(i);
        }
    }
    if vol_i.is_none() && exp_i.is_none() && pan_i.is_none() && cut_i.is_none() {
        return;
    }

    let mut vol_cursor = vol_i
        .map(|k| ControlCursor::new(&controls[k]))
        .unwrap_or_default();
    let mut exp_cursor = exp_i
        .map(|k| ControlCursor::new(&controls[k]))
        .unwrap_or_default();
    let mut pan_cursor = pan_i
        .map(|k| ControlCursor::new(&controls[k]))
        .unwrap_or_default();
    let mut cut_cursor = cut_i
        .map(|k| ControlCursor::new(&controls[k]))
        .unwrap_or_default();
    let mut res_cursor = res_i
        .map(|k| ControlCursor::new(&controls[k]))
        .unwrap_or_default();

    let alpha = 1.0 - (-1.0f64 / (0.005 * 48000.0)).exp();
    let mut g_cur = 1.0;
    if let Some(k) = vol_i {
        g_cur *= controls[k].at(0.0).clamp(0.0, 1.0);
    }
    if let Some(k) = exp_i {
        g_cur *= controls[k].at(0.0).clamp(0.0, 1.0);
    }
    let mut pan_cur = pan_i
        .map(|k| controls[k].at(0.0).clamp(0.0, 1.0))
        .unwrap_or(0.5);
    let mut cut_cur = cut_i
        .map(|k| controls[k].at(0.0).clamp(0.0, 1.0))
        .unwrap_or(1.0);
    let mut res_cur = res_i
        .map(|k| controls[k].at(0.0).clamp(0.0, 1.0))
        .unwrap_or(0.0);

    let mut last_cut = cut_cur;
    let mut last_res = res_cur;
    let mut svf_coeff = if cut_i.is_some() {
        let hz0 = 80.0 * 225.0f64.powf(cut_cur);
        let q0 = 0.707 + res_cur * 5.0;
        SvfCoeff::new(hz0, q0)
    } else {
        SvfCoeff::default()
    };
    let mut sl = SvfState::default();
    let mut sr = SvfState::default();

    let mut last_pan = pan_cur;
    let pan_ang0 = pan_cur * (std::f64::consts::PI * 0.5);
    let mut pan_l = pan_ang0.cos() * 1.4142135623730951;
    let mut pan_r = pan_ang0.sin() * 1.4142135623730951;

    for i in 0..n {
        let t_s = i as f64 / 48000.0;
        let mut g_tgt = 1.0;
        if let Some(k) = vol_i {
            g_tgt *= vol_cursor.sample(&controls[k], t_s).clamp(0.0, 1.0);
        }
        if let Some(k) = exp_i {
            g_tgt *= exp_cursor.sample(&controls[k], t_s).clamp(0.0, 1.0);
        }
        g_cur += alpha * (g_tgt - g_cur);

        let mut l = sound.samples[(i * 2) as usize] as f64;
        let mut r = sound.samples[(i * 2 + 1) as usize] as f64;

        if let Some(k) = cut_i {
            let ct = cut_cursor.sample(&controls[k], t_s).clamp(0.0, 1.0);
            cut_cur += alpha * (ct - cut_cur);
            if let Some(rk) = res_i {
                let rt = res_cursor.sample(&controls[rk], t_s).clamp(0.0, 1.0);
                res_cur += alpha * (rt - res_cur);
            }
            if (cut_cur - last_cut).abs() > 1.0e-7 || (res_cur - last_res).abs() > 1.0e-7 {
                let hz = 80.0 * 225.0f64.powf(cut_cur);
                let q = 0.707 + res_cur * 5.0;
                svf_coeff = SvfCoeff::new(hz, q);
                last_cut = cut_cur;
                last_res = res_cur;
            }
            let wl = sl.run(svf_coeff, l).low;
            let wr = sr.run(svf_coeff, r).low;
            let wet_c = ((0.995 - cut_cur) / 0.035).clamp(0.0, 1.0);
            let wet_r = (res_cur / 0.02).clamp(0.0, 1.0);
            let wet = wet_c.max(wet_r);
            l = l + wet * (wl - l);
            r = r + wet * (wr - r);
        }

        if let Some(k) = pan_i {
            let pt = pan_cursor.sample(&controls[k], t_s).clamp(0.0, 1.0);
            pan_cur += alpha * (pt - pan_cur);
            if (pan_cur - last_pan).abs() > 1.0e-7 {
                let ang = pan_cur * (std::f64::consts::PI * 0.5);
                pan_l = ang.cos() * 1.4142135623730951;
                pan_r = ang.sin() * 1.4142135623730951;
                last_pan = pan_cur;
            }
            l *= pan_l;
            r *= pan_r;
        }

        l *= g_cur;
        r *= g_cur;
        sound.samples[(i * 2) as usize] = l as f32;
        sound.samples[(i * 2 + 1) as usize] = r as f32;
    }
}

fn control_curves(
    controls: &[ControlLane],
    existing: &[retake_song::Curve],
    event: &str,
    n: u64,
) -> Vec<retake_song::Curve> {
    if controls.is_empty() || n == 0 {
        return Vec::new();
    }
    let mut used = HashSet::new();
    for c in existing {
        used.insert(c.name.clone());
    }
    let mut out = Vec::new();
    for ctrl in controls {
        let name = if used.contains(&ctrl.name) {
            format!("midi_{}", ctrl.name)
        } else {
            ctrl.name.clone()
        };
        let mut frames = Vec::new();
        let mut values = Vec::new();
        let mut cur = ControlCursor::new(ctrl);
        let mut i = 0u64;
        while i < n {
            frames.push(i as u32);
            values.push(cur.sample(ctrl, i as f64 / 48000.0) as f32);
            if i + 1 == n {
                break;
            }
            i = (i + TRACE_EVERY).min(n - 1);
        }
        let unit = "";
        let points = crate::curves::reduce(&name, unit, &frames, &values, n);
        if !points.is_empty() {
            out.push(retake_song::Curve {
                event: event.to_string(),
                name,
                unit: unit.to_string(),
                source: String::new(),
                chord_note: None,
                points,
            });
        }
    }
    out
}

pub fn render_lane_rings<K: Kit>(kit: &K, hits: &[Hit], lane: &str, frames: u64) -> Lane {
    let mut notes = Vec::new();
    let mut out = vec![0.0f32; (frames * 2) as usize];
    let mine: Vec<u64> = (0..hits.len() as u64)
        .filter(|&i| hits[i as usize].event.lane == lane)
        .collect();
    for k in 0..mine.len() {
        let hit = &hits[mine[k] as usize];
        let start = hit.event.start_frame;
        if start >= frames {
            continue;
        }
        let mut limit = frames - start;
        if hit.mono {
            let mut j = k + 1;
            while j < mine.len() && hits[mine[j] as usize].event.start_frame <= start {
                j += 1;
            }
            if j < mine.len() {
                limit = limit.min(hits[mine[j] as usize].event.start_frame - start + 144);
            }
        }
        let trigger = if hit.trigger.max_frames > 0 && hit.trigger.max_frames <= limit {
            hit.trigger.clone()
        } else {
            Trigger {
                max_frames: limit,
                ..hit.trigger.clone()
            }
        };
        let mut sound = kit.play(trigger);
        let n = sound.frames().min(limit);
        apply_controls(&mut sound, &hit.trigger.controls, n);
        let mut curves = curves_of(&sound.traces, &hit.event.id, n);
        for cc in control_curves(&hit.trigger.controls, &curves, &hit.event.id, n) {
            curves.push(cc);
        }
        notes.push(Played {
            hit: mine[k],
            ring_s: ring(&sound, n),
            frames: n,
            curves,
        });
        let fade = n.min(FADE);
        for i in 0..n {
            let gain = if i + fade >= n {
                (n - 1 - i) as f32 / fade as f32
            } else {
                1.0
            };
            let at = ((start + i) * 2) as usize;
            out[at] += sound.samples[(i * 2) as usize] * gain;
            out[at + 1] += sound.samples[(i * 2 + 1) as usize] * gain;
        }
    }
    Lane { audio: out, notes }
}

fn locate_curves(dir: &str, infos: &[SoundInfo], hits: &[Hit], done: &mut [Lane]) -> Curves {
    let mut files: HashMap<String, Vec<String>> = HashMap::new();
    for info in infos {
        if files.contains_key(&info.file) {
            continue;
        }
        let path = Path::new(dir).join(&info.file);
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        files.insert(
            info.file.clone(),
            text.split('\n').map(|s| s.to_string()).collect(),
        );
    }
    let mut known: HashMap<String, String> = HashMap::new();
    let mut out = Curves::default();
    for lane in done.iter_mut() {
        for note in &mut lane.notes {
            let sound = hits[note.hit as usize].event.sound.clone();
            for curve in &mut note.curves {
                let key = format!("{sound}\n{}", curve.name);
                if !known.contains_key(&key) {
                    let mut source = hits[note.hit as usize]
                        .event
                        .instrument_source
                        .clone()
                        .unwrap_or_default();
                    for info in infos {
                        if info.sound != sound {
                            continue;
                        }
                        if let Some(lines) = files.get(&info.file) {
                            let line = trace_line(lines, &info.symbol, &curve.name, 3);
                            if line != 0 {
                                source = format!("{}:{line}", info.file);
                            }
                        }
                    }
                    known.insert(key.clone(), source);
                }
                curve.source = known.get(&key).cloned().unwrap_or_default();
            }
            for curve in std::mem::take(&mut note.curves) {
                out.curves.push(curve);
            }
        }
    }
    out
}

/// Reads the instrument files of the song and returns "file:line" for each sound.
pub fn instrument_sources(dir: &str, infos: &[SoundInfo]) -> Vec<String> {
    let mut out = Vec::new();
    for info in infos {
        let mut line = 0u64;
        let path = Path::new(dir).join(&info.file);
        if let Ok(text) = std::fs::read_to_string(&path) {
            line = symbol_line(&text, &info.symbol);
        }
        out.push(if line == 0 {
            String::new()
        } else {
            format!("{}:{line}", info.file)
        });
    }
    out
}

pub struct Rendered {
    pub info: RenderInfo,
    pub events: Events,
}

/// Returns the distinct sound names referenced by the song's lanes.
pub fn song_lane_sounds(song_dir: &str) -> Vec<String> {
    let mut out = Vec::new();
    if let Ok(loaded) = load_song(song_dir) {
        for lane in loaded.song.lanes {
            for s in lane.sounds {
                if !out.contains(&s) {
                    out.push(s);
                }
            }
        }
    }
    out
}

/// Renders the song in `song_dir` into `out_dir`: one <lane>.f32 per lane, curves.json,
/// events.json, then render.json last. Lanes render in parallel.
pub fn render_song<K: Kit>(kit: &K, song_dir: &str, out_dir: &str) -> Result<Rendered, SongError> {
    let loaded: Loaded = load_song(song_dir)?;
    let infos = kit.sounds();
    let sources = instrument_sources(song_dir, &infos);
    let mut hits = plan(&loaded, &infos, &sources)?;
    let song = &loaded.song;
    let frames = song.length().frames() + 48000;
    let marker = retake_song::render_info_path(out_dir);
    if retake_song::file_exists(&marker) {
        std::fs::remove_file(&marker).map_err(|e| {
            retake_song::problem(&marker, "", &format!("cannot remove the old render ({})", e.kind()))
        })?;
    }
    std::fs::create_dir_all(out_dir).map_err(|e| {
        retake_song::problem(out_dir, "", &format!("cannot use the file ({})", e.kind()))
    })?;
    let ids: Vec<String> = song.lanes.iter().map(|l| l.id.clone()).collect();
    let done: Vec<Lane> = ids
        .par_iter()
        .map(|id| render_lane_rings(kit, &hits, id, frames))
        .collect();
    let mut lanes = Vec::new();
    for i in 0..song.lanes.len() {
        let file = format!("{}.f32", song.lanes[i].id);
        write_f32(
            &Path::new(out_dir).join(&file).to_string_lossy(),
            &done[i].audio,
        )?;
        lanes.push(RenderLane {
            id: song.lanes[i].id.clone(),
            name: song.lanes[i].name.clone(),
            file,
        });
    }
    let mut done = done;
    for lane in &done {
        for note in &lane.notes {
            hits[note.hit as usize].event.ring_s = Some(note.ring_s);
            hits[note.hit as usize].event.stop_frame =
                Some(hits[note.hit as usize].event.start_frame + note.frames);
        }
    }
    save_curves(out_dir, &locate_curves(song_dir, &infos, &hits, &mut done))?;
    let mut events = Events {
        events: Vec::new(),
        clips: clips(&loaded),
    };
    for h in hits {
        events.events.push(h.event);
    }
    save_events(out_dir, &events)?;
    let info = RenderInfo {
        engine_version: song.engine_version.clone(),
        sample_rate: SAMPLE_RATE,
        frames,
        lanes,
    };
    save_render(out_dir, &info)?;
    Ok(Rendered { info, events })
}

#[allow(dead_code)]
fn _event_ty(_: Event) {}
