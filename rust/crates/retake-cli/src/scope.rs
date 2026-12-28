//! The scope of a mark: what may sound different after the agent's change.

use retake_checks::Reach;
use retake_song::{effective_scope, load_mark, save_mark, Mark, MarkScope};

use crate::paths::refuse_links;
use crate::state::load_claim;
use crate::text::{line, one_line, say, stop, Stop};

/// The scope as the check uses it.
pub fn scope_of(mark: &Mark) -> Reach {
    match effective_scope(mark) {
        MarkScope::Moment => Reach::Moment,
        MarkScope::Sound => Reach::Sound,
        MarkScope::Song => Reach::Song,
    }
}

pub fn scope_word(mark: &Mark) -> &'static str {
    match scope_of(mark) {
        Reach::Moment => "moment",
        Reach::Sound => "sound",
        Reach::Song => "song",
    }
}

/// Records the sounds under the mark once. They stay the same after a change, so that an
/// undo of that change has the same reach.
pub fn keep_sounds(mark: &mut Mark) {
    if !mark.marked_sounds.is_empty() {
        return;
    }
    for e in &mark.events {
        let key = format!("{}/{}", e.lane, e.sound);
        if !mark.marked_sounds.iter().any(|s| s == &key) {
            mark.marked_sounds.push(key);
        }
    }
}

/// "14.2": the bar and the beat.
pub fn bar_beat(position: &str) -> String {
    let parts: Vec<&str> = position.split('.').collect();
    if parts.len() < 2 {
        position.to_string()
    } else {
        format!("{}.{}", parts[0], parts[1])
    }
}

/// What may sound different, in short sentences.
pub fn allowed_words(mark: &Mark) -> String {
    let lanes = if mark.lanes.is_empty() {
        "all lanes".into()
    } else {
        mark.lanes.join(", ")
    };
    match scope_of(mark) {
        Reach::Moment => {
            let from = bar_beat(&mark.range.from);
            let to = bar_beat(&mark.range.to);
            format!(
                "Change only {lanes} from {from} to {to}. The notes there may change for their full length. All other sound must stay the same."
            )
        }
        Reach::Sound => format!(
            "Change only these sounds: {}. You can change them at any time in the song. All other sound must stay the same.",
            mark.marked_sounds.join(", ")
        ),
        Reach::Song => "The person lets you change the whole song.".into(),
    }
}

pub fn short(text: &str) -> Result<String, Stop> {
    let t = line(text).trim().to_string();
    if t.is_empty() {
        return Err(stop("the text is empty"));
    }
    if t.len() > 300 {
        return Err(stop("keep the text under 300 bytes"));
    }
    Ok(t)
}

pub fn open_mark(song: &str, id: u64) -> Result<Mark, Stop> {
    load_mark(song, id).map_err(|e| stop(one_line(&e)))
}

pub fn scope_command(song: &str, id: u64, scope: &str, sentence: &str) -> Result<(), Stop> {
    refuse_links(song)?;
    let wanted = if scope == "moment" {
        MarkScope::Moment
    } else if scope == "sound" {
        MarkScope::Sound
    } else if scope == "song" {
        MarkScope::Song
    } else {
        return Err(stop(format!(
            "the scope is moment or sound, not \"{}\"",
            line(scope)
        )));
    };
    let text = short(sentence)?;
    let mut mark = open_mark(song, id)?;
    if wanted == MarkScope::Song && !(mark.scope_by_person && mark.scope == Some(MarkScope::Song)) {
        return Err(stop("only the person can set the scope song; use retake ask"));
    }
    let claimed = load_claim(song)?.map(|c| c.mark == id).unwrap_or(false);
    if mark.state != retake_song::MarkState::Working || !claimed {
        return Err(stop(format!("mark {id} is not in work; run retake next")));
    }
    if mark.scope_by_person && mark.scope != Some(wanted) {
        return Err(stop(format!(
            "the person set the scope {} for mark {id}; keep it, or use retake ask",
            scope_word(&mark)
        )));
    }
    if wanted == MarkScope::Sound && mark.marked_sounds.is_empty() {
        return Err(stop(format!(
            "there is no note under mark {id}, so it has no sound; use moment"
        )));
    }
    mark.scope = Some(wanted);
    mark.reading = Some(text);
    mark.scope_unconfirmed = false;
    save_mark(song, &mark).map_err(|e| stop(one_line(&e)))?;
    say(&allowed_words(&mark));
    Ok(())
}
