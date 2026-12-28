use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::error::{problem, Problem, SongError};
use crate::files::{file_exists, list_dir, read_json, write_json};
use crate::load::load_song;
use crate::render::{events_path, load_events, render_info_path, Event, Events};
use crate::rules::{load_rules, Rules};
use crate::takes::{cache_dir, current_take, pad3, restore_take, set_current_take};
use crate::units::Seconds;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MarkState {
    Draft,
    Working,
    Question,
    Ready,
    Kept,
    Rejected,
    Stuck,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MarkScope {
    Moment,
    Sound,
    Song,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MarkRange {
    pub from: String,
    pub to: String,
    pub seconds: Vec<Seconds>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MarkEvent {
    pub id: String,
    pub lane: String,
    pub sound: String,
    pub at: String,
    pub source: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MarkParam {
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub unit: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub low: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub high: Option<f64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MarkChange {
    pub take: u64,
    pub offered_take: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scope: Option<MarkScope>,
    #[serde(default)]
    pub scope_by_person: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reading: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Mark {
    pub id: u64,
    pub state: MarkState,
    pub take: u64,
    pub range: MarkRange,
    #[serde(default)]
    pub words: String,
    #[serde(default)]
    pub claimed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offered_take: Option<u64>,
    #[serde(default)]
    pub lanes: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub param: Option<MarkParam>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scope: Option<MarkScope>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reading: Option<String>,
    #[serde(default)]
    pub scope_by_person: bool,
    #[serde(default)]
    pub scope_unconfirmed: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub earlier: Vec<MarkChange>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub marked_sounds: Vec<String>,
    #[serde(default)]
    pub events: Vec<MarkEvent>,
    #[serde(default)]
    pub measured: HashMap<String, f64>,
    #[serde(default)]
    pub rules: Vec<String>,
    #[serde(default)]
    pub nearby_marks: Vec<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub question: Option<String>,
    #[serde(default)]
    pub answers: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reply: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
}

#[derive(Clone, Debug)]
pub struct NewMark {
    pub start: Seconds,
    pub end: Seconds,
    pub words: String,
    pub lanes: Vec<String>,
    pub param: Option<MarkParam>,
}

impl Default for NewMark {
    fn default() -> Self {
        Self {
            start: Seconds { s: 0.0 },
            end: Seconds { s: 0.0 },
            words: String::new(),
            lanes: Vec::new(),
            param: None,
        }
    }
}

pub fn marks_dir(dir: &str) -> String {
    std::path::Path::new(dir).join("marks").to_string_lossy().into_owned()
}
pub fn mark_path(dir: &str, id: u64) -> String {
    std::path::Path::new(&marks_dir(dir))
        .join(format!("{}.json", pad3(id)))
        .to_string_lossy()
        .into_owned()
}

impl MarkState {
    pub fn word(self) -> &'static str {
        match self {
            MarkState::Draft => "draft",
            MarkState::Working => "working",
            MarkState::Question => "question",
            MarkState::Ready => "ready",
            MarkState::Kept => "kept",
            MarkState::Rejected => "rejected",
            MarkState::Stuck => "stuck",
        }
    }
}

pub fn may_change(from: MarkState, to: MarkState) -> bool {
    match from {
        MarkState::Draft => to == MarkState::Working || to == MarkState::Rejected,
        MarkState::Working => {
            to == MarkState::Question
                || to == MarkState::Ready
                || to == MarkState::Stuck
                || to == MarkState::Rejected
                || to == MarkState::Draft
        }
        MarkState::Question => to == MarkState::Working || to == MarkState::Rejected,
        MarkState::Ready => {
            to == MarkState::Kept || to == MarkState::Rejected || to == MarkState::Working
        }
        MarkState::Kept => {
            to == MarkState::Working || to == MarkState::Ready || to == MarkState::Rejected
        }
        MarkState::Rejected => {
            to == MarkState::Draft || to == MarkState::Ready || to == MarkState::Working
        }
        MarkState::Stuck => to == MarkState::Working || to == MarkState::Rejected,
    }
}

pub const NEARBY_SECONDS: f64 = 4.0;

pub fn build_mark(
    id: u64,
    take: u64,
    song: &crate::model::Song,
    events: &Events,
    rules: &Rules,
    others: &[Mark],
    new: &NewMark,
) -> Mark {
    let length = song.length().s;
    let start = new.start.s.clamp(0.0, length);
    let end = new.end.s.clamp(start, length);
    let timing = song.timing();
    let a = Seconds { s: start }.frames();
    let b = Seconds { s: end }.frames().max(a + 1);
    let mut found = Vec::new();
    for e in &events.events {
        if !new.lanes.is_empty() && !new.lanes.contains(&e.lane) {
            continue;
        }
        if e.start_frame < b && e.end_frame > a {
            found.push(MarkEvent {
                id: e.id.clone(),
                lane: e.lane.clone(),
                sound: e.sound.clone(),
                at: e.at.clone(),
                source: e.source.clone(),
            });
        }
    }
    let mut near = Vec::new();
    for m in others {
        if m.id == id || m.range.seconds.len() != 2 || m.state == MarkState::Rejected {
            continue;
        }
        if m.range.seconds[0].s < end + 4.0 && m.range.seconds[1].s > start - 4.0 {
            near.push(m.id);
        }
    }
    Mark {
        id,
        state: MarkState::Draft,
        take,
        range: MarkRange {
            from: timing.format_position(timing.beats(Seconds { s: start })),
            to: timing.format_position(timing.beats(Seconds { s: end })),
            seconds: vec![Seconds { s: start }, Seconds { s: end }],
        },
        words: new.words.clone(),
        claimed: false,
        offered_take: None,
        lanes: new.lanes.clone(),
        param: new.param.clone(),
        scope: None,
        reading: None,
        scope_by_person: false,
        scope_unconfirmed: false,
        earlier: Vec::new(),
        marked_sounds: Vec::new(),
        events: found,
        measured: HashMap::new(),
        rules: rules
            .rules
            .iter()
            .filter(|r| r.on)
            .map(|r| r.sentence.clone())
            .collect(),
        nearby_marks: near,
        question: None,
        answers: Vec::new(),
        reply: None,
        summary: None,
    }
}

pub fn load_mark(dir: &str, id: u64) -> Result<Mark, SongError> {
    read_json(&mark_path(dir, id))
}

pub fn save_mark(dir: &str, mark: &Mark) -> Result<(), SongError> {
    if mark.range.seconds.len() != 2 {
        return Err(problem(
            &mark_path(dir, mark.id),
            "range.seconds",
            "it needs a start and an end",
        ));
    }
    write_json(&mark_path(dir, mark.id), mark)
}

pub struct MarkList {
    pub marks: Vec<Mark>,
    pub problems: Vec<Problem>,
}

fn mark_numbers(dir: &str) -> Result<Vec<u64>, SongError> {
    let mut out = Vec::new();
    for name in list_dir(&marks_dir(dir))? {
        if !name.ends_with(".json") {
            continue;
        }
        let n = name[..name.len() - 5].parse::<u64>().unwrap_or(0);
        if n != 0 {
            out.push(n);
        }
    }
    out.sort();
    Ok(out)
}

pub fn list_marks(dir: &str) -> MarkList {
    let mut out = MarkList {
        marks: Vec::new(),
        problems: Vec::new(),
    };
    let ids = match mark_numbers(dir) {
        Ok(ids) => ids,
        Err(e) => {
            out.problems.extend(e.problems);
            Vec::new()
        }
    };
    for id in ids {
        match load_mark(dir, id) {
            Ok(m) => out.marks.push(m),
            Err(e) => out.problems.extend(e.problems),
        }
    }
    out
}

pub fn next_mark_number(dir: &str) -> Result<u64, SongError> {
    let numbers = mark_numbers(dir)?;
    Ok(if numbers.is_empty() {
        1
    } else {
        numbers[numbers.len() - 1] + 1
    })
}

pub fn create_mark(dir: &str, new: &NewMark) -> Result<Mark, SongError> {
    let loaded = load_song(dir)?;
    for lane in &new.lanes {
        if loaded.song.lane_index(lane).is_none() {
            return Err(problem(
                "new mark",
                "lanes",
                &format!("there is no lane \"{lane}\""),
            ));
        }
    }
    let take = current_take(dir)?;
    let cache = cache_dir(dir, take);
    let events = if file_exists(&events_path(&cache)) {
        load_events(&cache)?
    } else {
        Events {
            events: Vec::new(),
            clips: Vec::new(),
        }
    };
    let others = list_marks(dir);
    let mark = build_mark(
        next_mark_number(dir)?,
        take,
        &loaded.song,
        &events,
        &load_rules(dir)?,
        &others.marks,
        new,
    );
    save_mark(dir, &mark)?;
    Ok(mark)
}

pub fn set_mark_state(dir: &str, id: u64, to: MarkState) -> Result<Mark, SongError> {
    let mut mark = load_mark(dir, id)?;
    if !may_change(mark.state, to) {
        return Err(problem(
            &mark_path(dir, id),
            "state",
            &format!(
                "a {} mark cannot become {}",
                mark.state.word(),
                to.word()
            ),
        ));
    }
    mark.state = to;
    save_mark(dir, &mark)?;
    Ok(mark)
}

pub fn go_live(dir: &str, id: u64) -> Result<(), SongError> {
    let mut mark = load_mark(dir, id)?;
    let Some(take) = mark.offered_take else {
        return Err(problem(&mark_path(dir, id), "offered_take", "it has no take"));
    };
    if !may_change(mark.state, MarkState::Kept) {
        return Err(problem(
            &mark_path(dir, id),
            "state",
            &format!("a {} mark cannot go live", mark.state.word()),
        ));
    }
    if !file_exists(&render_info_path(&cache_dir(dir, take))) {
        return Err(problem(
            &cache_dir(dir, take),
            "",
            &format!("take {take} has no render"),
        ));
    }
    set_current_take(dir, take)?;
    mark.state = MarkState::Kept;
    save_mark(dir, &mark)
}

pub fn change_base(m: &Mark, current: u64) -> Option<u64> {
    let mut take = m.take;
    let mut offered = m.offered_take.unwrap_or(0);
    if m.state != MarkState::Kept {
        if m.state == MarkState::Rejected || m.earlier.is_empty() {
            return None;
        }
        let last = m.earlier.len() - 1;
        take = m.earlier[last].take;
        offered = m.earlier[last].offered_take;
    }
    if offered != 0 && offered == current && take != current && take != 0 {
        Some(take)
    } else {
        None
    }
}

pub fn change_stands(m: &Mark, offered: u64) -> bool {
    if m.state == MarkState::Kept {
        return m.offered_take == Some(offered);
    }
    m.state != MarkState::Rejected
        && !m.earlier.is_empty()
        && m.earlier[m.earlier.len() - 1].offered_take == offered
}

pub fn last_live(marks: &[Mark], current: u64) -> Option<u64> {
    let mut found = None;
    for i in 0..marks.len() {
        if change_base(&marks[i], current).is_some() {
            found = Some(i as u64);
        }
    }
    found
}

pub fn effective_scope(m: &Mark) -> MarkScope {
    match m.scope.unwrap_or(MarkScope::Moment) {
        MarkScope::Moment => MarkScope::Moment,
        MarkScope::Sound => {
            if m.marked_sounds.is_empty() {
                MarkScope::Moment
            } else {
                MarkScope::Sound
            }
        }
        MarkScope::Song => MarkScope::Song,
    }
}

fn reach_rank(s: MarkScope) -> u64 {
    match s {
        MarkScope::Moment => 0,
        MarkScope::Sound => 1,
        MarkScope::Song => 2,
    }
}

fn claimed_work(marks: &[Mark]) -> bool {
    marks
        .iter()
        .any(|m| m.claimed && m.state == MarkState::Working)
}

pub fn narrow_base(marks: &[Mark], id: u64, current: u64) -> Option<u64> {
    if claimed_work(marks) {
        return None;
    }
    let i = last_live(marks, current)? as usize;
    let m = &marks[i];
    if m.id != id || m.state != MarkState::Kept {
        return None;
    }
    let mut base = m.take;
    for k in 0..m.earlier.len() {
        let part = &m.earlier[m.earlier.len() - 1 - k];
        if part.offered_take != base {
            return None;
        }
        base = part.take;
    }
    Some(base)
}

pub fn scope_choices(marks: &[Mark], id: u64, current: u64) -> Vec<MarkScope> {
    let mut out = Vec::new();
    for m in marks {
        if m.id != id || m.reading.is_none() || m.reply.as_deref().unwrap_or("") == UNDO_REQUEST {
            continue;
        }
        let mut floor = 0u64;
        if m.state == MarkState::Working {
            if !m.earlier.is_empty() {
                let part = &m.earlier[m.earlier.len() - 1];
                floor = reach_rank(part.scope.unwrap_or(MarkScope::Moment));
            }
        } else if m.state == MarkState::Kept {
            if narrow_base(marks, id, current).is_none() {
                floor = reach_rank(effective_scope(m));
            }
        } else {
            continue;
        }
        for s in [MarkScope::Moment, MarkScope::Sound, MarkScope::Song] {
            if reach_rank(s) < floor || (s == MarkScope::Sound && m.marked_sounds.is_empty()) {
                continue;
            }
            out.push(s);
        }
    }
    out
}

pub fn back_to_earlier(m: &mut Mark) {
    if m.earlier.is_empty() {
        return;
    }
    let kept = m.earlier.len() - 1;
    let part = m.earlier[kept].clone();
    m.earlier.truncate(kept);
    m.state = MarkState::Kept;
    m.take = part.take;
    m.offered_take = Some(part.offered_take);
    m.summary = part.summary.clone();
    m.scope = part.scope;
    m.scope_by_person = part.scope_by_person;
    m.scope_unconfirmed = false;
    m.reading = part.reading.clone();
    m.claimed = false;
    m.question = None;
    m.answers.clear();
    m.reply = None;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScopeChoice {
    Same,
    Confirm,
    Waiting,
    Wider,
    Narrower,
    Dropped,
    Refused,
}

fn scope_words(s: MarkScope) -> &'static str {
    match s {
        MarkScope::Moment => "moment (only here)",
        MarkScope::Sound => "sound (this sound everywhere)",
        MarkScope::Song => "song (the whole song)",
    }
}

fn hand_back(m: &mut Mark, reply: &str) {
    m.state = MarkState::Working;
    m.claimed = false;
    m.offered_take = None;
    m.question = None;
    m.answers.clear();
    m.reply = Some(reply.to_string());
}

pub fn choose_scope(dir: &str, id: u64, wanted: MarkScope) -> Result<ScopeChoice, SongError> {
    let marks = list_marks(dir).marks;
    let mut mark = load_mark(dir, id)?;
    let current = current_take(dir)?;
    let present = effective_scope(&mark);
    if wanted == present {
        return Ok(ScopeChoice::Same);
    }
    if !scope_choices(&marks, id, current).contains(&wanted) {
        return Ok(ScopeChoice::Refused);
    }
    let mut done = ScopeChoice::Waiting;
    if mark.state == MarkState::Working {
        let dropped = !mark.claimed
            && !mark.earlier.is_empty()
            && reach_rank(wanted)
                == reach_rank(
                    mark.earlier[mark.earlier.len() - 1]
                        .scope
                        .unwrap_or(MarkScope::Moment),
                );
        if dropped {
            back_to_earlier(&mut mark);
            done = ScopeChoice::Dropped;
        } else if mark.claimed {
            mark.scope_unconfirmed = true;
            done = ScopeChoice::Confirm;
        }
    } else if reach_rank(wanted) > reach_rank(present) {
        let Some(offered) = mark.offered_take else {
            return Ok(ScopeChoice::Refused);
        };
        mark.earlier.push(MarkChange {
            take: mark.take,
            offered_take: offered,
            summary: mark.summary.clone(),
            scope: mark.scope,
            scope_by_person: mark.scope_by_person,
            reading: mark.reading.clone(),
        });
        hand_back(
            &mut mark,
            &format!(
                "The person chose the scope {}. Extend your change. Keep what you did.",
                scope_words(wanted)
            ),
        );
        done = ScopeChoice::Wider;
    } else {
        let Some(base) = narrow_base(&marks, id, current) else {
            return Ok(ScopeChoice::Refused);
        };
        if !file_exists(&render_info_path(&cache_dir(dir, base))) {
            return Ok(ScopeChoice::Refused);
        }
        restore_take(dir, base)?;
        mark.take = base;
        mark.earlier.clear();
        mark.summary = None;
        hand_back(
            &mut mark,
            &format!(
                "The person chose the scope {}. Retake took your change back. Make it again in this scope.",
                scope_words(wanted)
            ),
        );
        done = ScopeChoice::Narrower;
    }
    mark.scope = Some(wanted);
    mark.scope_by_person = true;
    save_mark(dir, &mark)?;
    Ok(done)
}

pub const UNDO_REQUEST: &str = "Undo this change. Keep every later change.";

pub fn undo_mark(dir: &str, id: u64) -> Result<bool, SongError> {
    let marks = list_marks(dir).marks;
    let mut mark = load_mark(dir, id)?;
    let extended = mark.state != MarkState::Kept
        && mark.state != MarkState::Rejected
        && !mark.earlier.is_empty();
    if mark.state != MarkState::Kept && !extended {
        return Err(problem(
            &mark_path(dir, id),
            "state",
            &format!("a {} mark has no change to undo", mark.state.word()),
        ));
    }
    let busy = claimed_work(&marks);
    let newest = last_live(&marks, current_take(dir)?)
        .map(|i| marks[i as usize].id == id)
        .unwrap_or(false);
    if extended {
        back_to_earlier(&mut mark);
    }
    if newest && !busy && file_exists(&render_info_path(&cache_dir(dir, mark.take))) {
        restore_take(dir, mark.take)?;
        if mark.earlier.is_empty() {
            mark.state = MarkState::Rejected;
        } else {
            back_to_earlier(&mut mark);
        }
        save_mark(dir, &mark)?;
        return Ok(true);
    }
    mark.state = MarkState::Working;
    mark.claimed = false;
    mark.offered_take = None;
    mark.earlier.clear();
    mark.scope_unconfirmed = false;
    mark.reply = Some(UNDO_REQUEST.to_string());
    save_mark(dir, &mark)?;
    Ok(false)
}

#[allow(dead_code)]
fn _event(_: Event) {}
