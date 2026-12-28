//! The reach check: files in, plain sentences out. The comparison itself is in retake.checks.

use retake_checks::{lane_reach, Area, Reach, ReachNote, Span};
use retake_song::{load_song, take_dir, Events, Mark, Seconds, Song};

use crate::check::Report;
use crate::measure::LaneAudio;
use crate::scope::{allowed_words, bar_beat, scope_of};
use crate::text::{one_line, stop, Stop};

fn reach_notes(events: &Events) -> Vec<ReachNote> {
    let mut out = Vec::new();
    for e in &events.events {
        let stop_frame = e.stop_frame.unwrap_or(e.start_frame);
        let ring = e.start_frame + Seconds { s: e.ring_s.unwrap_or(0.0) }.frames();
        let chord = e
            .pitches
            .iter()
            .map(|p| p.to_string())
            .collect::<Vec<_>>()
            .join(" ");
        out.push(ReachNote {
            id: e.id.clone(),
            lane: e.lane.clone(),
            sound: e.sound.clone(),
            start: e.start_frame,
            end: e.end_frame.max(ring),
            stop: stop_frame,
            data: format!(
                "{} {} {} {chord}",
                e.end_frame,
                e.level.db,
                e.pitch.unwrap_or(0.0)
            ),
        });
    }
    out
}

fn shape(song: &Song) -> String {
    let mut parts = vec![format!("{} {}", song.tempo, song.beats_per_bar)];
    for s in &song.sections {
        parts.push(format!("{} {}", s.bars, s.name));
    }
    parts.join("\n")
}

fn place(frame: u64, timing: retake_song::Timing) -> String {
    bar_beat(&timing.format_position(timing.beats(Seconds::from_frames(frame))))
}

fn stretch(span: Span, timing: retake_song::Timing) -> String {
    let from = place(span.from + 1, timing);
    let to = place(span.to.saturating_sub(1), timing);
    if from == to {
        format!("at {from}")
    } else {
        format!("from {from} to {to}")
    }
}

fn samples_of(lanes: &[LaneAudio], id: &str) -> Vec<f32> {
    for l in lanes {
        if l.id == id {
            return l.samples.clone();
        }
    }
    Vec::new()
}

/// Fails if a dry lane sounds different outside what the scope of the mark allows.
pub fn check_reach(
    r: &mut Report,
    song: &str,
    take: u64,
    mark: &Mark,
    before: &[LaneAudio],
    after: &[LaneAudio],
    old: &Events,
    new: &Events,
) -> Result<(), Stop> {
    let was = load_song(&take_dir(song, take)).map_err(|e| stop(one_line(&e)))?;
    let now = load_song(song).map_err(|e| stop(one_line(&e)))?;
    let timing = was.song.timing();
    let reach = scope_of(mark);
    let resized = shape(&was.song) != shape(&now.song);
    if resized && reach != Reach::Song {
        r.add(
            "reach",
            false,
            "the tempo, the length or a section changed. Only the person can allow that. Put it back, or use retake ask.",
        );
        return Ok(());
    }
    if mark.range.seconds.len() != 2 {
        return Err(stop(format!("mark {} has no time range", mark.id)));
    }
    let area = Area {
        reach,
        lanes: mark.lanes.clone(),
        sounds: mark.marked_sounds.clone(),
        from: mark.range.seconds[0].frames(),
        to: mark.range.seconds[1].frames(),
        undo: mark.summary.is_some(),
    };
    let mut ids: Vec<String> = before.iter().map(|l| l.id.clone()).collect();
    for l in after {
        if !ids.iter().any(|id| id == &l.id) {
            ids.push(l.id.clone());
        }
    }
    let old_notes = reach_notes(old);
    let new_notes = reach_notes(new);
    let mut changed = Vec::new();
    let mut outside = Vec::new();
    for id in ids {
        let found = lane_reach(
            &area,
            &id,
            &old_notes,
            &new_notes,
            &samples_of(before, &id),
            &samples_of(after, &id),
        );
        if let Some(s) = found.changed {
            changed.push(format!("{id} {}", stretch(s, timing)));
        }
        if let Some(s) = found.outside {
            outside.push(format!("      - {id} {}", stretch(s, timing)));
        }
    }
    if outside.is_empty() {
        let said = if resized {
            "The tempo, the length or a section changed. The scope song allows that.".into()
        } else if changed.is_empty() {
            "No lane sounds different.".into()
        } else {
            format!(
                "Changed: {}. Nothing else sounds different.",
                changed.join(", ")
            )
        };
        r.add("reach", true, &said);
        return Ok(());
    }
    let help = if reach == Reach::Moment {
        "\n      A pattern can repeat. To change one repeat, copy the pattern and place the copy there."
    } else {
        ""
    };
    r.add(
        "reach",
        false,
        &format!(
            "the sound changed where the mark does not allow it:\n{}\n      {}{help}",
            outside.join("\n"),
            allowed_words(mark)
        ),
    );
    Ok(())
}
