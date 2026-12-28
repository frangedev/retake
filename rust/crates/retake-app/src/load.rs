//! Load a song folder and render dry lanes for the live mixer.

use std::path::{Path, PathBuf};

use retake_cli::build::{build_song, run_render};
use retake_cli::paths::tool_root;
use retake_engine::clips;
use retake_mixer::{default_state, load_state, LaneSet, MixerState};
use retake_song::{
    cache_dir, current_take, list_marks, list_takes, load_curves, load_render, load_rules, load_song, read_f32,
    read_file_text, song_path, Clip, Curves, Loaded, Mark, Rules, TakeInfo,
};

use crate::view_model::peaks_of;

pub struct StudioSong {
    pub dir: String,
    pub loaded: Loaded,
    pub clips: Vec<Clip>,
    pub lane_ids: Vec<String>,
    pub lane_names: Vec<String>,
    pub frames: u64,
    pub mix: MixerState,
    pub set: LaneSet,
    pub peaks: Vec<Vec<f32>>,
    pub marks: Vec<Mark>,
    pub rules: Rules,
    pub takes: Vec<TakeInfo>,
    pub song_text: String,
    pub current_take: u64,
    pub before: Option<LaneSet>,
    pub curves: Curves,
}

fn render_live(dir: &str, lane_ids: &[String]) -> Result<LaneSet, String> {
    let root = tool_root().map_err(|e| e.what)?;
    let built = build_song(&root, dir).map_err(|e| e.what)?;
    let out = Path::new(dir).join("cache").join("live");
    let out_s = out.to_string_lossy().into_owned();
    run_render(&built, dir, &out_s).map_err(|e| e.what)?;
    load_cached_folder(&out_s, lane_ids)
}

pub fn load_studio(dir: &str) -> Result<StudioSong, String> {
    let loaded = load_song(dir).map_err(|e| e.message())?;
    let frames = loaded.song.length().frames() + 48_000;
    let lane_ids: Vec<String> = loaded.song.lanes.iter().map(|l| l.id.clone()).collect();
    let lane_names: Vec<String> = loaded.song.lanes.iter().map(|l| l.name.clone()).collect();
    let set = render_live(dir, &lane_ids)?;
    let live = Path::new(dir).join("cache").join("live");
    let curves = load_curves(&live.to_string_lossy()).unwrap_or_default();

    let mix_path = Path::new(dir).join("mixer.json");
    let mix = if mix_path.is_file() {
        load_state(&mix_path.to_string_lossy()).unwrap_or_else(|_| default_state(&lane_ids))
    } else {
        default_state(&lane_ids)
    };
    let clips = clips(&loaded);
    let peaks = set.lanes.iter().map(|lane| peaks_of(lane)).collect();
    let marks = list_marks(dir).marks;
    let rules = load_rules(dir).unwrap_or(Rules { rules: Vec::new() });
    let takes = list_takes(dir).unwrap_or_default();
    let song_text = read_file_text(&song_path(dir)).unwrap_or_default();
    let take = current_take(dir).unwrap_or(0);
    let before = if take > 1 {
        load_cached_set(dir, take - 1, &lane_ids)
    } else {
        None
    };
    Ok(StudioSong {
        dir: dir.to_string(),
        loaded,
        clips,
        lane_ids,
        lane_names,
        frames,
        mix,
        set,
        peaks,
        marks,
        rules,
        takes,
        song_text,
        current_take: take,
        before,
        curves,
    })
}

fn load_cached_set(dir: &str, take: u64, lane_ids: &[String]) -> Option<LaneSet> {
    load_cached_folder(&cache_dir(dir, take), lane_ids).ok()
}

fn load_cached_folder(cache: &str, lane_ids: &[String]) -> Result<LaneSet, String> {
    let info = load_render(cache).map_err(|e| e.message())?;
    let mut lanes = Vec::new();
    for id in lane_ids {
        let file = info
            .lanes
            .iter()
            .find(|l| l.id == *id)
            .map(|l| l.file.clone())
            .unwrap_or_else(|| format!("{id}.f32"));
        let path = std::path::Path::new(cache).join(file);
        lanes.push(read_f32(&path.to_string_lossy()).map_err(|e| e.message())?);
    }
    Ok(LaneSet {
        frames: info.frames,
        lanes,
        kicks: Vec::new(),
        trim_db: 0.0,
    })
}

fn looks_like_root(path: &Path) -> bool {
    path.join("songs")
        .join("how-low-60s")
        .join("song.json")
        .is_file()
        || (path.join("songs").is_dir() && path.join("rust").join("Cargo.toml").is_file())
}

fn walk_root(start: &Path) -> Option<PathBuf> {
    let mut cur = start.to_path_buf();
    loop {
        if looks_like_root(&cur) {
            return Some(cur);
        }
        if !cur.pop() {
            return None;
        }
    }
}

pub fn default_song_dir() -> Option<String> {
    if let Ok(root) = std::env::var("RETAKE_ROOT") {
        let p = PathBuf::from(root.trim()).join("songs").join("how-low-60s");
        if p.join("song.json").is_file() {
            return Some(p.to_string_lossy().into_owned());
        }
    }
    let mut starts = Vec::new();
    if let Ok(cwd) = std::env::current_dir() {
        starts.push(cwd);
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            starts.push(parent.to_path_buf());
        }
    }
    starts.push(PathBuf::from(env!("CARGO_MANIFEST_DIR")));
    for start in starts {
        if let Some(root) = walk_root(&start) {
            let p = root.join("songs").join("how-low-60s");
            return Some(p.to_string_lossy().into_owned());
        }
        let direct = start.join("songs").join("how-low-60s");
        if direct.join("song.json").is_file() {
            return Some(direct.to_string_lossy().into_owned());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn how_low_studio_loads_and_renders() {
        std::env::set_var("RETAKE_ROOT", {
            let mut dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
            dir.pop();
            dir.pop();
            dir.pop();
            dir
        });
        let mut dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        dir.pop();
        dir.pop();
        dir.pop();
        dir.push("songs");
        dir.push("how-low-60s");
        let song = load_studio(&dir.to_string_lossy()).expect("studio load");
        assert_eq!(song.lane_ids.len(), 6);
        assert!(song.set.lanes.iter().any(|lane| lane.iter().any(|x| x.abs() > 0.0)));
        assert!(song.peaks.iter().any(|p| p.iter().any(|x| *x > 0.0)));
    }
}

pub fn resolve_song_dir(arg: Option<&str>) -> Result<String, String> {
    if let Some(dir) = arg {
        let path = Path::new(dir);
        if path.join("song.json").is_file() {
            return Ok(path
                .canonicalize()
                .unwrap_or_else(|_| path.to_path_buf())
                .to_string_lossy()
                .into_owned());
        }
        return Err(format!("no song.json in {dir}"));
    }
    default_song_dir().ok_or_else(|| {
        "pass a song folder, or run from the Retake tree so songs/how-low-60s can be found".into()
    })
}
