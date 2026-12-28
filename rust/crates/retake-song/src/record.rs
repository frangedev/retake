use serde::{Deserialize, Serialize};

use crate::arrange::{
    apply_clips, clip_copy, clips_of, merge_clips, rearrange, same_clips, ClipEdit, ClipPlace,
};
use crate::edit::Applied;
use crate::error::{problem, SongError};
use crate::files::decode_json;
use crate::jsontext::{cut, items, member, num_text, skip_blank, splice, value_end};
use crate::model::{
    pattern_copy, same_lanes, same_pattern, same_sections, Controller, Note, Pattern, Song,
};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RecordEdit {
    pub pattern: Pattern,
    pub clips: ClipEdit,
    #[serde(default)]
    pub undo: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub restore: Option<String>,
}

pub fn record_edit_copy(e: &RecordEdit) -> RecordEdit {
    RecordEdit {
        pattern: pattern_copy(&e.pattern),
        clips: ClipEdit {
            removed: e.clips.removed.iter().map(clip_copy).collect(),
            added: e.clips.added.iter().map(clip_copy).collect(),
            restore: e.clips.restore.clone(),
        },
        undo: e.undo,
        restore: e.restore.clone(),
    }
}

fn note_text(n: &Note) -> String {
    let mut parts = vec![
        format!(
            "\"at\": {}",
            serde_json::to_string(&n.at).unwrap_or_else(|_| "\"\"".into())
        ),
        format!("\"len\": {}", num_text(n.len)),
    ];
    if let Some(s) = &n.sound {
        parts.push(format!(
            "\"sound\": {}",
            serde_json::to_string(s).unwrap_or_else(|_| "\"\"".into())
        ));
    }
    if let Some(p) = &n.pitch {
        parts.push(format!(
            "\"pitch\": {}",
            serde_json::to_string(p).unwrap_or_else(|_| "\"\"".into())
        ));
    }
    if let Some(d) = n.level {
        parts.push(format!("\"level\": {}", num_text(d.db)));
    }
    if let Some(f) = &n.from {
        parts.push(format!(
            "\"from\": {}",
            serde_json::to_string(f).unwrap_or_else(|_| "\"\"".into())
        ));
    }
    if let Some(v) = &n.vowel {
        parts.push(format!(
            "\"vowel\": {}",
            serde_json::to_string(v).unwrap_or_else(|_| "\"\"".into())
        ));
    }
    if let Some(sh) = n.shift {
        parts.push(format!("\"shift\": {}", num_text(sh)));
    }
    if let Some(h) = n.hand {
        parts.push(format!("\"hand\": {}", if h { "true" } else { "false" }));
    }
    if let Some(o) = n.off {
        parts.push(format!("\"off\": {}", if o { "true" } else { "false" }));
    }
    format!("{{{}}}", parts.join(", "))
}

fn controller_text(c: &Controller) -> String {
    let pts: Vec<String> = c
        .points
        .iter()
        .map(|pt| {
            format!(
                "{{\"beat\": {}, \"value\": {}}}",
                num_text(pt.beat),
                num_text(pt.value)
            )
        })
        .collect();
    let cc_part = match c.cc {
        Some(n) => format!(", \"cc\": {n}"),
        None => String::new(),
    };
    format!(
        "{{\"name\": {}{cc_part}, \"points\": [{}]}}",
        serde_json::to_string(&c.name).unwrap_or_else(|_| "\"\"".into()),
        pts.join(", ")
    )
}

fn pattern_text(p: &Pattern) -> String {
    let mut out = format!(
        "{{\n      \"name\": {},\n      \"lane\": {},\n      \"bars\": {},",
        serde_json::to_string(&p.name).unwrap_or_else(|_| "\"\"".into()),
        serde_json::to_string(&p.lane).unwrap_or_else(|_| "\"\"".into()),
        p.bars
    );
    if let Some(w) = p.swing {
        out.push_str(&format!("\n      \"swing\": {},", num_text(w)));
    }
    if p.notes.is_empty() {
        out.push_str("\n      \"notes\": []");
    } else {
        let lines: Vec<String> = p.notes.iter().map(note_text).collect();
        out.push_str(&format!(
            "\n      \"notes\": [\n        {}\n      ]",
            lines.join(",\n        ")
        ));
    }
    if !p.controllers.is_empty() {
        let clines: Vec<String> = p.controllers.iter().map(controller_text).collect();
        out.push_str(&format!(
            ",\n      \"controllers\": [\n        {}\n      ]",
            clines.join(",\n        ")
        ));
    }
    format!("{out}\n    }}")
}

pub(crate) fn add_pattern_text(text: &str, p: &Pattern) -> Result<String, SongError> {
    let b = text.as_bytes();
    let Some(open) = member(text, skip_blank(b, 0), "patterns") else {
        return Err(problem("song.json", "patterns", "there is no patterns array"));
    };
    let close = value_end(b, open);
    let starts = items(b, open);
    let mut lines: Vec<String> = starts
        .iter()
        .map(|&s| cut(text, s, value_end(b, s)))
        .collect();
    lines.push(pattern_text(p));
    let lead = if starts.is_empty() {
        "\n    ".to_string()
    } else {
        cut(text, open + 1, starts[0])
    };
    let tail = if starts.is_empty() {
        "\n  ".to_string()
    } else {
        cut(text, value_end(b, starts[starts.len() - 1]), close.saturating_sub(1))
    };
    let between = if lead.contains('\n') {
        format!(",{lead}")
    } else {
        ", ".to_string()
    };
    Ok(splice(
        text,
        (open, close),
        &format!("[{lead}{}{tail}]", lines.join(&between)),
    ))
}

pub(crate) fn remove_pattern_text(text: &str, name: &str) -> Result<String, SongError> {
    let song: Song = decode_json("song.json", text)?;
    let Some(idx) = song.pattern_index(name) else {
        return Ok(text.to_string());
    };
    if song.arrangement.iter().any(|pl| pl.pattern == name) {
        return Ok(text.to_string());
    }
    let b = text.as_bytes();
    let Some(open) = member(text, skip_blank(b, 0), "patterns") else {
        return Err(problem("song.json", "patterns", "there is no patterns array"));
    };
    let close = value_end(b, open);
    let starts = items(b, open);
    let lines: Vec<String> = starts
        .iter()
        .enumerate()
        .filter(|(i, _)| *i as u64 != idx)
        .map(|(_, &s)| cut(text, s, value_end(b, s)))
        .collect();
    if lines.is_empty() {
        return Ok(splice(text, (open, close), "[]"));
    }
    let lead = cut(text, open + 1, starts[0]);
    let tail = cut(text, value_end(b, starts[starts.len() - 1]), close.saturating_sub(1));
    let between = if lead.contains('\n') {
        format!(",{lead}")
    } else {
        ", ".to_string()
    };
    Ok(splice(
        text,
        (open, close),
        &format!("[{lead}{}{tail}]", lines.join(&between)),
    ))
}

pub fn same_song_outside_record(a: &Song, b: &Song, pat_name: &str) -> bool {
    if a.format != b.format
        || a.name != b.name
        || a.engine_version != b.engine_version
        || a.tempo != b.tempo
        || a.beats_per_bar != b.beats_per_bar
        || !same_sections(&a.sections, &b.sections)
        || !same_lanes(&a.lanes, &b.lanes)
    {
        return false;
    }
    let mut ia = 0usize;
    let mut ib = 0usize;
    loop {
        while ia < a.patterns.len() && a.patterns[ia].name == pat_name {
            ia += 1;
        }
        while ib < b.patterns.len() && b.patterns[ib].name == pat_name {
            ib += 1;
        }
        if ia >= a.patterns.len() || ib >= b.patterns.len() {
            return ia >= a.patterns.len() && ib >= b.patterns.len();
        }
        if !same_pattern(&a.patterns[ia], &b.patterns[ib]) {
            return false;
        }
        ia += 1;
        ib += 1;
    }
}

pub fn apply_record(text: &str, e: &RecordEdit) -> Result<Applied, SongError> {
    let old = text.to_string();
    let song: Song = decode_json("song.json", text)?;
    if e.undo {
        if let Some(kept) = &e.restore {
            if let (Some(want_clips), Ok(restored)) = (
                rearrange(&clips_of(&song), &e.clips),
                decode_json::<Song>("song.json", kept),
            ) {
                if same_clips(&clips_of(&restored), &want_clips)
                    && restored.pattern_index(&e.pattern.name).is_none()
                    && same_song_outside_record(&song, &restored, &e.pattern.name)
                {
                    return Ok(Applied {
                        text: kept.clone(),
                        old,
                    });
                }
            }
        }
        let step1 = apply_clips(text, &e.clips)?.text;
        let step2 = remove_pattern_text(&step1, &e.pattern.name)?;
        return Ok(Applied { text: step2, old });
    }
    if song.pattern_index(&e.pattern.name).is_some() {
        return Err(problem(
            "song.json",
            "patterns",
            &format!("pattern \"{}\" already exists", e.pattern.name),
        ));
    }
    let with_pat = add_pattern_text(text, &e.pattern)?;
    let done = apply_clips(&with_pat, &e.clips)?;
    Ok(Applied {
        text: done.text,
        old,
    })
}

pub fn merge_record(working: &str, after: &str, e: &RecordEdit) -> Result<String, SongError> {
    let mut plain = record_edit_copy(e);
    plain.restore = None;
    if let Ok(done) = apply_record(working, &plain) {
        return Ok(done.text);
    }
    let song: Song = decode_json("song.json", working)?;
    if plain.undo {
        let merged = merge_clips(working, after, &plain.clips)?;
        return remove_pattern_text(&merged, &plain.pattern.name);
    }
    let with_pat = if song.pattern_index(&plain.pattern.name).is_some() {
        working.to_string()
    } else {
        add_pattern_text(working, &plain.pattern)?
    };
    merge_clips(&with_pat, after, &plain.clips)
}

pub fn record_words(e: &RecordEdit) -> String {
    if e.undo {
        return format!("undid recording {}", e.pattern.name);
    }
    let n = e.pattern.notes.len();
    let c = e.pattern.controllers.len();
    if n > 0 && c > 0 {
        return format!(
            "recorded {} ({n} {}, {c} {})",
            e.pattern.name,
            if n == 1 { "note" } else { "notes" },
            if c == 1 { "controller" } else { "controllers" }
        );
    }
    if n > 0 {
        return format!(
            "recorded {} ({n} {})",
            e.pattern.name,
            if n == 1 { "note" } else { "notes" }
        );
    }
    if c > 0 {
        return format!(
            "recorded {} ({c} {})",
            e.pattern.name,
            if c == 1 { "controller" } else { "controllers" }
        );
    }
    format!("recorded {}", e.pattern.name)
}

#[allow(dead_code)]
fn _clip_place(_: ClipPlace) {}
