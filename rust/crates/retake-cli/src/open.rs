//! `retake open`: settle takes and renders. The desktop window is not launched.

use std::env;
use std::path::Path;
use std::process::{Command, Stdio};

use retake_song::{
    cache_dir, change_base, current_take, file_exists, last_live, list_marks, program_name,
    render_info_path, set_current_take, snapshot_take, take_of_working_files, MarkState,
};

use crate::build::{build_song, ensure_cache, run_render};
use crate::next::{current_render, settle_ready};
use crate::paths::{is_trusted, join_path, refuse_links, remember, require_trust, tool_root};
use crate::state::pending_dir;
use crate::text::{note, one_line, stop, Stop};

fn adopt_edits(root: &str, song: &str) -> Result<(), Stop> {
    for m in list_marks(song).marks {
        if m.state == MarkState::Working && m.claimed {
            return Ok(());
        }
    }
    let result = (|| -> Result<(), Stop> {
        let take = current_take(song).map_err(|e| stop(one_line(&e)))?;
        if take_of_working_files(song)
            .map_err(|e| stop(one_line(&e)))?
            .is_some()
            || take == 0
        {
            return Ok(());
        }
        let built = build_song(root, song)?;
        run_render(&built, song, &pending_dir(song))?;
        let info = snapshot_take(song, "edited outside Retake", None).map_err(|e| stop(one_line(&e)))?;
        let cache = cache_dir(song, info.number);
        crate::state::remove_path(&cache)?;
        retake_song::rename_path(&pending_dir(song), &cache).map_err(|e| {
            stop(format!("cannot move the render ({})", one_line(&e)))
        })?;
        set_current_take(song, info.number).map_err(|e| stop(one_line(&e)))?;
        note(&format!("retake: your edits are take {}", info.number));
        Ok(())
    })();
    if let Err(e) = result {
        if e.what.contains("song.json") || e.what.contains("bad JSON") {
            note(&format!(
                "retake: your edits do not load: {}; playing the last take",
                e.what
            ));
        } else {
            note(&format!(
                "retake: your edits do not build or render; playing the last take. Run retake check after retake next. {}",
                e.what
            ));
        }
    }
    Ok(())
}

fn window_binary(root: &str) -> Option<String> {
    let name = program_name("retake-app");
    let mut candidates = vec![join_path(&join_path(root, "build"), &name)];
    if let Ok(exe) = env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join(&name).to_string_lossy().into_owned());
        }
    }
    if let Ok(target) = env::var("CARGO_TARGET_DIR") {
        candidates.push(join_path(&join_path(&target, "debug"), &name));
        candidates.push(join_path(&join_path(&target, "release"), &name));
    }
    candidates.push(join_path(
        &join_path(&join_path(&join_path(root, "rust"), "target"), "debug"),
        &name,
    ));
    candidates.push(join_path(
        &join_path(&join_path(&join_path(root, "rust"), "target"), "release"),
        &name,
    ));
    candidates
        .into_iter()
        .find(|p| file_exists(p) && Path::new(p).is_file())
}

pub fn open_command(song: &str) -> Result<u8, Stop> {
    let root = tool_root()?;
    refuse_links(song)?;
    if is_trusted(song)? {
        settle_ready(&root, song)?;
        let take = current_render(&root, song)?;
        adopt_edits(&root, song)?;
        let marks = list_marks(song).marks;
        if let Some(i) = last_live(&marks, take) {
            if let Some(base) = change_base(&marks[i as usize], take) {
                ensure_cache(&root, song, base)?;
            }
        }
    } else {
        let take = current_take(song).map_err(|e| stop(one_line(&e)))?;
        if !file_exists(&render_info_path(&cache_dir(song, take))) {
            require_trust(song)?;
        }
        note("retake: this song is not trusted; it opens for playback only");
    }
    remember(song);
    let Some(app) = window_binary(&root) else {
        return Err(stop(
            "the window is not built; in rust run: cargo build -p retake-app --release",
        ));
    };
    let status = Command::new(&app)
        .arg(song)
        .stdin(Stdio::inherit())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .status()
        .map_err(|e| stop(format!("cannot start the window ({})", e.kind())))?;
    Ok(status.code().unwrap_or(1) as u8)
}
