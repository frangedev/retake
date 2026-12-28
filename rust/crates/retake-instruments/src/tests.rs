use std::collections::HashSet;
use std::path::{Path, PathBuf};

use retake_engine::{instrument_sources, plan, render_lane, Kit, Trigger};
use retake_song::{load_song, placed, read_file_text, song_path};

use crate::Band;

fn trigger(sound: &str, hz: f64) -> Trigger {
    Trigger {
        sound: sound.to_string(),
        gate: 0.12,
        hz: if hz > 0.0 { vec![hz] } else { Vec::new() },
        from_hz: 0.0,
        gain: 1.0,
        vowel: String::new(),
        seed: 7,
        beat: 60.0 / 140.0,
        controls: Vec::new(),
        max_frames: 0,
    }
}

fn peak(sound: &retake_engine::Sound) -> f32 {
    sound
        .samples
        .iter()
        .fold(0.0f32, |acc, sample| acc.max(sample.abs()))
}

fn folder() -> PathBuf {
    for candidate in [
        "songs/how-low-60s",
        "../../songs/how-low-60s",
        "../../../songs/how-low-60s",
    ] {
        if Path::new(candidate).join("song.json").exists() {
            return PathBuf::from(candidate);
        }
    }
    panic!("songs/how-low-60s/song.json not found");
}

struct Opened {
    hits: Vec<retake_engine::Hit>,
    lines: Vec<String>,
    frames: u64,
    loaded: retake_song::Loaded,
}

fn open_song() -> Opened {
    let dir = folder();
    let dir_s = dir.to_string_lossy();
    let loaded = load_song(&dir_s).unwrap();
    let infos = Band.sounds();
    let sources = instrument_sources(&dir_s, &infos);
    let hits = plan(&loaded, &infos, &sources).unwrap();
    let text = read_file_text(&song_path(&dir_s)).unwrap();
    let lines = text.split('\n').map(|s| s.to_string()).collect();
    let frames = loaded.song.length().frames() + 48000;
    Opened {
        hits,
        lines,
        frames,
        loaded,
    }
}

#[test]
fn band_lists_how_low_sounds_with_rust_sources() {
    let sounds = Band.sounds();
    assert!(sounds.iter().any(|s| s.sound == "kick" && s.file == "instruments/kick.rs"));
    assert!(sounds.iter().any(|s| s.sound == "pad" && s.symbol == "pad"));
    assert!(sounds.iter().any(|s| s.sound == "all_close"));
    assert_eq!(sounds.len(), 8 + 8 * 8 + 12 + 10 + 8 + 3 + 3);
}

#[test]
fn band_renders_kick_and_pad() {
    let kick = Band.play(trigger("kick", 0.0));
    let pad = Band.play(trigger("pad", 174.61));
    assert!(kick.frames() > 0);
    assert!(pad.frames() > 0);
    assert!(peak(&kick) > 0.01);
    assert!(peak(&pad) > 0.01);
}

#[test]
fn how_low_60s_is_35_bars_at_140_bpm() {
    let song = load_song(&folder().to_string_lossy()).unwrap().song;
    assert_eq!(song.tempo, 140.0);
    assert_eq!(song.bars(), 35);
    assert!((song.length().s - 60.0).abs() < 0.001);
    assert_eq!(song.sections.len(), 9);
    assert_eq!(song.sections[6].name, "Future bass");
    let ids: Vec<_> = song.lanes.iter().map(|l| l.id.as_str()).collect();
    assert_eq!(ids, ["voice", "chords", "bass", "snare", "kick", "hats"]);
}

#[test]
fn every_event_points_at_its_note_line_and_instrument_function() {
    let take = open_song();
    assert!(take.hits.len() > 600);
    let dir = folder();
    for h in &take.hits {
        let line: usize = h.event.source.replace("song.json:", "").parse().unwrap();
        assert!(take.lines[line - 1].contains("\"at\":"));
        let code = h
            .event
            .instrument_source
            .as_ref()
            .expect("instrument_source");
        let parts: Vec<&str> = code.split(':').collect();
        let source = read_file_text(&dir.join(parts[0]).to_string_lossy()).unwrap();
        let src_lines: Vec<&str> = source.split('\n').collect();
        let src_line: usize = parts[1].parse().unwrap();
        assert!(src_lines[src_line - 1].starts_with("pub fn "));
    }
}

#[test]
fn each_lane_is_finite_keeps_headroom_and_sounds_in_every_note() {
    let take = open_song();
    for lane in ["voice", "chords", "bass", "snare", "kick", "hats"] {
        let audio = render_lane(&Band, &take.hits, lane, take.frames);
        for x in &audio {
            assert!(*x > -0.7 && *x < 0.7);
        }
        for h in &take.hits {
            if h.event.lane != lane {
                continue;
            }
            let mut loud = 0.0f32;
            let slow = h.event.sound == "riser" || h.event.sound.ends_with("_reverse");
            let window = if slow { 19200 } else { 4800 };
            let start = (h.event.start_frame * 2) as usize;
            let end = ((h.event.start_frame + window) * 2) as usize;
            for i in start..end.min(audio.len()) {
                loud = loud.max(audio[i].abs());
            }
            assert!(loud > 0.002, "silent: {}", h.event.id);
        }
    }
}

#[test]
fn the_same_note_gives_the_same_samples_and_every_sound_draws_its_level() {
    let mut seen = HashSet::new();
    for h in open_song().hits {
        if !seen.insert(h.event.sound.clone()) {
            continue;
        }
        let a = Band.play(h.trigger.clone());
        let b = Band.play(h.trigger);
        assert_eq!(a.samples.len(), b.samples.len());
        for i in 0..a.samples.len() {
            assert_eq!(a.samples[i].to_bits(), b.samples[i].to_bits());
        }
        assert!(
            a.traces.iter().any(|t| t.name == "level"),
            "no level: {}",
            h.event.sound
        );
    }
}

#[test]
fn every_event_maps_back_to_exactly_one_note() {
    let take = open_song();
    let places = placed(&take.loaded.song).unwrap();
    let count: usize = places.values().map(|v| v.len()).sum();
    assert_eq!(count, take.hits.len());
    for h in &take.hits {
        let mut found = 0u64;
        for at in places.get(&h.event.id).cloned().unwrap_or_default() {
            let source = format!(
                "song.json:{}",
                take.loaded.note_lines[at.pattern as usize][at.note as usize]
            );
            if source == h.event.source {
                found += 1;
                assert!((at.beat - h.event.beat.beats).abs() < 0.000001);
            }
        }
        assert_eq!(found, 1, "{}", h.event.id);
    }
}
