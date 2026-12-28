//! `retake check`: build, render, and compare with the take the mark started from.

use retake_checks::{check_broken_numbers, check_clipping, check_held, check_silence};
use retake_song::{cache_dir, load_events, load_song, Mark, MarkScope};

use crate::build::{build_song, ensure_cache, run_render, song_print};
use crate::lock::lock_result;
use crate::measure::{load_lanes, LaneAudio};
use crate::paths::{refuse_links, require_trust, tool_root};
use crate::reach::check_reach;
use crate::scope::{allowed_words, scope_word};
use crate::state::{
    check_path, frozen_files, load_checked, load_claim, mixer_now, pending_dir, remove_path, Claim,
};
use crate::text::{one_line, say, stop, Stop};

pub struct Report {
    pub failures: u64,
    pub lines: Vec<String>,
}

impl Report {
    pub fn new() -> Self {
        Self {
            failures: 0,
            lines: Vec::new(),
        }
    }

    pub fn add(&mut self, name: &str, passed: bool, sentence: &str) {
        if !passed {
            self.failures += 1;
        }
        let tag = if passed { "ok  " } else { "FAIL" };
        self.lines.push(format!("{tag}  {name}: {sentence}"));
    }
}

fn find_lane(lanes: &[LaneAudio], id: &str) -> Option<usize> {
    lanes.iter().position(|l| l.id == id)
}

fn peak_of(x: &[f32], from: u64, to: u64) -> f32 {
    let mut peak = 0.0f32;
    let start = (from * 2) as usize;
    let end = ((to * 2) as usize).min(x.len());
    for i in start..end {
        peak = peak.max(x[i].abs());
    }
    peak
}

fn check_lost(r: &mut Report, mark: &Mark, before: &[LaneAudio], after: &[LaneAudio], events: &retake_song::Events) {
    let mut lost = Vec::new();
    for old in before {
        let Some(i) = find_lane(after, &old.id) else {
            if mark.scope != Some(MarkScope::Song) {
                lost.push(format!("lane {} is gone", old.id));
            }
            continue;
        };
        let marked = mark.lanes.is_empty()
            || mark.lanes.iter().any(|id| id == &old.id)
            || mark.scope == Some(MarkScope::Song);
        if !marked {
            let same = check_silence(&old.samples, &after[i].samples);
            if !same.passed {
                lost.push(format!("{} (not marked): {}", old.id, same.sentence));
            }
        } else {
            let was = peak_of(&old.samples, 0, (old.samples.len() / 2) as u64);
            let now = peak_of(&after[i].samples, 0, (after[i].samples.len() / 2) as u64);
            if was > 0.001 && now <= 0.001 {
                lost.push(format!("{} is now silent", old.id));
            }
        }
    }
    for e in &events.events {
        if let Some(i) = find_lane(after, &e.lane) {
            if peak_of(&after[i].samples, e.start_frame, e.start_frame + 9600) <= 0.0005 {
                lost.push(format!("{} ({}) makes no sound", e.id, e.source));
                break;
            }
        }
    }
    let said = if lost.is_empty() {
        "Everything that should sound still sounds.".into()
    } else {
        lost.join("; ")
    };
    r.add("lost sound", lost.is_empty(), &said);
}

fn check_samples(r: &mut Report, after: &[LaneAudio]) {
    let mut broken = String::new();
    let mut clipped = String::new();
    for l in after {
        let numbers = check_broken_numbers(&l.samples);
        if !numbers.passed && broken.is_empty() {
            broken = format!("{}: {}", l.id, numbers.sentence);
        }
        let clip = check_clipping(&l.samples);
        if !clip.passed && clipped.is_empty() {
            clipped = format!("{}: {}", l.id, clip.sentence);
        }
    }
    r.add(
        "broken numbers",
        broken.is_empty(),
        if broken.is_empty() {
            "All samples are valid numbers."
        } else {
            &broken
        },
    );
    r.add(
        "clipping",
        clipped.is_empty(),
        if clipped.is_empty() {
            "No lane clips."
        } else {
            &clipped
        },
    );
}

fn check_render(r: &mut Report, song: &str, claim: &Claim, mark: &Mark) -> Result<(), Stop> {
    let root = tool_root()?;
    if let Err(e) = load_song(song) {
        r.add("song", false, &one_line(&e));
        return Ok(());
    }
    r.add("song", true, "song.json is valid.");
    let built = match build_song(&root, song) {
        Ok(b) => b,
        Err(e) => {
            r.add(
                "compile",
                false,
                &format!("the instruments do not build:\n{}", e.what),
            );
            return Ok(());
        }
    };
    r.add("compile", true, "The instruments build.");
    if let Err(e) = run_render(&built, song, &pending_dir(song)) {
        r.add("render", false, &e.what);
        return Ok(());
    }
    ensure_cache(&root, song, claim.take)?;
    let mut before = load_lanes(&cache_dir(song, claim.take))?;
    let after = load_lanes(&pending_dir(song))?;
    check_samples(r, &after);
    let events = load_events(&pending_dir(song)).map_err(|e| stop(one_line(&e)))?;
    let base = cache_dir(song, claim.take);
    let mut old = load_events(&base).map_err(|e| stop(one_line(&e)))?;
    if !old.events.is_empty() && old.events[0].stop_frame.is_none() {
        remove_path(&base).map_err(|_| stop("cannot clear an old render"))?;
        ensure_cache(&root, song, claim.take)?;
        before = load_lanes(&base)?;
        old = load_events(&base).map_err(|e| stop(one_line(&e)))?;
    }
    check_lost(r, mark, &before, &after, &events);
    check_reach(r, song, claim.take, mark, &before, &after, &old, &events)?;
    Ok(())
}

pub fn check_command(song: &str) -> Result<u8, Stop> {
    refuse_links(song)?;
    require_trust(song)?;
    let Some(claim) = load_claim(song)? else {
        return Err(stop("no mark is in work; run retake next first"));
    };
    let mark = retake_song::load_mark(song, claim.mark).map_err(|e| stop(one_line(&e)))?;
    if mark.state != retake_song::MarkState::Working {
        return Err(stop(format!(
            "mark {} is now {}; run retake next for new work",
            mark.id,
            mark.state.word()
        )));
    }
    let earlier = match load_checked(song) {
        Some(c) if c.mark == mark.id => c.failures,
        _ => 0,
    };
    remove_path(&check_path(song)).map_err(|_| stop("cannot clear .retake/check.json"))?;
    let fingerprint = song_print(song)?;
    let mut r = Report::new();
    let now_frozen = frozen_files(song);
    let touched: Vec<String> = claim
        .frozen
        .keys()
        .filter(|k| claim.frozen.get(*k) != now_frozen.get(*k))
        .cloned()
        .collect();
    r.add(
        "scope",
        touched.is_empty(),
        &if touched.is_empty() {
            "Only the song and its instruments may change.".into()
        } else {
            format!(
                "you changed {}; only song.json and instruments/ may change. Put it back.",
                touched.join(", ")
            )
        },
    );
    if mark.scope_unconfirmed {
        let word = scope_word(&mark);
        r.add(
            "scope",
            false,
            &format!(
                "the person changed the scope to {word}. {} Confirm it: retake scope {} {word} \"new sentence\"",
                allowed_words(&mark),
                mark.id
            ),
        );
    }
    if let Some((kept, said)) = lock_result(song, claim.take) {
        r.add("locked", kept, &said);
    }
    check_render(&mut r, song, &claim, &mark)?;
    let held = check_held(&claim.mixer, &mixer_now(song)?);
    r.add("held", held.passed, &held.sentence);
    if song_print(song)? != fingerprint {
        r.add(
            "steady",
            false,
            "the song changed while it was checked; run retake check again",
        );
    }
    for one in &r.lines {
        say(one);
    }
    let passed = r.failures == 0;
    let unconfirmed_only = mark.scope_unconfirmed && r.failures == 1;
    let failures = if passed || unconfirmed_only {
        earlier
    } else {
        earlier + 1
    };
    retake_song::write_json(
        &check_path(song),
        &crate::state::Checked {
            mark: mark.id,
            fingerprint,
            passed,
            failures,
            scope: scope_word(&mark).into(),
        },
    )
    .map_err(|e| stop(one_line(&e)))?;
    if passed {
        say(&format!(
            "All checks passed. Make it live: retake offer {} --summary \"what changed\"",
            mark.id
        ));
        Ok(0)
    } else {
        if unconfirmed_only {
            say("Confirm the scope and run retake check again.");
        } else if failures >= 3 {
            say(&format!(
                "This mark has failed {failures} checks. Stop and run: retake stuck {} \"what you tried\"",
                mark.id
            ));
        } else {
            say(&format!(
                "Fix the song and run retake check again (failed check {failures} of 3)."
            ));
        }
        Ok(1)
    }
}
