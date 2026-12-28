use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::arrange::{apply_clips, clip_copy, ClipEdit, ClipPlace};
use crate::edit::Applied;
use crate::error::{problem, SongError};
use crate::files::decode_json;
use crate::jsontext::{cut, items, member, skip_blank, splice, value_end};
use crate::model::{
    pattern_copy, same_lane, same_pattern, same_placement, same_sections, Lane, Pattern, Song,
};
use crate::record::{add_pattern_text, remove_pattern_text};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TrackEdit {
    pub add: bool,
    pub lane: Lane,
    #[serde(default)]
    pub index: u64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub patterns: Vec<Pattern>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub clips: Vec<ClipPlace>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub restore: Option<String>,
}

pub fn lane_copy(l: &Lane) -> Lane {
    l.clone()
}

pub fn track_edit_copy(e: &TrackEdit) -> TrackEdit {
    TrackEdit {
        add: e.add,
        lane: lane_copy(&e.lane),
        index: e.index,
        patterns: e.patterns.iter().map(pattern_copy).collect(),
        clips: e.clips.iter().map(clip_copy).collect(),
        restore: e.restore.clone(),
    }
}

fn lane_text(l: &Lane) -> String {
    let snds: Vec<String> = l
        .sounds
        .iter()
        .map(|s| serde_json::to_string(s).unwrap_or_else(|_| "\"\"".into()))
        .collect();
    format!(
        "{{\"id\": {}, \"name\": {}, \"sounds\": [{}]}}",
        serde_json::to_string(&l.id).unwrap_or_else(|_| "\"\"".into()),
        serde_json::to_string(&l.name).unwrap_or_else(|_| "\"\"".into()),
        snds.join(", ")
    )
}

fn insert_lane_text(text: &str, l: &Lane, index: u64) -> Result<String, SongError> {
    let b = text.as_bytes();
    let Some(open) = member(text, skip_blank(b, 0), "lanes") else {
        return Err(problem("song.json", "lanes", "there is no lanes array"));
    };
    let close = value_end(b, open);
    let starts = items(b, open);
    let pos = (index as usize).min(starts.len());
    let mut lines = Vec::new();
    for i in 0..starts.len() {
        if i == pos {
            lines.push(lane_text(l));
        }
        lines.push(cut(text, starts[i], value_end(b, starts[i])));
    }
    if pos == starts.len() {
        lines.push(lane_text(l));
    }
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

fn remove_lane_text(text: &str, lane_id: &str) -> Result<String, SongError> {
    let song: Song = decode_json("song.json", text)?;
    let Some(idx) = song.lane_index(lane_id) else {
        return Err(problem(
            "song.json",
            "lanes",
            &format!("there is no lane \"{lane_id}\""),
        ));
    };
    if song.lanes.len() <= 1 {
        return Err(problem("song.json", "lanes", "a song needs at least one track"));
    }
    let b = text.as_bytes();
    let Some(open) = member(text, skip_blank(b, 0), "lanes") else {
        return Err(problem("song.json", "lanes", "there is no lanes array"));
    };
    let close = value_end(b, open);
    let starts = items(b, open);
    let lines: Vec<String> = starts
        .iter()
        .enumerate()
        .filter(|(i, _)| *i as u64 != idx)
        .map(|(_, &s)| cut(text, s, value_end(b, s)))
        .collect();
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

pub fn same_song_outside_lane(a: &Song, b: &Song, lane_id: &str) -> bool {
    if a.format != b.format
        || a.name != b.name
        || a.engine_version != b.engine_version
        || a.tempo != b.tempo
        || a.beats_per_bar != b.beats_per_bar
        || !same_sections(&a.sections, &b.sections)
    {
        return false;
    }
    let mut la = 0usize;
    let mut lb = 0usize;
    loop {
        while la < a.lanes.len() && a.lanes[la].id == lane_id {
            la += 1;
        }
        while lb < b.lanes.len() && b.lanes[lb].id == lane_id {
            lb += 1;
        }
        if la >= a.lanes.len() || lb >= b.lanes.len() {
            if !(la >= a.lanes.len() && lb >= b.lanes.len()) {
                return false;
            }
            break;
        }
        if !same_lane(&a.lanes[la], &b.lanes[lb]) {
            return false;
        }
        la += 1;
        lb += 1;
    }
    let mut apats = HashSet::new();
    let mut bpats = HashSet::new();
    let mut pa = 0usize;
    let mut pb = 0usize;
    loop {
        while pa < a.patterns.len() && a.patterns[pa].lane == lane_id {
            apats.insert(a.patterns[pa].name.clone());
            pa += 1;
        }
        while pb < b.patterns.len() && b.patterns[pb].lane == lane_id {
            bpats.insert(b.patterns[pb].name.clone());
            pb += 1;
        }
        if pa >= a.patterns.len() || pb >= b.patterns.len() {
            if !(pa >= a.patterns.len() && pb >= b.patterns.len()) {
                return false;
            }
            break;
        }
        if !same_pattern(&a.patterns[pa], &b.patterns[pb]) {
            return false;
        }
        pa += 1;
        pb += 1;
    }
    let mut aa = 0usize;
    let mut ba = 0usize;
    loop {
        while aa < a.arrangement.len() && apats.contains(&a.arrangement[aa].pattern) {
            aa += 1;
        }
        while ba < b.arrangement.len() && bpats.contains(&b.arrangement[ba].pattern) {
            ba += 1;
        }
        if aa >= a.arrangement.len() || ba >= b.arrangement.len() {
            return aa >= a.arrangement.len() && ba >= b.arrangement.len();
        }
        if !same_placement(&a.arrangement[aa], &b.arrangement[ba]) {
            return false;
        }
        aa += 1;
        ba += 1;
    }
}

fn extract_lane_patterns(text: &str, lane_id: &str) -> Vec<Pattern> {
    decode_json::<Song>("song.json", text)
        .map(|s| {
            s.patterns
                .iter()
                .filter(|p| p.lane == lane_id)
                .map(pattern_copy)
                .collect()
        })
        .unwrap_or_default()
}

fn extract_lane_clips(text: &str, lane_id: &str) -> Vec<ClipPlace> {
    decode_json::<Song>("song.json", text)
        .map(|s| {
            let pats: HashSet<String> = s
                .patterns
                .iter()
                .filter(|p| p.lane == lane_id)
                .map(|p| p.name.clone())
                .collect();
            s.arrangement
                .iter()
                .filter(|pl| pats.contains(&pl.pattern))
                .map(|pl| s.clip(pl))
                .collect()
        })
        .unwrap_or_default()
}

pub fn apply_track_with(
    text: &str,
    e: &TrackEdit,
    allow_restore: bool,
    fallback: Option<&str>,
) -> Result<Applied, SongError> {
    let old = text.to_string();
    let song: Song = decode_json("song.json", text)?;
    if allow_restore {
        if let Some(kept) = &e.restore {
            if let Ok(restored) = decode_json::<Song>("song.json", kept) {
                let has = restored.lane_index(&e.lane.id).is_some();
                if has == e.add
                    && song.lane_index(&e.lane.id).is_some() != e.add
                    && same_song_outside_lane(&song, &restored, &e.lane.id)
                {
                    return Ok(Applied {
                        text: kept.clone(),
                        old,
                    });
                }
            }
        }
    }
    if e.add {
        if song.lane_index(&e.lane.id).is_some() {
            return Err(problem(
                "song.json",
                "lanes",
                &format!("track \"{}\" already exists", e.lane.id),
            ));
        }
        let mut pats: Vec<Pattern> = e.patterns.iter().map(pattern_copy).collect();
        if pats.is_empty() {
            if let Some(kept) = &e.restore {
                pats = extract_lane_patterns(kept, &e.lane.id);
            }
            if pats.is_empty() {
                if let Some(fb) = fallback {
                    pats = extract_lane_patterns(fb, &e.lane.id);
                }
            }
        }
        let mut clips: Vec<ClipPlace> = e.clips.iter().map(clip_copy).collect();
        if clips.is_empty() {
            if let Some(kept) = &e.restore {
                clips = extract_lane_clips(kept, &e.lane.id);
            }
            if clips.is_empty() {
                if let Some(fb) = fallback {
                    clips = extract_lane_clips(fb, &e.lane.id);
                }
            }
        }
        let mut out = insert_lane_text(text, &e.lane, e.index)?;
        for p in &pats {
            if let Some(pi) = song.pattern_index(&p.name) {
                if song.patterns[pi as usize].lane != e.lane.id {
                    return Err(problem(
                        "song.json",
                        "patterns",
                        &format!(
                            "pattern \"{}\" already belongs to lane \"{}\"",
                            p.name, song.patterns[pi as usize].lane
                        ),
                    ));
                }
            } else {
                out = add_pattern_text(&out, p)?;
            }
        }
        if !clips.is_empty() {
            let check: Song = decode_json("song.json", &out)?;
            for c in &clips {
                let Some(pi) = check.pattern_index(&c.pattern) else {
                    return Err(problem(
                        "song.json",
                        "arrangement",
                        &format!(
                            "pattern \"{}\" is missing for track \"{}\"",
                            c.pattern, e.lane.id
                        ),
                    ));
                };
                if check.patterns[pi as usize].lane != e.lane.id {
                    return Err(problem(
                        "song.json",
                        "arrangement",
                        &format!("pattern \"{}\" belongs to another track", c.pattern),
                    ));
                }
            }
            out = apply_clips(
                &out,
                &ClipEdit {
                    removed: Vec::new(),
                    added: clips,
                    restore: None,
                },
            )?
            .text;
        }
        return Ok(Applied { text: out, old });
    }
    if song.lane_index(&e.lane.id).is_none() {
        return Err(problem(
            "song.json",
            "lanes",
            &format!("there is no track \"{}\"", e.lane.id),
        ));
    }
    if song.lanes.len() <= 1 {
        return Err(problem("song.json", "lanes", "a song needs at least one track"));
    }
    let pat_names: Vec<String> = song
        .patterns
        .iter()
        .filter(|p| p.lane == e.lane.id)
        .map(|p| p.name.clone())
        .collect();
    let gone_clips: Vec<ClipPlace> = song
        .arrangement
        .iter()
        .filter(|pl| pat_names.contains(&pl.pattern))
        .map(|pl| song.clip(pl))
        .collect();
    let mut out = text.to_string();
    if !gone_clips.is_empty() {
        out = apply_clips(
            &out,
            &ClipEdit {
                removed: gone_clips,
                added: Vec::new(),
                restore: None,
            },
        )?
        .text;
    }
    for name in pat_names {
        out = remove_pattern_text(&out, &name)?;
    }
    out = remove_lane_text(&out, &e.lane.id)?;
    Ok(Applied { text: out, old })
}

pub fn apply_track(text: &str, e: &TrackEdit) -> Result<Applied, SongError> {
    apply_track_with(text, e, true, None)
}

pub fn merge_track_from(working: &str, after: &str, e: &TrackEdit) -> Result<String, SongError> {
    let fb = if after.is_empty() { None } else { Some(after) };
    if let Ok(done) = apply_track_with(working, e, false, fb) {
        return Ok(done.text);
    }
    Ok(working.to_string())
}

pub fn merge_track(working: &str, e: &TrackEdit) -> Result<String, SongError> {
    merge_track_from(working, "", e)
}

pub fn track_words(e: &TrackEdit) -> String {
    if e.add {
        format!("added track {}", e.lane.name)
    } else {
        format!("deleted track {}", e.lane.name)
    }
}
