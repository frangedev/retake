use retake_song::{parse_song, Beats};

use crate::*;

#[derive(Clone, Copy)]
struct Probe;

impl Kit for Probe {
    fn sounds(&self) -> Vec<SoundInfo> {
        vec![
            SoundInfo {
                sound: "hat".into(),
                file: "instruments/probe.rs".into(),
                symbol: "noise".into(),
                mono: false,
            },
            SoundInfo {
                sound: "kick".into(),
                file: "instruments/probe.rs".into(),
                symbol: "tone".into(),
                mono: false,
            },
            SoundInfo {
                sound: "sub".into(),
                file: "instruments/probe.rs".into(),
                symbol: "tone".into(),
                mono: true,
            },
        ]
    }

    fn play(&self, t: Trigger) -> Sound {
        let mut out = Sound::new(t.gate + 0.05);
        let mut rng = Rng::new(t.seed);
        let frames = out.frames();
        for i in 0..frames {
            let x = if t.sound == "hat" { rng.noise() } else { 0.8 };
            out.set(i, x * 0.25 * t.gain, x * 0.25 * t.gain);
        }
        out
    }
}

fn text() -> &'static str {
    r#"{
  "format": 1, "name": "t", "engine_version": "0.1.0", "tempo": 120, "beats_per_bar": 4,
  "sections": [ { "name": "one", "bars": 2 } ],
  "lanes": [ { "id": "drums", "name": "Drums", "sounds": ["kick", "hat"] },
             { "id": "bass", "name": "Bass", "sounds": ["sub"] } ],
  "patterns": [
    { "name": "d", "lane": "drums", "bars": 1, "swing": 0.5, "notes": [
      { "at": "1.1.1", "len": 1 },
      { "at": "1.1.2", "len": 1, "sound": "hat" },
      { "at": "1.2.1", "len": 1, "sound": "hat" },
      { "at": "1.3.1", "len": 1, "sound": "hat" }
    ] },
    { "name": "b", "lane": "bass", "bars": 1, "notes": [
      { "at": "1.1.1", "len": 16, "pitch": "F1" },
      { "at": "1.3.1", "len": 2, "pitch": "A1" }
    ] }
  ],
  "arrangement": [ { "pattern": "d", "bar": 1, "times": 2 }, { "pattern": "b", "bar": 1 } ]
}
"#
}

#[test]
fn events_carry_frames_positions_ids_and_swing() {
    let loaded = parse_song("song.json", text()).unwrap();
    let hits = plan(&loaded, &Probe.sounds(), &["x:1".into(), "y:2".into(), "z:3".into()]).unwrap();
    assert_eq!(hits.len(), 10);
    let swung = &hits[2].event;
    assert_eq!(swung.id, "drums/hat@1.1.2");
    assert_eq!(swung.at, "1.1.2");
    assert_eq!(swung.start_frame, 9000);
    assert_eq!(swung.end_frame, 15000);
    assert_eq!(swung.source, "song.json:9");
    assert_eq!(hits[0].event.id, "bass/sub@1.1.1");
    assert_eq!(hits[0].event.pitch, Some(29.0));
}

#[test]
fn seed_is_stable_for_the_same_identity() {
    assert_eq!(seed_of("kick/kick@1.1.1"), seed_of("kick/kick@1.1.1"));
    assert_ne!(seed_of("a"), seed_of("b"));
    let _ = Beats { beats: 0.0 };
}

fn render(song: &str, lane: &str) -> Vec<f32> {
    let loaded = parse_song("song.json", song).unwrap();
    let hits = plan(&loaded, &Probe.sounds(), &["a".into(), "b".into(), "c".into()]).unwrap();
    render_lane(&Probe, &hits, lane, 192000)
}

fn same_bits(a: &[f32], b: &[f32], from: u64, to: u64) -> bool {
    for i in (from * 2)..(to * 2) {
        if a[i as usize].to_bits() != b[i as usize].to_bits() {
            return false;
        }
    }
    true
}

#[test]
fn the_event_log_matches_the_audio_onsets() {
    let audio = render(text(), "drums");
    let loaded = parse_song("song.json", text()).unwrap();
    let hits = plan(&loaded, &Probe.sounds(), &["".into(), "".into(), "".into()]).unwrap();
    let mut found = Vec::new();
    for i in 0..audio.len() / 2 {
        if audio[i * 2] != 0.0 && (i == 0 || audio[i * 2 - 2] == 0.0) {
            found.push(i as u64);
        }
    }
    let logged: Vec<u64> = hits
        .iter()
        .filter(|h| h.event.lane == "drums")
        .map(|h| h.event.start_frame)
        .collect();
    assert_eq!(found.len(), logged.len());
    for i in 0..found.len() {
        assert!(found[i] >= logged[i] && found[i] - logged[i] <= 2);
    }
}

#[test]
fn two_renders_are_bit_identical() {
    let a = render(text(), "drums");
    let b = render(text(), "drums");
    assert!(same_bits(&a, &b, 0, 192000));
}

#[test]
fn a_mono_sound_is_cut_by_the_next_note() {
    let audio = render(text(), "bass");
    assert!((audio[47000 * 2] as f64) > 0.19);
    assert!(audio[50000 * 2] < 0.21);
    assert_eq!(audio[70000 * 2], 0.0);
}
