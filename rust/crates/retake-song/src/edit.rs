use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::arrange::{
    apply_clips, clip_copy, merge_clips, placed, spots_for_lock, ClipEdit,
};
use crate::error::{problem, SongError};
use crate::files::decode_json;
use crate::jsontext::{cut, items, member, members, num_text, skip_blank, splice, value_end};
use crate::model::{
    note_copy, parse_pitch, same_note, Lane, Note, Pattern, Song,
};
use crate::takes::{list_takes, take_files, write_take, TakeInfo};
use crate::units::{Beats, Db};
use crate::validate::note_sound;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NoteEdit {
    pub pattern: String,
    pub before: Note,
    pub after: Note,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub restore: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum HandOp {
    Edit { edit: NoteEdit },
    Clip { edit: ClipEdit },
    Record { edit: crate::record::RecordEdit },
    Track { edit: crate::tracks::TrackEdit },
}

fn default_false() -> bool {
    false
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct HandFile {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub edits: Vec<NoteEdit>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub clips: Vec<ClipEdit>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub recordings: Vec<crate::record::RecordEdit>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tracks: Vec<crate::tracks::TrackEdit>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ops: Vec<HandOp>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub keep: Vec<u64>,
}

#[derive(Clone, Debug)]
pub struct Applied {
    pub text: String,
    pub old: String,
}

fn db_of(x: Option<Db>) -> Option<f64> {
    x.map(|d| d.db)
}

fn same_start(a: &Note, b: &Note) -> bool {
    a.sound == b.sound && a.at == b.at && a.shift.unwrap_or(0.0) == b.shift.unwrap_or(0.0)
}

fn notes_array(text: &str, p: u64) -> Option<usize> {
    let b = text.as_bytes();
    let root = skip_blank(b, 0);
    let patterns = member(text, root, "patterns")?;
    let list = items(b, patterns);
    if p as usize >= list.len() {
        return None;
    }
    member(text, list[p as usize], "notes")
}

pub fn note_span(text: &str, p: u64, n: u64) -> Option<(usize, usize)> {
    let b = text.as_bytes();
    let array = notes_array(text, p)?;
    let list = items(b, array);
    if n as usize >= list.len() {
        return None;
    }
    Some((list[n as usize], value_end(b, list[n as usize])))
}

fn quoted(x: &Option<String>) -> Option<String> {
    x.as_ref()
        .map(|t| serde_json::to_string(t).unwrap_or_else(|_| "\"\"".into()))
}
fn numbered(x: Option<f64>) -> Option<String> {
    x.map(num_text)
}
fn flag(x: Option<bool>) -> Option<String> {
    x.map(|t| if t { "true".into() } else { "false".into() })
}

fn fields(n: &Note) -> Vec<(&'static str, Option<String>)> {
    vec![
        ("at", Some(serde_json::to_string(&n.at).unwrap_or_else(|_| "\"\"".into()))),
        ("len", Some(num_text(n.len))),
        ("sound", quoted(&n.sound)),
        ("pitch", quoted(&n.pitch)),
        ("level", numbered(db_of(n.level))),
        ("from", quoted(&n.from)),
        ("vowel", quoted(&n.vowel)),
        ("shift", numbered(n.shift)),
        ("hand", flag(n.hand)),
        ("off", flag(n.off)),
    ]
}

fn put_field(object: &str, key: &str, value: Option<String>) -> String {
    let list = members(object, 0);
    for i in 0..list.len() {
        if list[i].key != key {
            continue;
        }
        if let Some(v) = value {
            return format!(
                "{}{}{}",
                cut(object, 0, list[i].from),
                v,
                cut(object, list[i].to, object.len())
            );
        }
        let from = if i == 0 { list[i].key_at } else { list[i - 1].to };
        let to = if i == 0 && list.len() > 1 {
            list[1].key_at
        } else {
            list[i].to
        };
        return format!("{}{}", cut(object, 0, from), cut(object, to, object.len()));
    }
    let Some(v) = value else {
        return object.to_string();
    };
    if list.is_empty() {
        return format!("{{\"{key}\": {v}}}");
    }
    let at = list[list.len() - 1].to;
    format!(
        "{}, \"{key}\": {v}{}",
        cut(object, 0, at),
        cut(object, at, object.len())
    )
}

fn rewrite(object: &str, from: &Note, to: &Note) -> String {
    let old = fields(from);
    let new = fields(to);
    let mut out = object.to_string();
    for i in 0..old.len() {
        if old[i].1 != new[i].1 {
            out = put_field(&out, old[i].0, new[i].1.clone());
        }
    }
    out
}

fn read_note(object: &str) -> Option<Note> {
    decode_json("song.json", object).ok()
}

fn new_object(old: &str, found: &Note, e: &NoteEdit) -> String {
    if let Some(text) = &e.restore {
        if let Some(n) = read_note(text) {
            if same_note(&n, &e.after) {
                return text.clone();
            }
        }
    }
    rewrite(old, found, &e.after)
}

fn parsed(text: &str) -> Result<Song, SongError> {
    decode_json("song.json", text)
}

pub fn apply_edit(text: &str, e: &NoteEdit) -> Result<Applied, SongError> {
    let song = parsed(text)?;
    let Some(p) = song.pattern_index(&e.pattern) else {
        return Err(problem(
            "song.json",
            "patterns",
            &format!("there is no pattern \"{}\"", e.pattern),
        ));
    };
    for n in 0..song.patterns[p as usize].notes.len() {
        if !same_note(&song.patterns[p as usize].notes[n], &e.before) {
            continue;
        }
        let Some(span) = note_span(text, p, n as u64) else {
            break;
        };
        let old = cut(text, span.0, span.1);
        let object = new_object(&old, &song.patterns[p as usize].notes[n], e);
        return Ok(Applied {
            text: splice(text, span, &object),
            old,
        });
    }
    Err(problem(
        "song.json",
        &format!("patterns[{p}].notes"),
        &format!(
            "the note at {} of \"{}\" changed meanwhile",
            e.before.at, e.pattern
        ),
    ))
}

pub fn merge_edit(working: &str, base: &str, e: &NoteEdit) -> Result<String, SongError> {
    if let Ok(done) = apply_edit(working, e) {
        return Ok(done.text);
    }
    let song = parsed(working)?;
    let Some(p) = song.pattern_index(&e.pattern) else {
        return Ok(working.to_string());
    };
    let notes = &song.patterns[p as usize].notes;
    let mut found: Option<usize> = None;
    for n in 0..notes.len() {
        if found.is_none() && same_start(&notes[n], &e.before) {
            found = Some(n);
        }
    }
    for n in 0..notes.len() {
        if found.is_none() && same_start(&notes[n], &e.after) {
            found = Some(n);
        }
    }
    if found.is_none() {
        let old = parsed(base)?;
        if let Some(q) = old.pattern_index(&e.pattern) {
            if old.patterns[q as usize].notes.len() == notes.len() {
                for n in 0..notes.len() {
                    if !same_note(&old.patterns[q as usize].notes[n], &e.before) {
                        continue;
                    }
                    let known = old.patterns[q as usize]
                        .notes
                        .iter()
                        .any(|other| same_note(other, &notes[n]));
                    if !known {
                        found = Some(n);
                    }
                }
            }
        }
    }
    if let Some(n) = found {
        let Some(span) = note_span(working, p, n as u64) else {
            return Ok(working.to_string());
        };
        let object = new_object(&cut(working, span.0, span.1), &notes[n], e);
        return Ok(splice(working, span, &object));
    }
    let blank = Note {
        at: e.after.at.clone(),
        len: e.after.len,
        sound: None,
        pitch: None,
        level: None,
        from: None,
        vowel: None,
        shift: None,
        hand: None,
        off: None,
    };
    let object = rewrite(
        &format!(
            "{{\"at\": {}, \"len\": {}}}",
            serde_json::to_string(&e.after.at).unwrap_or_else(|_| "\"\"".into()),
            num_text(e.after.len)
        ),
        &blank,
        &e.after,
    );
    let Some(array) = notes_array(working, p) else {
        return Ok(working.to_string());
    };
    let b = working.as_bytes();
    let list = items(b, array);
    if list.is_empty() {
        return Ok(format!(
            "{}{}{}",
            cut(working, 0, array + 1),
            object,
            cut(working, array + 1, working.len())
        ));
    }
    let at = value_end(b, list[list.len() - 1]);
    let mut line_start = list[list.len() - 1];
    while line_start > 0 && b[line_start - 1] == b' ' {
        line_start -= 1;
    }
    let pad = cut(working, line_start, list[list.len() - 1]);
    Ok(format!(
        "{},\n{pad}{object}{}",
        cut(working, 0, at),
        cut(working, at, working.len())
    ))
}

pub fn pitch_name(midi: f64, flats: bool) -> String {
    let m = midi.round().clamp(12.0, 119.0) as u64;
    crate::model::format_pitch(m, flats)
}

pub fn transpose(text: &str, semitones: i64, flats: bool) -> String {
    let mut out = Vec::new();
    for one in text.split(' ') {
        if let Some(m) = parse_pitch(one) {
            out.push(pitch_name(m + semitones as f64, flats));
        } else {
            out.push(one.to_string());
        }
    }
    out.join(" ")
}

pub fn db_text(x: f64) -> String {
    let tenths = (x.abs() * 10.0).round() as u64;
    let sign = if x < 0.0 && tenths > 0 { "-" } else { "" };
    format!("{sign}{}.{} dB", tenths / 10, tenths % 10)
}

pub fn note_name(sound: &str, n: &Note) -> String {
    n.pitch.clone().unwrap_or_else(|| sound.to_string())
}

pub fn edit_words(lane: &Lane, e: &NoteEdit) -> String {
    let a = &e.before;
    let b = &e.after;
    let sound = note_sound(lane, a);
    let name = note_name(&sound, a);
    if a.off != b.off {
        return if b.off == Some(true) {
            format!("{} {name} at {} deleted", lane.id, a.at)
        } else {
            format!("{} {name} at {} back", lane.id, a.at)
        };
    }
    if a.hand == Some(true) && b.hand != Some(true) {
        return format!("unlocked {} {name} at {}", lane.id, a.at);
    }
    if a.pitch != b.pitch {
        return format!("{} {name} to {}", lane.id, note_name(&sound, b));
    }
    if a.at != b.at || a.shift != b.shift {
        return format!("{} {name} from {} to {}", lane.id, a.at, b.at);
    }
    if a.len != b.len {
        return format!(
            "{} {name} length {} to {}",
            lane.id,
            num_text(a.len),
            num_text(b.len)
        );
    }
    format!(
        "{} {name} {} to {}",
        lane.id,
        db_text(db_of(a.level).unwrap_or(0.0)),
        db_text(db_of(b.level).unwrap_or(0.0))
    )
}

fn by_place(song: &Song) -> Result<HashMap<String, Vec<Note>>, SongError> {
    let mut out: HashMap<String, Vec<Note>> = HashMap::new();
    for spot in spots_for_lock(song)? {
        let n = &song.patterns[spot.pattern as usize].notes[spot.note as usize];
        let key = place_key(&song.lanes[spot.lane as usize], n, spot.beat);
        out.entry(key).or_default().push(note_copy(n));
    }
    Ok(out)
}

fn place_key(lane: &Lane, n: &Note, beat: f64) -> String {
    format!(
        "{}/{}@{}",
        lane.id,
        note_sound(lane, n),
        (beat * 100000.0).round()
    )
}

fn same_values(a: &Note, b: &Note) -> bool {
    let mut x = note_copy(a);
    x.at = b.at.clone();
    x.sound = b.sound.clone();
    x.hand = b.hand;
    same_note(&x, b)
}

fn locked_like(list: &[Note], n: &Note) -> u64 {
    list.iter()
        .filter(|m| m.hand == Some(true) && same_values(m, n))
        .count() as u64
}

fn sounding(list: &[Note]) -> u64 {
    list.iter().filter(|m| m.off != Some(true)).count() as u64
}

pub fn lock_breaks(base: &Song, now: &Song) -> Result<Vec<String>, SongError> {
    let mut out = Vec::new();
    let timing = base.timing();
    let were = by_place(base)?;
    let are = by_place(now)?;
    let mut told = HashSet::new();
    for spot in spots_for_lock(base)? {
        let p = &base.patterns[spot.pattern as usize];
        let n = &p.notes[spot.note as usize];
        if n.hand != Some(true) {
            continue;
        }
        let lane = &base.lanes[spot.lane as usize];
        let name = format!(
            "{} {} at {} of pattern \"{}\"",
            lane.id,
            note_name(&note_sound(lane, n), n),
            n.at,
            p.name
        );
        if told.contains(&name) {
            continue;
        }
        let key = place_key(lane, n, spot.beat);
        let before = were.get(&key).cloned().unwrap_or_default();
        let after = are.get(&key).cloned().unwrap_or_default();
        let bar = timing.format_position(Beats {
            beats: spot.nominal,
        });
        let mut problem_text = String::new();
        if n.off == Some(true) && sounding(&after) > sounding(&before) {
            problem_text = format!("the person deleted it, and a note plays at bar {bar}");
        } else if locked_like(&after, n) < locked_like(&before, n) {
            let unlocked = after.iter().any(|m| same_values(m, n));
            problem_text = if after.is_empty() {
                format!("it was moved or deleted at bar {bar}")
            } else if unlocked {
                format!("it lost its \"hand\" key at bar {bar}")
            } else {
                format!("it was changed at bar {bar}")
            };
        }
        if !problem_text.is_empty() {
            out.push(format!("{name}: {problem_text}"));
            told.insert(name);
        }
    }
    Ok(out)
}

pub fn take_with(dir: &str, n: u64, song: &str) -> Result<Vec<(String, String)>, SongError> {
    let mut files = take_files(dir, n)?;
    files[0] = ("song.json".into(), song.to_string());
    Ok(files)
}

pub fn take_of_files(dir: &str, files: &[(String, String)]) -> Result<Option<u64>, SongError> {
    let mut found = None;
    for t in list_takes(dir)? {
        if files == take_files(dir, t.number)?.as_slice() {
            found = Some(t.number);
        }
    }
    Ok(found)
}

pub fn hand_take(dir: &str, files: Vec<(String, String)>, note: &str) -> Result<TakeInfo, SongError> {
    write_take(dir, files, note, None, Some(true))
}

pub fn note_edit_copy(e: &NoteEdit) -> NoteEdit {
    e.clone()
}

pub fn hand_op_copy(op: &HandOp) -> HandOp {
    op.clone()
}

pub fn ordered_hand_ops(file: &HandFile) -> Vec<HandOp> {
    if !file.ops.is_empty() {
        return file.ops.iter().map(hand_op_copy).collect();
    }
    let mut out = Vec::new();
    for e in &file.edits {
        out.push(HandOp::Edit {
            edit: note_edit_copy(e),
        });
    }
    for c in &file.clips {
        out.push(HandOp::Clip {
            edit: ClipEdit {
                removed: c.removed.iter().map(clip_copy).collect(),
                added: c.added.iter().map(clip_copy).collect(),
                restore: c.restore.clone(),
            },
        });
    }
    for r in &file.recordings {
        out.push(HandOp::Record {
            edit: crate::record::record_edit_copy(r),
        });
    }
    for tr in &file.tracks {
        out.push(HandOp::Track {
            edit: crate::tracks::track_edit_copy(tr),
        });
    }
    out
}

pub fn apply_hand_op(text: &str, op: &HandOp) -> Result<Applied, SongError> {
    match op {
        HandOp::Edit { edit } => apply_edit(text, edit),
        HandOp::Clip { edit } => apply_clips(text, edit),
        HandOp::Record { edit } => crate::record::apply_record(text, edit),
        HandOp::Track { edit } => crate::tracks::apply_track(text, edit),
    }
}

pub fn apply_hand_ops(text: &str, ops: &[HandOp]) -> Result<String, SongError> {
    let mut cur = text.to_string();
    for op in ops {
        cur = apply_hand_op(&cur, op)?.text;
    }
    Ok(cur)
}

pub fn merge_hand_ops(
    working: &str,
    initial_text: &str,
    rendered_text: &str,
    ops: &[HandOp],
) -> Result<String, SongError> {
    if working == initial_text {
        return Ok(rendered_text.to_string());
    }
    let mut merged = working.to_string();
    let mut replay_idx = 0usize;
    let mut replay_text = initial_text.to_string();
    for i in 0..ops.len() {
        match &ops[i] {
            HandOp::Edit { edit } => {
                if let Ok(done) = apply_edit(&merged, edit) {
                    merged = done.text;
                } else {
                    while replay_idx < i {
                        replay_text = apply_hand_op(&replay_text, &ops[replay_idx])?.text;
                        replay_idx += 1;
                    }
                    merged = merge_edit(&merged, &replay_text, edit)?;
                }
            }
            HandOp::Clip { edit } => {
                if let Ok(done) = apply_clips(&merged, edit) {
                    merged = done.text;
                } else {
                    while replay_idx <= i {
                        replay_text = apply_hand_op(&replay_text, &ops[replay_idx])?.text;
                        replay_idx += 1;
                    }
                    merged = merge_clips(&merged, &replay_text, edit)?;
                }
            }
            HandOp::Record { edit } => {
                let mut plain = crate::record::record_edit_copy(edit);
                plain.restore = None;
                if let Ok(done) = crate::record::apply_record(&merged, &plain) {
                    merged = done.text;
                } else {
                    while replay_idx <= i {
                        replay_text = apply_hand_op(&replay_text, &ops[replay_idx])?.text;
                        replay_idx += 1;
                    }
                    merged = crate::record::merge_record(&merged, &replay_text, edit)?;
                }
            }
            HandOp::Track { edit } => {
                if let Ok(done) = crate::tracks::apply_track_with(&merged, edit, false, None) {
                    merged = done.text;
                } else if edit.add {
                    while replay_idx <= i {
                        replay_text = apply_hand_op(&replay_text, &ops[replay_idx])?.text;
                        replay_idx += 1;
                    }
                    merged = crate::tracks::merge_track_from(&merged, &replay_text, edit)?;
                }
            }
        }
    }
    Ok(merged)
}

pub fn renders_to_drop(takes: &[TakeInfo], rendered: &[u64], keep: &[u64], most: u64) -> Vec<u64> {
    let mut hand: Vec<u64> = takes
        .iter()
        .filter(|t| t.hand == Some(true) && rendered.contains(&t.number))
        .map(|t| t.number)
        .collect();
    hand.sort();
    let extra = hand.len().saturating_sub(most as usize);
    let mut out = Vec::new();
    for n in hand {
        if out.len() < extra && !keep.contains(&n) {
            out.push(n);
        }
    }
    out
}

#[allow(dead_code)]
fn _keep_placed(song: &Song) {
    let _ = placed(song);
    let _ = default_false;
    let _ = Pattern {
        name: String::new(),
        lane: String::new(),
        bars: 0,
        swing: None,
        notes: Vec::new(),
        controllers: Vec::new(),
    };
}
