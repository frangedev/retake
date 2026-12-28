use crate::*;

fn sample_text() -> &'static str {
    r#"{
  "format": 1, "name": "t", "engine_version": "0.1.0", "tempo": 120, "beats_per_bar": 4,
  "sections": [ { "name": "one", "bars": 4 } ],
  "lanes": [ { "id": "kick", "name": "Kick", "sounds": ["kick"] },
             { "id": "bass", "name": "Bass", "sounds": ["sub"] } ],
  "patterns": [
    { "name": "k", "lane": "kick", "bars": 1, "notes": [
      { "at": "1.1.1", "len": 1 },
      { "at": "1.3.1", "len": 1, "level": -3 }
    ] },
    { "name": "b", "lane": "bass", "bars": 1, "notes": [
      { "at": "1.2.1", "len": 4, "pitch": "F1", "from": "C2" }
    ] }
  ],
  "arrangement": [ { "pattern": "k", "bar": 1, "times": 4 }, { "pattern": "b", "bar": 2 } ]
}
"#
}

#[test]
fn positions_beats_seconds_and_frames_convert() {
    let t = Timing {
        tempo: 140.0,
        beats_per_bar: 4,
    };
    assert_eq!(t.parse_position("1.1.1").unwrap().beats, 0.0);
    assert_eq!(t.parse_position("3.2.3").unwrap().beats, 9.5);
    assert_eq!(t.format_position(Beats { beats: 9.5 }), "3.2.3");
    assert_eq!(t.format_position(Beats { beats: 9.74 }), "3.2.3");
    assert_eq!(t.seconds(Beats { beats: 140.0 }).s, 60.0);
    assert_eq!(t.beats(Seconds { s: 60.0 }).beats, 140.0);
    assert_eq!(t.frame(Beats { beats: 140.0 }), 2880000);
    for i in 0..64 {
        let b = Beats {
            beats: i as f64 / 4.0,
        };
        assert_eq!(t.parse_position(&t.format_position(b)).unwrap().beats, b.beats);
    }
    assert_eq!(parse_pitch("A4"), Some(69.0));
    assert_eq!(parse_pitch("C#4"), Some(61.0));
    assert_eq!(parse_pitch("Bb1"), Some(34.0));
    assert!(parse_pitch("H2").is_none());
    assert_eq!(pitch_hz(69.0), 440.0);
    assert!((Db { db: -6.0 }.gain() - 0.501187).abs() < 0.00001);
}

#[test]
fn a_valid_song_loads_with_note_lines() {
    let loaded = parse_song("song.json", sample_text()).unwrap();
    assert_eq!(loaded.song.patterns.len(), 2);
    assert_eq!(loaded.note_lines[0][0], 8);
    assert_eq!(loaded.note_lines[0][1], 9);
    assert_eq!(loaded.note_lines[1][0], 12);
    assert_eq!(loaded.song.length().s, 8.0);
    assert_eq!(loaded.song.section_at(Seconds { s: 1.0 }), "one");
}

#[test]
fn how_low_60s_is_35_bars_at_140_bpm() {
    let dir = if std::path::Path::new("songs/how-low-60s/song.json").exists() {
        "songs/how-low-60s"
    } else if std::path::Path::new("../../songs/how-low-60s/song.json").exists() {
        "../../songs/how-low-60s"
    } else {
        "../../../songs/how-low-60s"
    };
    let song = load_song(dir).unwrap().song;
    assert_eq!(song.tempo, 140.0);
    assert_eq!(song.bars(), 35);
    assert!((song.length().s - 60.0).abs() < 0.001);
    assert_eq!(song.sections.len(), 9);
    assert_eq!(song.sections[6].name, "Future bass");
    let ids: Vec<_> = song.lanes.iter().map(|l| l.id.as_str()).collect();
    assert_eq!(ids, ["voice", "chords", "bass", "snare", "kick", "hats"]);
}

fn song_dir(rel: &str) -> String {
    for prefix in ["", "../../", "../../../"] {
        let dir = format!("{prefix}{rel}");
        if std::path::Path::new(&dir).join("song.json").exists() {
            return dir;
        }
    }
    rel.to_string()
}

#[test]
fn remaining_songs_load() {
    let how_low = load_song(&song_dir("tests/how-low")).unwrap().song;
    assert_eq!(how_low.tempo, 140.0);
    assert_eq!(how_low.bars(), 35);
    assert_eq!(how_low.lanes.len(), 5);

    let nodetool = load_song(&song_dir("songs/nodetool-showcase")).unwrap().song;
    assert_eq!(nodetool.tempo, 120.0);
    assert_eq!(nodetool.bars(), 8);
    assert_eq!(nodetool.lanes.len(), 8);

    let fable = load_song(&song_dir("songs/fablesynth-showcase")).unwrap().song;
    assert_eq!(fable.tempo, 122.0);
    assert_eq!(fable.bars(), 8);
    assert_eq!(fable.lanes.len(), 6);
}

fn clip(pattern: &str, bar: u64, skip: u64, bars: u64) -> ClipPlace {
    ClipPlace {
        pattern: pattern.to_string(),
        bar,
        skip,
        bars,
    }
}

fn two_lanes(arrangement: &str) -> String {
    format!(
        r#"{{
  "format": 1, "name": "t", "engine_version": "0.1.0", "tempo": 120, "beats_per_bar": 4,
  "sections": [ {{ "name": "one", "bars": 4 }} ],
  "lanes": [ {{ "id": "drums", "name": "Drums", "sounds": ["kick"] }}, {{ "id": "bass", "name": "Bass", "sounds": ["sub"] }} ],
  "patterns": [
    {{ "name": "d", "lane": "drums", "bars": 1, "notes": [ {{ "at": "1.1.1", "len": 1 }} ] }},
    {{ "name": "b", "lane": "bass", "bars": 2, "notes": [ {{ "at": "1.1.1", "len": 4, "pitch": "F1" }}, {{ "at": "2.1.1", "len": 4, "pitch": "F2" }} ] }}
  ],
  "arrangement": {arrangement}
}}
"#
    )
}

#[test]
fn a_moved_clip_rewrites_its_line_and_the_inverse_restores_the_file() {
    let text = two_lanes(
        "[\n    {\"pattern\": \"d\", \"bar\": 1, \"times\": 4},\n    {\"pattern\":\"b\",  \"bar\": 1},\n    {\"pattern\": \"b\", \"bar\": 3}\n  ]",
    );
    let edit = ClipEdit {
        removed: vec![clip("b", 3, 0, 2), clip("b", 1, 0, 2)],
        added: vec![clip("b", 2, 0, 2), clip("b", 1, 0, 1)],
        restore: None,
    };
    let done = apply_clips(&text, &edit).unwrap();
    parse_song("song.json", &done.text).unwrap();
    let back = ClipEdit {
        removed: vec![clip("b", 2, 0, 2), clip("b", 1, 0, 1)],
        added: vec![clip("b", 3, 0, 2), clip("b", 1, 0, 2)],
        restore: Some(done.old.clone()),
    };
    assert_eq!(apply_clips(&done.text, &back).unwrap().text, text);
    assert!(apply_clips(&done.text, &edit).is_err());
}

#[test]
fn a_covered_clip_keeps_the_parts_that_stay_visible() {
    let left = uncovered(&clip("b", 1, 0, 8), 2, 4, 6);
    assert_eq!(left.len(), 2);
    assert!(same_clip(&left[0], &clip("b", 1, 0, 3)));
    assert!(same_clip(&left[1], &clip("b", 6, 1, 3)));
    assert!(uncovered(&clip("b", 3, 0, 2), 2, 1, 6).is_empty());
}
