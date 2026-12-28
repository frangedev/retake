// The reach of a change: which parts of a dry lane may sound different, and which parts do.
// An instrument renders each note alone, from that note only. So a change of one note cannot
// change another note, with one exception: a note of a mono sound stops where the next note
// of its lane starts.

use std::collections::HashSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    Moment,
    Sound,
    Song,
}

/// What a mark allows. `from` and `to` are the marked frames. No lanes means every lane.
/// `sounds` holds "lane/sound" for the scope `Sound`. `undo` is true when a change of this
/// mark goes back: a note that returns may then start before the range, as it did before.
#[derive(Clone, Debug)]
pub struct Area {
    pub reach: Reach,
    pub lanes: Vec<String>,
    pub sounds: Vec<String>,
    pub from: u64,
    pub to: u64,
    pub undo: bool,
}

impl Default for Area {
    fn default() -> Self {
        Self {
            reach: Reach::Moment,
            lanes: Vec::new(),
            sounds: Vec::new(),
            from: 0,
            to: 0,
            undo: false,
        }
    }
}

/// One note of a render. `end` is where one stops to hear it (release or tail), `stop` the
/// frame after its last sample. `data` holds the values that must not change.
#[derive(Clone, Debug)]
pub struct ReachNote {
    pub id: String,
    pub lane: String,
    pub sound: String,
    pub start: u64,
    pub end: u64,
    pub stop: u64,
    pub data: String,
}

/// Frames `from` up to, not with, `to`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    pub from: u64,
    pub to: u64,
}

/// `changed` covers every frame that sounds different. `outside` covers what is not allowed.
#[derive(Clone, Debug)]
pub struct LaneReach {
    pub changed: Option<Span>,
    pub outside: Option<Span>,
}

/// The engine lets a cut note fade out for this many frames after the next note starts.
const CUT_FADE: u64 = 144;

fn grow(hull: &mut Option<Span>, from: u64, to: u64) {
    *hull = Some(if let Some(h) = *hull {
        Span {
            from: h.from.min(from),
            to: h.to.max(to),
        }
    } else {
        Span { from, to }
    });
}

fn in_lanes(area: &Area, lane: &str) -> bool {
    area.lanes.is_empty() || area.lanes.iter().any(|l| l == lane)
}

fn has(notes: &[ReachNote], lane: &str, id: &str, data: &str) -> bool {
    notes
        .iter()
        .any(|n| n.lane == lane && n.id == id && n.data == data)
}

/// Which old notes of a lane may change.
fn free_old(area: &Area, lane: &str, old: &[ReachNote]) -> Vec<bool> {
    let marked = in_lanes(area, lane);
    let mut out: Vec<bool> = Vec::new();
    for i in 0..old.len() {
        out.push(
            old[i].lane == lane
                && match area.reach {
                    Reach::Song => true,
                    Reach::Sound => {
                        marked && area.sounds.iter().any(|s| s == &format!("{}/{}", lane, old[i].sound))
                    }
                    Reach::Moment => marked && old[i].start < area.to && old[i].end > area.from,
                },
        );
    }
    out
}

/// Which new notes of a lane may change.
fn free_new(
    area: &Area,
    lane: &str,
    old: &[ReachNote],
    free: &[bool],
    new: &[ReachNote],
) -> Vec<bool> {
    let marked = in_lanes(area, lane);
    let mut touched: HashSet<String> = HashSet::new();
    for i in 0..old.len() {
        if free[i] {
            let _ = touched.insert(old[i].id.clone());
        }
    }
    let mut out: Vec<bool> = Vec::new();
    for i in 0..new.len() {
        out.push(
            new[i].lane == lane
                && match area.reach {
                    Reach::Song => true,
                    Reach::Sound => {
                        marked && area.sounds.iter().any(|s| s == &format!("{}/{}", lane, new[i].sound))
                    }
                    // A new note that starts before the range is not part of the moment.
                    Reach::Moment => {
                        marked
                            && (touched.contains(&new[i].id)
                                || new[i].start < area.to
                                    && (new[i].start >= area.from
                                        || area.undo && new[i].end > area.from))
                    }
                },
        );
    }
    out
}

fn starts_at(notes: &[ReachNote], free: &[bool], frame: u64) -> bool {
    for i in 0..notes.len() {
        if free[i] && notes[i].start == frame {
            return true;
        }
    }
    false
}

/// Compares one dry lane of two renders. A render is deterministic, so audio must be equal
/// sample for sample outside the allowed frames. Notes outside them must keep their values,
/// so that a change cannot hide under an allowed sound. A missing lane is silence.
pub fn lane_reach(
    area: &Area,
    lane: &str,
    old: &[ReachNote],
    new: &[ReachNote],
    before: &[f32],
    after: &[f32],
) -> LaneReach {
    let was_free = free_old(area, lane, old);
    let is_free = free_new(area, lane, old, &was_free, new);
    let mut allowed: Vec<Span> = Vec::new();
    let mut outside: Option<Span> = None;
    if area.reach == Reach::Moment && in_lanes(area, lane) {
        allowed.push(Span {
            from: area.from,
            to: area.to,
        });
    }
    for i in 0..old.len() {
        if old[i].lane != lane {
            continue;
        }
        if was_free[i] {
            allowed.push(Span {
                from: old[i].start,
                to: old[i].stop,
            });
        } else if !has(new, lane, &old[i].id, &old[i].data) {
            grow(
                &mut outside,
                old[i].start,
                old[i].stop.max(old[i].start + 1),
            );
        }
    }
    for i in 0..new.len() {
        if new[i].lane != lane {
            continue;
        }
        if is_free[i] {
            allowed.push(Span {
                from: new[i].start,
                to: new[i].stop,
            });
            continue;
        }
        if !has(old, lane, &new[i].id, &new[i].data) {
            grow(
                &mut outside,
                new[i].start,
                new[i].stop.max(new[i].start + 1),
            );
            continue;
        }
        // The neighbor of a changed mono note: it now stops earlier or later, and only from
        // the start of the changed note.
        for j in 0..old.len() {
            if old[j].lane != lane || old[j].id != new[i].id || old[j].stop == new[i].stop {
                continue;
            }
            let first = old[j].stop.min(new[i].stop);
            if first < CUT_FADE {
                continue;
            }
            let cut = first - CUT_FADE;
            if starts_at(old, &was_free, cut) || starts_at(new, &is_free, cut) {
                allowed.push(Span {
                    from: cut,
                    to: old[j].stop.max(new[i].stop),
                });
            }
        }
    }
    allowed.sort_by(|a, b| a.from.cmp(&b.from));
    let mut changed: Option<Span> = None;
    let frames = (before.len() as u64).max(after.len() as u64) / 2;
    let mut next: u64 = 0;
    // The spans that started at or before the frame reach at most to here.
    let mut open_to: u64 = 0;
    for f in 0..frames {
        while next < allowed.len() as u64 && allowed[next as usize].from <= f {
            open_to = open_to.max(allowed[next as usize].to);
            next += 1;
        }
        let at = f * 2;
        let left: f32 = if at < before.len() as u64 {
            before[at as usize]
        } else {
            0.0
        };
        let right: f32 = if at + 1 < before.len() as u64 {
            before[(at + 1) as usize]
        } else {
            0.0
        };
        let new_left: f32 = if at < after.len() as u64 {
            after[at as usize]
        } else {
            0.0
        };
        let new_right: f32 = if at + 1 < after.len() as u64 {
            after[(at + 1) as usize]
        } else {
            0.0
        };
        if left == new_left && right == new_right {
            continue;
        }
        grow(&mut changed, f, f + 1);
        if area.reach != Reach::Song && f >= open_to {
            grow(&mut outside, f, f + 1);
        }
    }
    LaneReach { changed, outside }
}
