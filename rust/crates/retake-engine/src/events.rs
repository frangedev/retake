use retake_song::{
    clip_beat, clip_repeats, note_sound, parse_pitch, pitch_hz, sample_controller, Beats, Clip,
    ClipPlace, Db, Event, Loaded, Pattern, Seconds, SongError,
};

use crate::rng::seed_of;
use crate::voice::{ControlLane, SoundInfo, Trigger};

/// An event and what is needed to play it.
#[derive(Clone, Debug)]
pub struct Hit {
    pub event: Event,
    pub trigger: Trigger,
    pub mono: bool,
}

fn info_index(infos: &[SoundInfo], sound: &str) -> Option<u64> {
    infos
        .iter()
        .position(|info| info.sound == sound)
        .map(|i| i as u64)
}

fn hertz(pitch: &str) -> (Vec<f64>, Option<f64>) {
    let mut hz = Vec::new();
    let mut lowest: Option<f64> = None;
    for one in pitch.split(' ') {
        if let Some(m) = parse_pitch(one) {
            hz.push(pitch_hz(m));
            lowest = Some(lowest.map(|l| l.min(m)).unwrap_or(m));
        }
    }
    (hz, lowest)
}

/// Where each placed pattern lies, in time order.
pub fn clips(loaded: &Loaded) -> Vec<Clip> {
    let song = &loaded.song;
    let timing = song.timing();
    let mut out = Vec::new();
    for i in 0..song.arrangement.len() {
        let c = &song.arrangement[i];
        let Some(pi) = song.pattern_index(&c.pattern) else {
            continue;
        };
        let pattern = &song.patterns[pi as usize];
        let first = ((c.bar - 1) * song.beats_per_bar) as f64;
        let beats = (song.clip(c).bars * song.beats_per_bar) as f64;
        out.push(Clip {
            lane: pattern.lane.clone(),
            pattern: pattern.name.clone(),
            start_frame: timing.frame(Beats { beats: first }),
            end_frame: timing.frame(Beats {
                beats: first + beats,
            }),
            source: format!("song.json:{}", loaded.placement_lines[i]),
        });
    }
    out.sort_by(|a, b| match a.start_frame.cmp(&b.start_frame) {
        std::cmp::Ordering::Equal => a.lane.cmp(&b.lane),
        other => other,
    });
    out
}

struct ClipControl {
    ctrl_idx: usize,
    beats: Vec<f64>,
    values: Vec<f64>,
    monotonic: bool,
    total_pts: u64,
    clip_stop_flat: u64,
}

fn flat_song_beat(beats: &[f64], rep0_start: f64, pat_beats: f64, flat: u64) -> f64 {
    let p = beats.len() as u64;
    let rep = flat / p;
    let j = (flat % p) as usize;
    rep0_start + rep as f64 * pat_beats + beats[j]
}

fn upper_bound_flat(
    beats: &[f64],
    rep0_start: f64,
    pat_beats: f64,
    lo_in: u64,
    hi_in: u64,
    threshold: f64,
) -> u64 {
    let mut lo = lo_in;
    let mut hi = hi_in;
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        if flat_song_beat(beats, rep0_start, pat_beats, mid) <= threshold {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    lo
}

fn prepare_clip_controls(
    pattern: &Pattern,
    clip: &ClipPlace,
    clip_end_beat: f64,
    bpb: u64,
) -> Vec<ClipControl> {
    if pattern.controllers.is_empty() {
        return Vec::new();
    }
    let pat_beats = (pattern.bars.max(1) * bpb) as f64;
    let rep0_start = ((clip.bar - 1) * bpb) as f64 - (clip.skip * bpb) as f64;
    let total_reps = clip_repeats(clip, pattern.bars);
    let mut out = Vec::new();
    for ci in 0..pattern.controllers.len() {
        let c = &pattern.controllers[ci];
        if c.points.is_empty() {
            continue;
        }
        let p = c.points.len();
        let mut beats = Vec::with_capacity(p);
        let mut values = Vec::with_capacity(p);
        let mut monotonic = pat_beats > 0.0;
        for j in 0..p {
            let b = c.points[j].beat;
            if j > 0 && b < beats[j - 1] {
                monotonic = false;
            }
            beats.push(b);
            values.push(c.points[j].value);
        }
        if monotonic && beats[p - 1] - beats[0] > pat_beats {
            monotonic = false;
        }
        let total_pts = total_reps * p as u64;
        let clip_stop_flat = if monotonic {
            upper_bound_flat(&beats, rep0_start, pat_beats, 0, total_pts, clip_end_beat + 0.001)
        } else {
            total_pts
        };
        out.push(ClipControl {
            ctrl_idx: ci,
            beats,
            values,
            monotonic,
            total_pts,
            clip_stop_flat,
        });
    }
    out
}

fn note_controls_from(
    pattern: &Pattern,
    clip: &ClipPlace,
    clip_ctrls: &[ClipControl],
    repeat: u64,
    onset_beat: f64,
    clip_end_beat: f64,
    bpb: u64,
    spb: f64,
) -> Vec<ControlLane> {
    if clip_ctrls.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(clip_ctrls.len());
    let pat_beats = (pattern.bars.max(1) * bpb) as f64;
    let rep0_start = ((clip.bar - 1) * bpb) as f64 - (clip.skip * bpb) as f64;
    let total_reps = clip_repeats(clip, pattern.bars);

    let mut start_rep = repeat;
    if start_rep > 0 && onset_beat < rep0_start + start_rep as f64 * pat_beats - 0.000001 {
        if pat_beats <= 0.0 || onset_beat <= rep0_start - 0.000001 {
            start_rep = 0;
        } else {
            let est = ((onset_beat - rep0_start + 0.000001) / pat_beats).floor() as u64;
            start_rep = start_rep.min(est);
            while start_rep > 0 && onset_beat < rep0_start + start_rep as f64 * pat_beats - 0.000001 {
                start_rep -= 1;
            }
            while start_rep < repeat
                && !(onset_beat < rep0_start + (start_rep + 1) as f64 * pat_beats - 0.000001)
            {
                start_rep += 1;
            }
        }
    }
    let local0 = onset_beat - (rep0_start + start_rep as f64 * pat_beats);

    for cc in clip_ctrls {
        let c = &pattern.controllers[cc.ctrl_idx];
        let p = cc.beats.len();
        let v0 = sample_controller(c, local0).unwrap_or(c.points[0].value);

        if !cc.monotonic {
            let mut times = vec![0.0];
            let mut values = vec![v0];
            let mut saw_past_end = false;
            let mut end_rep = start_rep;
            for rep in start_rep..total_reps {
                let base = rep0_start + rep as f64 * pat_beats;
                for pt in &c.points {
                    let song_b = base + pt.beat;
                    if song_b <= onset_beat + 0.000001 {
                        continue;
                    }
                    if song_b > clip_end_beat + 0.001 {
                        saw_past_end = true;
                        end_rep = rep;
                        break;
                    }
                    times.push((song_b - onset_beat) * spb);
                    values.push(pt.value);
                }
                if saw_past_end {
                    break;
                }
            }
            if saw_past_end && clip_end_beat > onset_beat + 0.000001 {
                let last_t = (clip_end_beat - onset_beat) * spb;
                let last_at = times[times.len() - 1];
                if last_t > last_at + 0.000001 {
                    let local_end = clip_end_beat - (rep0_start + end_rep as f64 * pat_beats);
                    let v_end = sample_controller(c, local_end).unwrap_or(c.points[p - 1].value);
                    times.push(last_t);
                    values.push(v_end);
                }
            }
            out.push(ControlLane {
                name: c.name.clone(),
                cc: c.cc,
                times,
                values,
                ..ControlLane::default()
            });
            continue;
        }

        let start_flat = start_rep * p as u64;
        let first_flat = upper_bound_flat(
            &cc.beats,
            rep0_start,
            pat_beats,
            start_flat,
            cc.total_pts,
            onset_beat + 0.000001,
        );
        let stop_flat = first_flat.max(cc.clip_stop_flat);
        let interior_count = stop_flat - first_flat;
        let saw_past_end = stop_flat < cc.total_pts;

        let mut has_end = false;
        let mut end_t = 0.0;
        let mut end_val = 0.0;
        if saw_past_end && clip_end_beat > onset_beat + 0.000001 {
            let last_t = (clip_end_beat - onset_beat) * spb;
            let last_at = if interior_count == 0 {
                0.0
            } else {
                (flat_song_beat(&cc.beats, rep0_start, pat_beats, first_flat + interior_count - 1)
                    - onset_beat)
                    * spb
            };
            if last_t > last_at + 0.000001 {
                let end_rep = stop_flat / p as u64;
                let local_end = clip_end_beat - (rep0_start + end_rep as f64 * pat_beats);
                end_val = sample_controller(c, local_end).unwrap_or(c.points[p - 1].value);
                end_t = last_t;
                has_end = true;
            }
        }

        let total_note_pts = 1 + interior_count + if has_end { 1 } else { 0 };
        if total_note_pts < p as u64 {
            let mut times = Vec::with_capacity(total_note_pts as usize);
            let mut values = Vec::with_capacity(total_note_pts as usize);
            times.push(0.0);
            values.push(v0);
            for k in 0..interior_count {
                let flat = first_flat + k;
                let song_b = flat_song_beat(&cc.beats, rep0_start, pat_beats, flat);
                times.push((song_b - onset_beat) * spb);
                values.push(cc.values[(flat % p as u64) as usize]);
            }
            if has_end {
                times.push(end_t);
                values.push(end_val);
            }
            out.push(ControlLane {
                name: c.name.clone(),
                cc: c.cc,
                times,
                values,
                ..ControlLane::default()
            });
        } else {
            out.push(ControlLane {
                name: c.name.clone(),
                cc: c.cc,
                times: cc.beats.clone(),
                values: cc.values.clone(),
                repeated: true,
                onset_beat,
                rep0_start,
                pat_beats,
                spb,
                onset_val: v0,
                first_flat,
                interior_count,
                has_end,
                end_t,
                end_val,
            });
        }
    }
    out
}

/// Unrolls the arrangement into notes in time order. `sources[i]` is the "file:line" of the
/// instrument of `infos[i]`, or "".
pub fn plan(loaded: &Loaded, infos: &[SoundInfo], sources: &[String]) -> Result<Vec<Hit>, SongError> {
    let song = &loaded.song;
    let timing = song.timing();
    let bpb = song.beats_per_bar;
    let seconds_per_beat = 60.0 / song.tempo;
    let mut out = Vec::new();
    for c in &song.arrangement {
        let Some(pi) = song.pattern_index(&c.pattern) else {
            continue;
        };
        let pattern = &song.patterns[pi as usize];
        let Some(li) = song.lane_index(&pattern.lane) else {
            continue;
        };
        let lane = &song.lanes[li as usize];
        let clip = song.clip(c);
        let clip_end = ((clip.bar - 1 + clip.bars) * bpb) as f64;
        let clip_ctrls = prepare_clip_controls(pattern, &clip, clip_end, bpb);
        for repeat in 0..clip_repeats(&clip, pattern.bars) {
            for ni in 0..pattern.notes.len() {
                let n = &pattern.notes[ni];
                if n.off == Some(true) {
                    continue;
                }
                let sound = note_sound(lane, n);
                let Some(info) = info_index(infos, &sound) else {
                    return Err(retake_song::problem(
                        "song.json",
                        "lanes",
                        &format!("no instrument plays the sound \"{sound}\""),
                    ));
                };
                let local = timing.parse_position(&n.at)?.beats;
                let Some(nominal) = clip_beat(&clip, pattern.bars, repeat, local, bpb) else {
                    continue;
                };
                let sixteenth = (nominal * 4.0 + 0.000001).floor() as u64;
                let shift = n.shift.unwrap_or(0.0);
                let delay = if sixteenth % 2 == 1 {
                    pattern.swing.unwrap_or(0.0)
                } else {
                    0.0
                };
                let beat = (nominal + (delay + shift) / 4.0).max(0.0);
                let at = timing.format_position(Beats { beats: nominal });
                let id = if shift == 0.0 {
                    format!("{}/{sound}@{at}", lane.id)
                } else {
                    format!("{}/{sound}@{at}+{shift}", lane.id)
                };
                let room = clip_end - nominal;
                let gate = if n.len / 4.0 > room + 0.000001 {
                    room * seconds_per_beat
                } else {
                    n.len / 4.0 * seconds_per_beat
                };
                let start = Seconds {
                    s: beat * seconds_per_beat,
                };
                let level = n.level.unwrap_or(Db { db: 0.0 });
                let pitched = hertz(n.pitch.as_deref().unwrap_or(""));
                let from = hertz(n.from.as_deref().unwrap_or(""));
                let from_hz = if from.0.is_empty() { 0.0 } else { from.0[0] };
                let line = loaded.note_lines[pi as usize][ni];
                let code = sources
                    .get(info as usize)
                    .cloned()
                    .unwrap_or_default();
                let mut chord = Vec::new();
                if pitched.0.len() > 1 {
                    for one in n.pitch.as_deref().unwrap_or("").split(' ') {
                        if let Some(m) = parse_pitch(one) {
                            chord.push(m);
                        }
                    }
                }
                out.push(Hit {
                    event: Event {
                        id: id.clone(),
                        lane: lane.id.clone(),
                        sound: sound.clone(),
                        at,
                        beat: Beats { beats: beat },
                        start_frame: start.frames(),
                        end_frame: Seconds {
                            s: start.s + gate,
                        }
                        .frames(),
                        pitch: pitched.1,
                        level,
                        source: format!("song.json:{line}"),
                        instrument_source: if code.is_empty() { None } else { Some(code) },
                        ring_s: None,
                        stop_frame: None,
                        pitches: chord,
                    },
                    trigger: Trigger {
                        sound,
                        gate,
                        hz: pitched.0,
                        from_hz,
                        gain: level.gain(),
                        vowel: n.vowel.clone().unwrap_or_default(),
                        seed: seed_of(&id),
                        beat: seconds_per_beat,
                        controls: note_controls_from(
                            pattern,
                            &clip,
                            &clip_ctrls,
                            repeat,
                            beat,
                            clip_end,
                            bpb,
                            seconds_per_beat,
                        ),
                        max_frames: 0,
                    },
                    mono: infos[info as usize].mono,
                });
            }
        }
    }
    out.sort_by(|a, b| match a.event.start_frame.cmp(&b.event.start_frame) {
        std::cmp::Ordering::Equal => a.event.id.cmp(&b.event.id),
        other => other,
    });
    Ok(out)
}
