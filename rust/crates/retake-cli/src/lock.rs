//! The lock on notes that the person edited by hand.

use std::collections::HashSet;

use retake_song::{load_song, lock_breaks, placed, take_dir, Loaded};

fn take_song(song: &str, take: u64) -> Option<Loaded> {
    load_song(&take_dir(song, take)).ok()
}

/// The "locked" check against the base take. None without a base take or a readable
/// song.json: the song check says what is wrong then.
pub fn lock_result(song: &str, take: u64) -> Option<(bool, String)> {
    let base = take_song(song, take)?;
    let now = load_song(song).ok()?;
    let broken = lock_breaks(&base.song, &now.song).ok()?;
    if broken.is_empty() {
        return Some((
            true,
            "The notes that the person edited are as they left them.".into(),
        ));
    }
    let n = broken.len().min(5);
    let first = broken[..n].join("; ");
    let more = if broken.len() > 5 {
        format!("; and {} more", broken.len() - 5)
    } else {
        String::new()
    };
    Some((
        false,
        format!(
            "{first}{more}. The person locked this. Put it back. To change it, ask with retake ask."
        ),
    ))
}

/// "id source" of every event of the take that a locked note makes.
pub fn locked_events(song: &str, take: u64) -> HashSet<String> {
    let mut out = HashSet::new();
    let Some(loaded) = take_song(song, take) else {
        return out;
    };
    let Ok(places) = placed(&loaded.song) else {
        return out;
    };
    for (id, list) in places {
        for at in list {
            let p = at.pattern as usize;
            let n = at.note as usize;
            if p < loaded.song.patterns.len()
                && n < loaded.song.patterns[p].notes.len()
                && loaded.song.patterns[p].notes[n].hand == Some(true)
                && p < loaded.note_lines.len()
                && n < loaded.note_lines[p].len()
            {
                out.insert(format!("{id} song.json:{}", loaded.note_lines[p][n]));
            }
        }
    }
    out
}
