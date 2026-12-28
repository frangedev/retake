use std::collections::HashSet;

use crate::arrange::clip_place;
use crate::error::Problem;
use crate::model::{parse_pitch, Lane, Note, Song};
use crate::units::{Beats, Db};

fn report(out: &mut Vec<Problem>, field: &str, what: &str) {
    out.push(Problem {
        file: "song.json".into(),
        line: 0,
        field: field.to_string(),
        what: what.to_string(),
    });
}

fn is_id(text: &str) -> bool {
    let b = text.as_bytes();
    if b.is_empty() || b.len() > 32 {
        return false;
    }
    b.iter().all(|&c| {
        (c >= b'a' && c <= b'z') || (c >= b'0' && c <= b'9') || c == b'_' || c == b'-'
    })
}

pub fn note_sound(lane: &Lane, n: &Note) -> String {
    if let Some(x) = &n.sound {
        x.clone()
    } else if lane.sounds.is_empty() {
        String::new()
    } else {
        lane.sounds[0].clone()
    }
}

/// Every problem in a song. An empty result means the song is valid.
pub fn validate_song(s: &Song) -> Vec<Problem> {
    let mut out = Vec::new();
    if s.format != 1 {
        report(
            &mut out,
            "format",
            &format!("this engine reads format 1, not {}", s.format),
        );
    }
    if !(s.tempo >= 40.0 && s.tempo <= 240.0) {
        report(
            &mut out,
            "tempo",
            &format!("tempo must be 40 to 240 BPM, not {}", s.tempo),
        );
    }
    if s.beats_per_bar < 1 || s.beats_per_bar > 12 {
        report(
            &mut out,
            "beats_per_bar",
            &format!("beats per bar must be 1 to 12, not {}", s.beats_per_bar),
        );
        return out;
    }
    if s.sections.is_empty() {
        report(&mut out, "sections", "a song needs at least one section");
    }
    for i in 0..s.sections.len() {
        if s.sections[i].bars < 1 || s.sections[i].bars > 1000 {
            report(
                &mut out,
                &format!("sections[{i}].bars"),
                "a section has 1 to 1000 bars",
            );
        }
    }
    if !out.is_empty() {
        return out;
    }
    let mut lane_ids = HashSet::new();
    for i in 0..s.lanes.len() {
        let l = &s.lanes[i];
        if !is_id(&l.id) {
            report(
                &mut out,
                &format!("lanes[{i}].id"),
                &format!(
                    "a lane id is small letters, digits, _ or -, not \"{}\"",
                    l.id
                ),
            );
        }
        if !lane_ids.insert(l.id.clone()) {
            report(
                &mut out,
                &format!("lanes[{i}].id"),
                &format!("lane \"{}\" is declared twice", l.id),
            );
        }
        if l.sounds.is_empty() {
            report(
                &mut out,
                &format!("lanes[{i}].sounds"),
                "a lane needs at least one sound",
            );
        }
    }
    let mut names = HashSet::new();
    for i in 0..s.patterns.len() {
        if !names.insert(s.patterns[i].name.clone()) {
            report(
                &mut out,
                &format!("patterns[{i}].name"),
                &format!("pattern \"{}\" is declared twice", s.patterns[i].name),
            );
        }
        validate_pattern(s, i, &mut out);
    }
    for i in 0..s.arrangement.len() {
        let c = &s.arrangement[i];
        let field = format!("arrangement[{i}]");
        if let Some(p) = s.pattern_index(&c.pattern) {
            let pbars = s.patterns[p as usize].bars;
            if c.bar < 1 || c.times < 1 || c.times > 1000 {
                report(
                    &mut out,
                    &field,
                    "bar and times must be at least 1, and times at most 1000",
                );
            } else if pbars < 1 || pbars > 1000 {
                continue;
            } else {
                let clip = clip_place(c, pbars);
                if clip.skip >= pbars {
                    report(
                        &mut out,
                        &field,
                        &format!("skip must be less than the {pbars} bar(s) of the pattern"),
                    );
                } else if c.bars.is_some() && c.times != 1 {
                    report(&mut out, &field, "use times or bars, not both");
                } else if clip.bars < 1 || clip.bars > 1000 {
                    report(&mut out, &field, "bars must be 1 to 1000");
                } else if c.bar > s.bars() {
                    report(
                        &mut out,
                        &field,
                        &format!("starts at bar {} but the song has {} bars", c.bar, s.bars()),
                    );
                } else if clip.bars > s.bars() + 1 - c.bar {
                    let last = c.bar + clip.bars - 1;
                    report(
                        &mut out,
                        &field,
                        &format!("ends at bar {last} but the song has {} bars", s.bars()),
                    );
                }
            }
        } else {
            report(
                &mut out,
                &format!("{field}.pattern"),
                &format!("there is no pattern named \"{}\"", c.pattern),
            );
        }
    }
    out
}

fn validate_pattern(s: &Song, i: usize, out: &mut Vec<Problem>) {
    let p = &s.patterns[i];
    let here = format!("patterns[{i}]");
    let lane = if let Some(n) = s.lane_index(&p.lane) {
        n as usize
    } else {
        report(
            out,
            &format!("{here}.lane"),
            &format!("there is no lane \"{}\"", p.lane),
        );
        return;
    };
    if p.bars < 1 || p.bars > 1000 {
        report(out, &format!("{here}.bars"), "a pattern has 1 to 1000 bars");
        return;
    }
    if let Some(w) = p.swing {
        if !(w >= 0.0 && w <= 0.5) {
            report(out, &format!("{here}.swing"), "swing must be 0 to 0.5");
        }
    }
    let timing = s.timing();
    let total = (p.bars * s.beats_per_bar * 4) as f64;
    let mut taken = HashSet::new();
    for j in 0..p.notes.len() {
        let n = &p.notes[j];
        let field = format!("{here}.notes[{j}]");
        let mut pos_ok = false;
        let mut start = 0.0;
        match timing.parse_position(&n.at) {
            Ok(beats) => {
                start = beats.beats * 4.0;
                pos_ok = true;
            }
            Err(err) => {
                report(out, &format!("{field}.at"), &err.problems[0].what);
            }
        }
        let shift = n.shift.unwrap_or(0.0);
        if !(shift >= -0.5 && shift <= 0.5) {
            report(out, &format!("{field}.shift"), "shift must be -0.5 to 0.5");
        }
        if start >= total {
            report(
                out,
                &format!("{field}.at"),
                &format!("\"{}\" is after the pattern's {} bar(s)", n.at, p.bars),
            );
        }
        if !(n.len > 0.0) {
            report(
                out,
                &format!("{field}.len"),
                "len must be more than 0 sixteenths",
            );
        } else if start < total && start + n.len > total + 0.000001 {
            report(
                out,
                &format!("{field}.len"),
                &format!(
                    "the step does not fit: it ends after the pattern's {} bar(s)",
                    p.bars
                ),
            );
        }
        let sound = note_sound(&s.lanes[lane], n);
        if !s.lanes[lane].sounds.iter().any(|x| x == &sound) {
            report(
                out,
                &format!("{field}.sound"),
                &format!("lane \"{}\" has no sound \"{sound}\"", p.lane),
            );
        }
        if let Some(text) = &n.pitch {
            for one in text.split(' ') {
                if parse_pitch(one).is_none() {
                    report(
                        out,
                        &format!("{field}.pitch"),
                        &format!("\"{one}\" is not a pitch like F1 or C#4"),
                    );
                }
            }
        }
        if let Some(f) = &n.from {
            if parse_pitch(f).is_none() {
                report(
                    out,
                    &format!("{field}.from"),
                    &format!("\"{f}\" is not a pitch"),
                );
            }
        }
        if let Some(v) = &n.vowel {
            if !(v == "a" || v == "e" || v == "i" || v == "o" || v == "u") {
                report(
                    out,
                    &format!("{field}.vowel"),
                    &format!("a vowel is a, e, i, o or u, not \"{v}\""),
                );
            }
        }
        if let Some(l) = n.level {
            if !(l.db >= -60.0 && l.db <= 6.0) {
                report(
                    out,
                    &format!("{field}.level"),
                    "a note level is -60 to 6 dB",
                );
            }
        }
        if n.off != Some(true) && pos_ok && start < total {
            let canon = timing.format_position(Beats { beats: start / 4.0 });
            let s_val = if shift == 0.0 { 0.0 } else { shift };
            if !taken.insert(format!("{sound}@{canon}+{s_val}")) {
                report(
                    out,
                    &field,
                    &format!("two \"{sound}\" notes start at {}", n.at),
                );
            }
        }
    }
    let total_beats = (p.bars * s.beats_per_bar) as f64;
    for ci in 0..p.controllers.len() {
        let c = &p.controllers[ci];
        let cfield = format!("{here}.controllers[{ci}]");
        if c.name.trim().is_empty() {
            report(out, &format!("{cfield}.name"), "a controller needs a name");
        }
        if let Some(num) = c.cc {
            if num > 127 {
                report(
                    out,
                    &format!("{cfield}.cc"),
                    &format!("MIDI CC number must be 0 to 127, not {num}"),
                );
            }
        }
        if c.points.is_empty() {
            report(
                out,
                &format!("{cfield}.points"),
                "a controller needs at least one point",
            );
            continue;
        }
        let lo_v = if c.name == "pitch_bend" { -1.0 } else { 0.0 };
        let mut prev_beat = -1.0;
        for pi in 0..c.points.len() {
            let pt = c.points[pi];
            if !(pt.beat >= 0.0 && pt.beat <= total_beats + 0.001) {
                report(
                    out,
                    &format!("{cfield}.points[{pi}].beat"),
                    &format!("controller beat {} is outside 0..{total_beats}", pt.beat),
                );
                break;
            }
            if pt.beat + 0.000001 < prev_beat {
                report(
                    out,
                    &format!("{cfield}.points[{pi}].beat"),
                    "controller points must be in time order",
                );
                break;
            }
            if !(pt.value >= lo_v - 0.0001 && pt.value <= 1.0001) {
                report(
                    out,
                    &format!("{cfield}.points[{pi}].value"),
                    &format!("controller value {} is outside {lo_v}..1", pt.value),
                );
                break;
            }
            prev_beat = pt.beat;
        }
    }
}

#[allow(dead_code)]
fn _keep_db(d: Db) -> f64 {
    d.db
}
