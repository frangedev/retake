//! offer, ask, stuck, and propose.

use std::path::Path;

use retake_mixer::{controls, find_control, no_proposals, parse_proposals, Kind, Scope, Spec};
use retake_song::{
    cache_dir, differs_from_take, file_exists, go_live, list_takes, load_mark, load_song,
    read_file_text, render_info_path, save_mark, snapshot_take, MarkState,
};

use crate::build::song_print;
use crate::paths::refuse_links;
use crate::scope::{open_mark, scope_word, short};
use crate::state::{
    drop_work, load_checked, load_claim, mixer_now, pending_dir, remove_path, Claim,
};
use crate::text::{line, one_line, say, stop, Stop};

fn offered_before(song: &str, id: u64, base: u64) -> Result<Option<u64>, Stop> {
    for t in list_takes(song).map_err(|e| stop(one_line(&e)))? {
        if t.number > base
            && t.mark == Some(id)
            && !differs_from_take(song, t.number).map_err(|e| stop(one_line(&e)))?
        {
            return Ok(Some(t.number));
        }
    }
    Ok(None)
}

fn require_claim(song: &str, id: u64) -> Result<Claim, Stop> {
    let Some(claim) = load_claim(song)? else {
        return Err(stop("no mark is in work; run retake next"));
    };
    if claim.mark != id {
        return Err(stop(format!(
            "the mark in work is {}, not {id}",
            claim.mark
        )));
    }
    Ok(claim)
}

/// Validates a proposal value string ("on", "off", or number) against a mixer control spec.
pub fn parse_proposal_value(spec: &Spec, value: &str) -> Result<f32, Stop> {
    let number = if value == "off" {
        if spec.kind != Kind::Toggle && spec.off.is_none() {
            return Err(stop(format!(
                "{} has no off state; give a number from {} to {}",
                spec.key, spec.min, spec.max
            )));
        }
        spec.off.unwrap_or(0.0)
    } else if value == "on" {
        if spec.kind != Kind::Toggle {
            return Err(stop(format!(
                "{} is not a toggle; give a number from {} to {}",
                spec.key, spec.min, spec.max
            )));
        }
        1.0
    } else {
        value.parse::<f64>().map(|n| n as f32).map_err(|_| {
            stop(format!(
                "give a number, on or off, not \"{}\"",
                line(value)
            ))
        })?
    };
    if !number.is_finite() {
        return Err(stop(format!(
            "give a number, on or off, not \"{}\"",
            line(value)
        )));
    }
    let valid_off = spec.off.map(|v| number == v).unwrap_or(false);
    if !valid_off && !(number >= spec.min && number <= spec.max) {
        return Err(stop(format!("{} takes {} to {}", spec.key, spec.min, spec.max)));
    }
    Ok(number)
}

pub fn offer_command(song: &str, id: u64, summary: &str) -> Result<(), Stop> {
    refuse_links(song)?;
    let text = short(summary)?;
    let mut mark = open_mark(song, id)?;
    if mark.state == MarkState::Ready {
        go_live(song, id).map_err(|e| stop(one_line(&e)))?;
        mark.state = MarkState::Kept;
    }
    if mark.state == MarkState::Kept {
        say(&format!("Mark {id} is already live."));
        let active = load_claim(song)?;
        if active.is_none() || active.as_ref().map(|c| c.mark == id).unwrap_or(false) {
            drop_work(song);
        }
        return Ok(());
    }
    if mark.state != MarkState::Working || !mark.claimed {
        return Err(stop(format!(
            "mark {id} is {}, not in work; run retake next",
            mark.state.word()
        )));
    }
    let claim = require_claim(song, id)?;
    let Some(done) = load_checked(song) else {
        return Err(stop("run retake check first"));
    };
    if !done.passed || done.mark != id {
        return Err(stop("the last check did not pass; run retake check"));
    }
    if done.fingerprint != song_print(song)? {
        return Err(stop("the song changed after the check; run retake check again"));
    }
    if mark.scope_unconfirmed {
        return Err(stop(
            "the person changed the scope; run retake check again and confirm it",
        ));
    }
    if done.scope != scope_word(&mark) {
        return Err(stop("the scope changed after the check; run retake check again"));
    }
    let take = if let Some(n) = offered_before(song, id, claim.take)? {
        n
    } else {
        if !differs_from_take(song, claim.take).map_err(|e| stop(one_line(&e)))? {
            return Err(stop(
                "nothing changed; edit song.json or instruments/, or use retake ask or stuck",
            ));
        }
        snapshot_take(song, &text, Some(id))
            .map_err(|e| stop(one_line(&e)))?
            .number
    };
    let cache = cache_dir(song, take);
    if file_exists(&render_info_path(&pending_dir(song))) {
        remove_path(&cache)?;
        retake_song::rename_path(&pending_dir(song), &cache)
            .map_err(|e| stop(format!("cannot move the render ({})", one_line(&e))))?;
    }
    if !file_exists(&render_info_path(&cache)) {
        return Err(stop("the render is gone; run retake check again"));
    }
    let mut now = load_mark(song, id).map_err(|e| stop(one_line(&e)))?;
    if now.state != MarkState::Working {
        return Err(stop(format!(
            "mark {id} changed just now; nothing was offered"
        )));
    }
    now.state = MarkState::Ready;
    now.summary = Some(text);
    now.offered_take = Some(take);
    save_mark(song, &now).map_err(|e| stop(one_line(&e)))?;
    go_live(song, id).map_err(|e| stop(one_line(&e)))?;
    drop_work(song);
    say(&format!(
        "Take {take} is live. Run retake next now; the person may have left another mark."
    ));
    Ok(())
}

pub fn ask_command(song: &str, id: u64, question: &str, answers: &[String]) -> Result<(), Stop> {
    refuse_links(song)?;
    let text = short(question)?;
    if answers.len() > 3 {
        return Err(stop("give at most 3 answers"));
    }
    let mut choices = Vec::new();
    for a in answers {
        choices.push(short(a)?);
    }
    let mut mark = open_mark(song, id)?;
    if mark.state != MarkState::Working || !mark.claimed {
        return Err(stop(format!(
            "mark {id} is {}; only a claimed mark in work can ask",
            mark.state.word()
        )));
    }
    let _ = require_claim(song, id)?;
    mark.state = MarkState::Question;
    mark.question = Some(text);
    mark.answers = choices;
    mark.reply = None;
    mark.claimed = false;
    save_mark(song, &mark).map_err(|e| stop(one_line(&e)))?;
    drop_work(song);
    say("The question is on the card. Run retake next to get the answer.");
    Ok(())
}

pub fn stuck_command(song: &str, id: u64, why: &str) -> Result<(), Stop> {
    refuse_links(song)?;
    let text = short(why)?;
    let mut mark = open_mark(song, id)?;
    if !retake_song::may_change(mark.state, MarkState::Stuck) || !mark.claimed {
        return Err(stop(format!(
            "mark {id} is {}; only a claimed mark in work can be stuck",
            mark.state.word()
        )));
    }
    let _ = require_claim(song, id)?;
    mark.state = MarkState::Stuck;
    mark.summary = Some(text);
    mark.claimed = false;
    let take = retake_song::current_take(song).map_err(|e| stop(one_line(&e)))?;
    if take != 0 && differs_from_take(song, take).map_err(|e| stop(one_line(&e)))? {
        retake_song::restore_take(song, take).map_err(|e| stop(one_line(&e)))?;
        say(&format!(
            "The song is back at take {take}. Your attempt is kept as a take."
        ));
    }
    save_mark(song, &mark).map_err(|e| stop(one_line(&e)))?;
    drop_work(song);
    say(&format!("Mark {id} is stuck."));
    Ok(())
}

pub fn propose_command(song: &str, lane: &str, control: &str, value: &str) -> Result<(), Stop> {
    refuse_links(song)?;
    let scope = if lane == "master" {
        Scope::Master
    } else {
        Scope::Lane
    };
    if scope == Scope::Lane {
        let loaded = load_song(song).map_err(|e| stop(one_line(&e)))?;
        if loaded.song.lane_index(lane).is_none() {
            return Err(stop(format!(
                "there is no lane \"{}\"; use a lane id or master",
                line(lane)
            )));
        }
    }
    let Some(found) = find_control(scope, control) else {
        let keys: Vec<String> = controls()
            .into_iter()
            .filter(|s| s.scope == scope)
            .map(|s| s.key)
            .collect();
        return Err(stop(format!(
            "there is no control \"{}\"; use one of: {}",
            line(control),
            keys.join(", ")
        )));
    };
    let spec = found.spec();
    let number = parse_proposal_value(&spec, value)?;
    let path = Path::new(song)
        .join("proposals.json")
        .to_string_lossy()
        .into_owned();
    let mut all = no_proposals();
    if file_exists(&path) {
        let text = read_file_text(&path).map_err(|e| stop(one_line(&e)))?;
        if !text.trim().is_empty() && text.trim() != "{}" {
            all = parse_proposals(&text).map_err(|_| {
                stop("proposals.json is unreadable; delete it and propose again")
            })?;
        }
    }
    if scope == Scope::Master {
        all.master.insert(control.to_string(), number);
    } else {
        all.lanes
            .entry(lane.to_string())
            .or_default()
            .insert(control.to_string(), number);
    }
    let encoded = serde_json::to_string(&all).map_err(|e| stop(e.to_string()))?;
    retake_song::atomic_write_text(&path, &encoded).map_err(|e| stop(one_line(&e)))?;
    let held = mixer_now(song)?.entry(lane, found).held;
    let how = if held {
        "A person holds this control, so it only shows as a suggestion."
    } else {
        "Retake applies it when it is open."
    };
    say(&format!(
        "Proposed {lane} {control} {}. {how}",
        spec.format(number)
    ));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use retake_mixer::{Control, OFF_DB};

    #[test]
    fn parse_proposal_value_rejects_invalid_controls() {
        let comp = Control::CompOn.spec();
        assert_eq!(parse_proposal_value(&comp, "on").unwrap(), 1.0);
        assert_eq!(parse_proposal_value(&comp, "off").unwrap(), 0.0);

        let level = Control::Level.spec();
        assert_eq!(parse_proposal_value(&level, "off").unwrap(), OFF_DB);
        assert!(parse_proposal_value(&level, "on").is_err());

        let thresh = Control::Threshold.spec();
        assert!(parse_proposal_value(&thresh, "on").is_err());
        assert!(parse_proposal_value(&thresh, "off").is_err());
        assert!(parse_proposal_value(&thresh, "50").is_err());
        assert!(parse_proposal_value(&thresh, "NaN").is_err());
    }
}
