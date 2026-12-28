//! `retake next`: wait for a mark and print it as JSON.

use std::collections::{HashMap, HashSet};
use std::thread;
use std::time::{Duration, Instant};

use retake_song::{
    build_mark, cache_dir, ensure_first_take, list_marks, load_curves, load_events, load_mark,
    load_rules, load_song, pretty_json, save_mark, write_json, Curves, Events, Mark, MarkEvent,
    MarkParam, MarkRange, MarkState, NewMark,
};
use serde::Serialize;

use crate::build::ensure_cache;
use crate::lock::locked_events;
use crate::measure::{load_lanes, measure};
use crate::paths::{refuse_links, require_trust, tool_root};
use crate::scope::{allowed_words, keep_sounds, scope_word};
use crate::state::{claim_path, drop_work, frozen_files, load_claim, mixer_now, Claim};
use crate::text::{note, one_line, say, stop, Stop};

#[derive(Serialize)]
struct EventLine {
    id: String,
    sound: String,
    at: String,
    source: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    instrument_source: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    locked: Option<bool>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    params: Vec<Param>,
}

#[derive(Serialize)]
struct Param {
    name: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    unit: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    chord_note: Option<u64>,
    lowest: f64,
    highest: f64,
    start: f64,
    end: f64,
    source: String,
}

fn params_by_event(curves: &Curves) -> HashMap<String, Vec<Param>> {
    let mut out: HashMap<String, Vec<Param>> = HashMap::new();
    for c in &curves.curves {
        if c.points.is_empty() {
            continue;
        }
        let mut low = c.points[0].v;
        let mut high = c.points[0].v;
        for p in &c.points {
            low = low.min(p.v);
            high = high.max(p.v);
        }
        out.entry(c.event.clone()).or_default().push(Param {
            name: c.name.clone(),
            unit: c.unit.clone(),
            chord_note: c.chord_note,
            lowest: low,
            highest: high,
            start: c.points[0].v,
            end: c.points[c.points.len() - 1].v,
            source: c.source.clone(),
        });
    }
    out
}

/// The events whose curve goes through the marked range of time and values. All events if
/// none does, such as after an edit.
pub fn on_curve(mark: &Mark, events: &Events, curves: &Curves) -> Vec<MarkEvent> {
    let Some(want) = &mark.param else {
        return mark.events.clone();
    };
    if mark.range.seconds.len() != 2 {
        return mark.events.clone();
    }
    let mut starts = HashMap::new();
    for e in &events.events {
        starts.insert(e.id.clone(), e.start_frame as f64 / 48000.0);
    }
    let mut hit = HashSet::new();
    for c in &curves.curves {
        if c.name != want.name || c.points.is_empty() {
            continue;
        }
        let Some(start) = starts.get(&c.event) else {
            continue;
        };
        let from = mark.range.seconds[0].s - start;
        let to = mark.range.seconds[1].s - start;
        for i in 0..c.points.len() {
            let a = c.points[i];
            let b = c.points[(i + 1).min(c.points.len() - 1)];
            if a.t > to || b.t < from {
                continue;
            }
            let low = a.v.min(b.v);
            let high = a.v.max(b.v);
            if let Some(top) = want.high {
                if low > top {
                    continue;
                }
            }
            if let Some(bottom) = want.low {
                if high < bottom {
                    continue;
                }
            }
            hit.insert(c.event.clone());
            break;
        }
    }
    let mut kept = Vec::new();
    for e in &mark.events {
        if hit.contains(&e.id) {
            kept.push(e.clone());
        }
    }
    if kept.is_empty() {
        return mark.events.clone();
    }
    kept
}

#[derive(Serialize)]
struct Handout {
    mark: u64,
    song: String,
    take: u64,
    range: MarkRange,
    words: String,
    lanes: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    param: Option<MarkParam>,
    events: Vec<EventLine>,
    measured: HashMap<String, f64>,
    scope: String,
    scope_by_person: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    reading: Option<String>,
    allowed: String,
    rules: Vec<String>,
    nearby_marks: Vec<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    question: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    reply: Option<String>,
    held: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    undone: Vec<Undone>,
}

#[derive(Serialize)]
struct Undone {
    mark: u64,
    words: String,
    summary: String,
}

fn undone_changes(song: &str) -> Vec<Undone> {
    let mut out = Vec::new();
    for m in list_marks(song).marks {
        if m.state != MarkState::Rejected {
            continue;
        }
        if m.offered_take.is_some() {
            if let Some(text) = m.summary {
                out.push(Undone {
                    mark: m.id,
                    words: m.words,
                    summary: text,
                });
            }
        }
    }
    let from = out.len().saturating_sub(5);
    out.split_off(from)
}

/// A mark that is still ready holds a take that did not go live yet.
pub fn settle_ready(root: &str, song: &str) -> Result<(), Stop> {
    for m in list_marks(song).marks {
        if m.state != MarkState::Ready {
            continue;
        }
        if let Some(n) = m.offered_take {
            require_trust(song)?;
            ensure_cache(root, song, n)?;
            retake_song::go_live(song, m.id).map_err(|e| stop(one_line(&e)))?;
        }
    }
    Ok(())
}

fn held_words(state: &retake_mixer::MixerState) -> Vec<String> {
    let mut out = Vec::new();
    for (key, e) in &state.master {
        if e.held {
            out.push(format!("master {key} {}", e.value));
        }
    }
    for (lane, strip) in &state.lanes {
        for (key, e) in strip {
            if e.held {
                out.push(format!("{lane} {key} {}", e.value));
            }
        }
    }
    out
}

fn waiting_mark(song: &str) -> Option<Mark> {
    let all = list_marks(song);
    for m in &all.marks {
        if m.state == MarkState::Working && m.claimed {
            return load_mark(song, m.id).ok();
        }
    }
    for m in &all.marks {
        if m.state == MarkState::Working {
            return load_mark(song, m.id).ok();
        }
    }
    None
}

/// Makes sure the take being edited exists and is rendered.
pub fn current_render(root: &str, song: &str) -> Result<u64, Stop> {
    let take = ensure_first_take(song).map_err(|e| stop(one_line(&e)))?;
    ensure_cache(root, song, take)?;
    Ok(take)
}

fn hand_out(song: &str, id: u64) -> Result<(), Stop> {
    let root = tool_root()?;
    require_trust(song)?;
    let take = current_render(&root, song)?;
    let cache = cache_dir(song, take);
    let lanes = load_lanes(&cache)?;
    let events = load_events(&cache).map_err(|e| stop(one_line(&e)))?;
    let loaded = load_song(&retake_song::take_dir(song, take)).map_err(|e| stop(one_line(&e)))?;
    let mut mark = load_mark(song, id).map_err(|e| stop(one_line(&e)))?;
    if mark.state != MarkState::Working {
        return Err(stop(format!(
            "mark {id} changed just now; run retake next again"
        )));
    }
    if mark.range.seconds.len() == 2 {
        let fresh = build_mark(
            mark.id,
            take,
            &loaded.song,
            &events,
            &load_rules(song).map_err(|e| stop(one_line(&e)))?,
            &[],
            &NewMark {
                start: mark.range.seconds[0],
                end: mark.range.seconds[1],
                words: String::new(),
                lanes: mark.lanes.clone(),
                param: None,
            },
        );
        mark.events = fresh.events;
    }
    let curves = load_curves(&cache).map_err(|e| stop(one_line(&e)))?;
    if mark.param.is_some() {
        mark.events = on_curve(&mark, &events, &curves);
    }
    keep_sounds(&mut mark);
    mark.take = take;
    mark.claimed = true;
    mark.measured = measure(&mark, &lanes, &events);
    let old = load_claim(song)?;
    let resume = old.as_ref().map(|c| c.mark == id).unwrap_or(false);
    if resume {
        note(&format!(
            "retake: mark {id} was already handed out; continuing with it"
        ));
    } else {
        drop_work(song);
        let claim = Claim {
            mark: id,
            take,
            mixer: mixer_now(song)?,
            frozen: frozen_files(song),
        };
        write_json(&claim_path(song), &claim).map_err(|e| stop(one_line(&e)))?;
    }
    save_mark(song, &mark).map_err(|e| stop(one_line(&e)))?;
    let mut code = HashMap::new();
    for e in &events.events {
        if let Some(c) = &e.instrument_source {
            code.insert(e.id.clone(), c.clone());
        }
    }
    let mut params = params_by_event(&curves);
    let locked = locked_events(song, take);
    let mut shown = Vec::new();
    for e in &mark.events {
        shown.push(EventLine {
            locked: if locked.contains(&format!("{} {}", e.id, e.source)) {
                Some(true)
            } else {
                None
            },
            id: e.id.clone(),
            sound: e.sound.clone(),
            at: e.at.clone(),
            source: e.source.clone(),
            instrument_source: code.get(&e.id).cloned(),
            params: params.remove(&e.id).unwrap_or_default(),
        });
    }
    let held = load_claim(song)?
        .map(|c| held_words(&c.mixer))
        .unwrap_or_default();
    let out = Handout {
        mark: id,
        song: song.to_string(),
        take,
        range: MarkRange {
            from: mark.range.from.clone(),
            to: mark.range.to.clone(),
            seconds: mark.range.seconds.clone(),
        },
        words: mark.words.clone(),
        lanes: mark.lanes.clone(),
        param: mark.param.clone(),
        events: shown,
        measured: mark.measured.clone(),
        scope: scope_word(&mark).into(),
        scope_by_person: mark.scope_by_person,
        reading: mark.reading.clone(),
        allowed: allowed_words(&mark),
        rules: mark.rules.clone(),
        nearby_marks: mark.nearby_marks.clone(),
        question: mark.question.clone(),
        reply: mark.reply.clone(),
        held,
        undone: undone_changes(song),
    };
    let compact = serde_json::to_string(&out).map_err(|e| stop(e.to_string()))?;
    say(pretty_json(&compact).trim());
    Ok(())
}

/// Waits for a mark and prints it. `seconds` 0 means no limit. Returns the exit status.
pub fn next_command(song: &str, seconds: u64) -> Result<u8, Stop> {
    let start = Instant::now();
    let mut told = false;
    refuse_links(song)?;
    settle_ready(&tool_root()?, song)?;
    loop {
        refuse_links(song)?;
        if let Some(m) = waiting_mark(song) {
            hand_out(song, m.id)?;
            return Ok(0);
        }
        if seconds > 0 && start.elapsed() >= Duration::from_secs(seconds) {
            note(&format!(
                "retake: no mark waiting after {seconds} s; run retake next again"
            ));
            return Ok(2);
        }
        if !told {
            note(&format!("retake: waiting for a mark in {song}"));
            told = true;
        }
        thread::sleep(Duration::from_millis(100));
    }
}
