//! `retake hand`: the person's note edits become a take.

use std::fs;
use std::time::Instant;

use retake_song::{
    apply_hand_ops, atomic_write_text, cache_dir, clip_words, edit_words, ensure_first_take,
    file_exists, hand_take, list_takes, load_mark, merge_hand_ops, ordered_hand_ops,
    parse_song, read_file_text, read_json, record_words, render_info_path, renders_to_drop,
    save_mark, set_current_take, song_path, take_dir, take_of_files, take_with, track_words,
    write_json, HandFile, HandOp, Lane, Song,
};

use crate::build::{build_song_for, ensure_cache, run_render};
use crate::paths::{join_path, refuse_links, require_trust, tool_root};
use crate::state::{check_path, claim_path, load_claim, remove_path};
use crate::text::{line, one_line, say, stop, Stop};

const HAND_RENDERS: u64 = 4;

fn hand_copy(root: &str, song: &str, files: &[(String, String)]) -> Result<String, Stop> {
    let copy = join_path(
        &join_path(root, "build/work"),
        &format!("{}-hand", retake_engine::seed_of(song)),
    );
    remove_path(&copy).map_err(|e| stop(format!("cannot clear the build folder ({})", e.what)))?;
    for (name, text) in files {
        let path = join_path(&copy, name);
        if let Some(parent) = std::path::Path::new(&path).parent() {
            fs::create_dir_all(parent)
                .map_err(|e| stop(format!("cannot clear the build folder ({})", e.kind())))?;
        }
        atomic_write_text(&path, text).map_err(|e| stop(one_line(&e)))?;
    }
    Ok(copy)
}

fn pattern_lane_either(before: &Song, after: &Song, pattern: &str) -> Lane {
    if let Some(p) = before.pattern_index(pattern) {
        if let Some(l) = before.lane_index(&before.patterns[p as usize].lane) {
            return before.lanes[l as usize].clone();
        }
    }
    if let Some(p) = after.pattern_index(pattern) {
        if let Some(l) = after.lane_index(&after.patterns[p as usize].lane) {
            return after.lanes[l as usize].clone();
        }
    }
    Lane {
        id: String::new(),
        name: String::new(),
        sounds: vec![String::new()],
    }
}

fn take_note_ops(before: &Song, after: &Song, ops: &[HandOp]) -> String {
    let rest = ops.len() - 1;
    let head = match &ops[rest] {
        HandOp::Track { edit } => format!("By hand: {}", track_words(edit)),
        HandOp::Record { edit } => format!("By hand: {}", record_words(edit)),
        HandOp::Clip { edit } => format!("By hand: {}", clip_words(edit)),
        HandOp::Edit { edit } => format!(
            "By hand: {}",
            edit_words(&pattern_lane_either(before, after, &edit.pattern), edit)
        ),
    };
    if rest == 0 {
        head
    } else {
        format!("{head}, and {rest} more")
    }
}

fn new_hand_take(
    root: &str,
    song: &str,
    files: &[(String, String)],
    note: &str,
) -> Result<u64, Stop> {
    let start = Instant::now();
    let copy = hand_copy(root, song, files)?;
    let built = build_song_for(root, &copy, song)?;
    let compiled = Instant::now();
    let out = join_path(song, "cache/hand");
    run_render(&built, &copy, &out)?;
    let rendered = Instant::now();
    let info = hand_take(song, files.to_vec(), note).map_err(|e| stop(one_line(&e)))?;
    let cache = cache_dir(song, info.number);
    remove_path(&cache)?;
    retake_song::rename_path(&out, &cache)
        .map_err(|e| stop(format!("cannot move the render ({})", one_line(&e))))?;
    say(&format!(
        "times build={} render={} take={}",
        compiled.duration_since(start).as_millis(),
        rendered.duration_since(compiled).as_millis(),
        rendered.elapsed().as_millis()
    ));
    Ok(info.number)
}

fn clear_old_renders(song: &str, current: u64, asked: &[u64]) -> Result<(), Stop> {
    let mut keep = vec![current];
    keep.extend_from_slice(asked);
    let marks = retake_song::list_marks(song).marks;
    if let Some(i) = retake_song::last_live(&marks, current) {
        if let Some(base) = retake_song::change_base(&marks[i as usize], current) {
            keep.push(base);
        }
    }
    for m in &marks {
        for part in &m.earlier {
            keep.push(part.take);
        }
    }
    if let Some(c) = load_claim(song)? {
        keep.push(c.take);
    }
    let mut newest = 0u64;
    for m in &marks {
        if m.state == retake_song::MarkState::Kept {
            newest = m.take;
        }
        if m.state != retake_song::MarkState::Kept && m.state != retake_song::MarkState::Rejected {
            keep.push(m.take);
            if let Some(n) = m.offered_take {
                keep.push(n);
            }
        }
    }
    keep.push(newest);
    let takes = list_takes(song).map_err(|e| stop(one_line(&e)))?;
    let rendered: Vec<u64> = takes
        .iter()
        .filter(|t| file_exists(&render_info_path(&cache_dir(song, t.number))))
        .map(|t| t.number)
        .collect();
    for n in renders_to_drop(&takes, &rendered, &keep, HAND_RENDERS) {
        let cache = cache_dir(song, n);
        remove_path(&cache).map_err(|e| stop(format!("cannot clear {} ({})", line(&cache), e.what)))?;
    }
    Ok(())
}

fn apply_hand(root: &str, song: &str, file: HandFile) -> Result<(), Stop> {
    let take = ensure_first_take(song).map_err(|e| stop(one_line(&e)))?;
    let initial_text =
        read_file_text(&song_path(&take_dir(song, take))).map_err(|e| stop(one_line(&e)))?;
    let ops = ordered_hand_ops(&file);
    if ops.is_empty() {
        let files = take_with(song, take, &initial_text).map_err(|e| stop(one_line(&e)))?;
        let copy = hand_copy(root, song, &files)?;
        let _ = build_song_for(root, &copy, song)?;
        return Ok(());
    }
    let before = parse_song("song.json", &initial_text)
        .map_err(|e| stop(one_line(&e)))?
        .song;
    let text = apply_hand_ops(&initial_text, &ops).map_err(|e| stop(one_line(&e)))?;
    let after = parse_song("song.json", &text)
        .map_err(|e| stop(one_line(&e)))?
        .song;
    let files = take_with(song, take, &text).map_err(|e| stop(one_line(&e)))?;
    let made = if let Some(n) = take_of_files(song, &files).map_err(|e| stop(one_line(&e)))? {
        ensure_cache(root, song, n)?;
        n
    } else {
        new_hand_take(root, song, &files, &take_note_ops(&before, &after, &ops))?
    };
    let working = read_file_text(&song_path(song)).map_err(|e| stop(one_line(&e)))?;
    let merged =
        merge_hand_ops(&working, &initial_text, &text, &ops).map_err(|e| stop(one_line(&e)))?;
    if merged != working {
        atomic_write_text(&song_path(song), &merged).map_err(|e| stop(one_line(&e)))?;
    }
    if let Some(mut claim) = load_claim(song)? {
        let mut mark = load_mark(song, claim.mark).map_err(|e| stop(one_line(&e)))?;
        if mark.state == retake_song::MarkState::Working && mark.claimed {
            claim.take = made;
            write_json(&claim_path(song), &claim).map_err(|e| stop(one_line(&e)))?;
            mark.take = made;
            save_mark(song, &mark).map_err(|e| stop(one_line(&e)))?;
        }
    }
    remove_path(&check_path(song)).map_err(|_| stop("cannot clear .retake/check.json"))?;
    set_current_take(song, made).map_err(|e| stop(one_line(&e)))?;
    clear_old_renders(song, made, &file.keep)?;
    say(&format!("take {made}"));
    Ok(())
}

pub fn hand_command(song: &str, edits: &str) -> Result<(), Stop> {
    refuse_links(song)?;
    require_trust(song)?;
    let root = tool_root()?;
    let file: HandFile = read_json(edits).map_err(|e| stop(one_line(&e)))?;
    apply_hand(&root, song, file)
}
