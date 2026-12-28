use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::error::{problem, SongError};
use crate::files::decode_json;
use crate::jsontext::{cut, items, member, skip_blank, splice, value_end};
use crate::model::{pattern_copy, Placement, Song};
use crate::units::Beats;
use crate::validate::note_sound;

/// One line of `arrangement`, always with its length in bars. `skip` bars of the repeating
/// pattern are left out at the start.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ClipPlace {
    pub pattern: String,
    pub bar: u64,
    pub skip: u64,
    pub bars: u64,
}

/// The person moved or trimmed clips: the lines `removed` make room for the lines `added`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ClipEdit {
    pub removed: Vec<ClipPlace>,
    pub added: Vec<ClipPlace>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub restore: Option<String>,
}

pub fn clip_copy(c: &ClipPlace) -> ClipPlace {
    c.clone()
}

pub fn same_clip(a: &ClipPlace, b: &ClipPlace) -> bool {
    a.pattern == b.pattern && a.bar == b.bar && a.skip == b.skip && a.bars == b.bars
}

/// The clip of a line. `loop_bars` is the length of its pattern.
pub fn clip_place(p: &Placement, loop_bars: u64) -> ClipPlace {
    let skip = p.skip.unwrap_or(0);
    let full = if loop_bars == 0 || p.times <= u64::MAX / loop_bars {
        loop_bars * p.times
    } else {
        u64::MAX
    };
    ClipPlace {
        pattern: p.pattern.clone(),
        bar: p.bar,
        skip,
        bars: p.bars.unwrap_or(if full > skip { full - skip } else { 0 }),
    }
}

impl Song {
    pub fn clip(&self, p: &Placement) -> ClipPlace {
        let loop_bars = self
            .pattern_index(&p.pattern)
            .map(|i| self.patterns[i as usize].bars)
            .unwrap_or(1);
        clip_place(p, loop_bars)
    }
}

/// How many times the pattern starts, with the parts that are cut.
pub fn clip_repeats(c: &ClipPlace, loop_bars: u64) -> u64 {
    let lb = loop_bars.max(1);
    (c.skip + c.bars + lb - 1) / lb
}

/// The song beat of a note that starts `local` beats into the pattern, in one repeat of it,
/// or `None` if the clip does not reach there.
pub fn clip_beat(
    c: &ClipPlace,
    loop_bars: u64,
    repeat: u64,
    local: f64,
    beats_per_bar: u64,
) -> Option<f64> {
    let inside = (repeat * loop_bars * beats_per_bar) as f64 + local;
    let from = (c.skip * beats_per_bar) as f64;
    if inside + 0.000001 < from || inside + 0.000001 >= from + (c.bars * beats_per_bar) as f64 {
        return None;
    }
    Some(((c.bar - 1) * beats_per_bar) as f64 + inside - from)
}

/// One sounding note, identified by the pattern and note it came from.
#[derive(Clone, Debug)]
pub struct Place {
    pub pattern: u64,
    pub note: u64,
    pub beat: f64,
}

pub(crate) struct Spot {
    pub pattern: u64,
    pub note: u64,
    pub lane: u64,
    pub nominal: f64,
    pub beat: f64,
}

pub(crate) fn spots_for_lock(song: &Song) -> Result<Vec<Spot>, SongError> {
    spots(song)
}

fn spots(song: &Song) -> Result<Vec<Spot>, SongError> {
    let mut out = Vec::new();
    let timing = song.timing();
    for c in &song.arrangement {
        let Some(pi) = song.pattern_index(&c.pattern) else {
            continue;
        };
        let pattern = &song.patterns[pi as usize];
        let Some(li) = song.lane_index(&pattern.lane) else {
            continue;
        };
        let clip = song.clip(c);
        for repeat in 0..clip_repeats(&clip, pattern.bars) {
            for ni in 0..pattern.notes.len() {
                let n = &pattern.notes[ni];
                let Some(nominal) = clip_beat(
                    &clip,
                    pattern.bars,
                    repeat,
                    timing.parse_position(&n.at)?.beats,
                    song.beats_per_bar,
                ) else {
                    continue;
                };
                let delay = if ((nominal * 4.0 + 0.000001).floor() as u64) % 2 == 1 {
                    pattern.swing.unwrap_or(0.0)
                } else {
                    0.0
                };
                let beat = (nominal + (delay + n.shift.unwrap_or(0.0)) / 4.0).max(0.0);
                out.push(Spot {
                    pattern: pi,
                    note: ni as u64,
                    lane: li,
                    nominal,
                    beat,
                });
            }
        }
    }
    Ok(out)
}

/// Every sounding note by the event id that the engine gives it.
pub fn placed(song: &Song) -> Result<HashMap<String, Vec<Place>>, SongError> {
    let mut out: HashMap<String, Vec<Place>> = HashMap::new();
    let timing = song.timing();
    for spot in spots(song)? {
        let pattern = &song.patterns[spot.pattern as usize];
        let n = &pattern.notes[spot.note as usize];
        if n.off == Some(true) {
            continue;
        }
        let at = timing.format_position(Beats {
            beats: spot.nominal,
        });
        let sound = note_sound(&song.lanes[spot.lane as usize], n);
        let shift = n.shift.unwrap_or(0.0);
        let id = if shift == 0.0 {
            format!("{}/{}@{}", pattern.lane, sound, at)
        } else {
            format!("{}/{}@{}+{}", pattern.lane, sound, at, shift)
        };
        out.entry(id).or_default().push(Place {
            pattern: spot.pattern,
            note: spot.note,
            beat: spot.beat,
        });
    }
    Ok(out)
}

fn placement_of(c: &ClipPlace, loop_bars: u64) -> Placement {
    if c.skip == 0 && loop_bars > 0 && c.bars % loop_bars == 0 {
        return Placement {
            pattern: c.pattern.clone(),
            bar: c.bar,
            times: c.bars / loop_bars,
            skip: None,
            bars: None,
        };
    }
    Placement {
        pattern: c.pattern.clone(),
        bar: c.bar,
        times: 1,
        skip: if c.skip == 0 { None } else { Some(c.skip) },
        bars: Some(c.bars),
    }
}

fn placement_text(c: &ClipPlace, loop_bars: u64) -> String {
    let p = placement_of(c, loop_bars);
    let mut out = format!(
        "{{\"pattern\": {}, \"bar\": {}",
        serde_json::to_string(&p.pattern).unwrap_or_else(|_| "\"\"".into()),
        p.bar
    );
    if p.times != 1 {
        out.push_str(&format!(", \"times\": {}", p.times));
    }
    if let Some(k) = p.skip {
        out.push_str(&format!(", \"skip\": {k}"));
    }
    if let Some(n) = p.bars {
        out.push_str(&format!(", \"bars\": {n}"));
    }
    out.push('}');
    out
}

pub fn uncovered(c: &ClipPlace, loop_bars: u64, from: u64, to: u64) -> Vec<ClipPlace> {
    let end = c.bar + c.bars;
    if to <= c.bar || from >= end {
        return vec![clip_copy(c)];
    }
    let mut out = Vec::new();
    if from > c.bar {
        out.push(ClipPlace {
            pattern: c.pattern.clone(),
            bar: c.bar,
            skip: c.skip,
            bars: from - c.bar,
        });
    }
    if to < end {
        out.push(ClipPlace {
            pattern: c.pattern.clone(),
            bar: to,
            skip: (c.skip + to - c.bar) % loop_bars.max(1),
            bars: end - to,
        });
    }
    out
}

pub fn rearrange(list: &[ClipPlace], e: &ClipEdit) -> Option<Vec<ClipPlace>> {
    let mut left: Vec<ClipPlace> = list.iter().map(clip_copy).collect();
    for gone in &e.removed {
        let at = left.iter().position(|c| same_clip(c, gone))?;
        left.remove(at);
    }
    for c in &e.added {
        left.push(clip_copy(c));
    }
    Some(left)
}

pub fn clips_of(s: &Song) -> Vec<ClipPlace> {
    s.arrangement.iter().map(|p| s.clip(p)).collect()
}

pub fn same_clips(a: &[ClipPlace], b: &[ClipPlace]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    rearrange(
        a,
        &ClipEdit {
            removed: b.iter().map(clip_copy).collect(),
            added: Vec::new(),
            restore: None,
        },
    )
    .is_some()
}

fn read_clips(s: &Song, text: &str) -> Option<Vec<ClipPlace>> {
    decode_json::<Vec<Placement>>("song.json", text)
        .ok()
        .map(|list| list.iter().map(|p| s.clip(p)).collect())
}

fn loop_of(s: &Song, pattern: &str) -> u64 {
    s.pattern_index(pattern)
        .map(|i| s.patterns[i as usize].bars.max(1))
        .unwrap_or(1)
}

pub fn apply_clips(text: &str, e: &ClipEdit) -> Result<crate::edit::Applied, SongError> {
    let song = decode_json::<Song>("song.json", text)?;
    let now = clips_of(&song);
    let Some(next) = rearrange(&now, e) else {
        return Err(problem("song.json", "arrangement", "the clip changed meanwhile"));
    };
    let b = text.as_bytes();
    let Some(open) = member(text, skip_blank(b, 0), "arrangement") else {
        return Err(problem("song.json", "arrangement", "there is no arrangement"));
    };
    let close = value_end(b, open);
    let old = cut(text, open, close);
    if let Some(kept) = &e.restore {
        if let Some(list) = read_clips(&song, kept) {
            if same_clips(&list, &next) {
                return Ok(crate::edit::Applied {
                    text: splice(text, (open, close), kept),
                    old,
                });
            }
        }
    }
    let starts = items(b, open);
    let mut used = vec![false; starts.len()];
    for gone in &e.removed {
        for i in 0..now.len() {
            if !used[i] && same_clip(&now[i], gone) {
                used[i] = true;
                break;
            }
        }
    }
    let mut lines = Vec::new();
    let mut placed = false;
    for i in 0..starts.len() {
        if !used[i] {
            lines.push(cut(text, starts[i], value_end(b, starts[i])));
            continue;
        }
        if !placed {
            for c in &e.added {
                lines.push(placement_text(c, loop_of(&song, &c.pattern)));
            }
        }
        placed = true;
    }
    if !placed {
        for c in &e.added {
            lines.push(placement_text(c, loop_of(&song, &c.pattern)));
        }
    }
    if lines.is_empty() {
        return Ok(crate::edit::Applied {
            text: splice(text, (open, close), "[]"),
            old,
        });
    }
    let lead = if starts.is_empty() {
        String::new()
    } else {
        cut(text, open + 1, starts[0])
    };
    let tail = if starts.is_empty() {
        String::new()
    } else {
        cut(text, value_end(b, starts[starts.len() - 1]), close.saturating_sub(1))
    };
    let between = if lead.contains('\n') {
        format!(",{lead}")
    } else {
        ", ".to_string()
    };
    Ok(crate::edit::Applied {
        text: splice(
            text,
            (open, close),
            &format!("[{lead}{}{tail}]", lines.join(&between)),
        ),
        old,
    })
}

pub fn merge_clips(working: &str, after: &str, e: &ClipEdit) -> Result<String, SongError> {
    if let Ok(done) = apply_clips(working, e) {
        return Ok(done.text);
    }
    let song = decode_json::<Song>("song.json", working)?;
    let own = decode_json::<Song>("song.json", after)?;
    let mut lanes = std::collections::HashSet::new();
    for c in e.removed.iter().chain(e.added.iter()) {
        if let Some(i) = own.pattern_index(&c.pattern) {
            lanes.insert(own.patterns[i as usize].lane.clone());
        }
    }
    let mut swap = ClipEdit {
        removed: Vec::new(),
        added: Vec::new(),
        restore: None,
    };
    for p in &song.arrangement {
        if let Some(i) = song.pattern_index(&p.pattern) {
            if lanes.contains(&song.patterns[i as usize].lane) {
                swap.removed.push(song.clip(p));
            }
        }
    }
    for p in &own.arrangement {
        let Some(i) = own.pattern_index(&p.pattern) else {
            continue;
        };
        if !lanes.contains(&own.patterns[i as usize].lane) {
            continue;
        }
        if song.pattern_index(&p.pattern).is_none() {
            return Ok(working.to_string());
        }
        swap.added.push(own.clip(p));
    }
    Ok(apply_clips(working, &swap)?.text)
}

pub fn clip_words(e: &ClipEdit) -> String {
    if e.added.is_empty() {
        if e.removed.is_empty() {
            return "clips changed".into();
        }
        if e.removed.len() == 1 {
            return format!(
                "deleted clip {} at bar {}",
                e.removed[0].pattern, e.removed[0].bar
            );
        }
        return format!("deleted {} clips", e.removed.len());
    }
    if e.removed.is_empty() {
        if e.added.len() == 1 {
            return format!(
                "added clip {} at bar {}",
                e.added[0].pattern, e.added[0].bar
            );
        }
        return format!("added {} clips", e.added.len());
    }
    let a = &e.removed[0];
    let b = &e.added[0];
    if e.removed.len() == 1
        && e.added.len() == 2
        && b.pattern == a.pattern
        && e.added[1].pattern == a.pattern
        && b.bar == a.bar
        && b.bar + b.bars == e.added[1].bar
        && b.bars + e.added[1].bars == a.bars
    {
        return format!("split clip {} at bar {}", a.pattern, e.added[1].bar);
    }
    let name = format!("clip {}", a.pattern);
    if a.pattern != b.pattern {
        return format!("{name} changed");
    }
    if a.bars != b.bars {
        return format!("{name} {} to {} bars", a.bars, b.bars);
    }
    format!("{name} from bar {} to {}", a.bar, b.bar)
}

#[allow(dead_code)]
fn _pattern_copy(p: &crate::model::Pattern) -> crate::model::Pattern {
    pattern_copy(p)
}
