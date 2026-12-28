//! `retake prepare`: prepare live MIDI notes of a sound.

use std::fs;
use std::time::Instant;

use crate::build::{build_song, run_prepare};
use crate::paths::{refuse_links, require_trust, tool_root};
use crate::text::{line, say, stop, Stop};

pub fn prepare_command(
    song: &str,
    lane: &str,
    sound: &str,
    out_dir: &str,
    keys: &[String],
) -> Result<(), Stop> {
    refuse_links(song)?;
    require_trust(song)?;
    let root = tool_root()?;
    let start = Instant::now();
    let built = build_song(&root, song)?;
    let built_at = Instant::now();
    fs::create_dir_all(out_dir)
        .map_err(|e| stop(format!("cannot make {} ({})", line(out_dir), e.kind())))?;
    let mut parsed = Vec::new();
    for k in keys {
        if let Ok(n) = k.parse::<u64>() {
            parsed.push(n);
        }
    }
    run_prepare(&built, song, lane, sound, out_dir, &parsed)?;
    say(&format!(
        "prepared {lane}/{sound} build={}ms render={}ms",
        built_at.duration_since(start).as_millis(),
        built_at.elapsed().as_millis()
    ));
    Ok(())
}
