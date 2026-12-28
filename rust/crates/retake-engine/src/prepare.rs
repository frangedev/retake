use rayon::prelude::*;
use retake_song::{
    file_exists, load_song, pitch_hz, problem, read_json, write_f32, write_json, Lane, SongError,
};
use serde::{Deserialize, Serialize};

use crate::rng::seed_of;
use crate::voice::{Kit, Sound, Trigger};

pub const PREP_LOW_MIDI: u64 = 36;
pub const PREP_HIGH_MIDI: u64 = 96;
const PREP_MAX_FRAMES: u64 = 216000;
const PREP_GATE_S: f64 = 4.0;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PrepMeta {
    pub lane: String,
    pub sound: String,
    pub pitched: bool,
    pub one_shot: bool,
    pub release_s: f64,
    #[serde(default)]
    pub mono: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub drum_sounds: Vec<String>,
}

pub fn prep_meta_path(out_dir: &str) -> String {
    std::path::Path::new(out_dir)
        .join("meta.json")
        .to_string_lossy()
        .into_owned()
}

pub fn prep_key_path(out_dir: &str, midi: u64) -> String {
    std::path::Path::new(out_dir)
        .join(format!("{midi}.f32"))
        .to_string_lossy()
        .into_owned()
}

pub fn middle_out_keys(center: u64) -> Vec<u64> {
    let c = center.clamp(PREP_LOW_MIDI, PREP_HIGH_MIDI);
    let mut out = vec![c];
    let mut d = 1u64;
    while out.len() < (PREP_HIGH_MIDI - PREP_LOW_MIDI + 1) as usize {
        if c + d <= PREP_HIGH_MIDI {
            out.push(c + d);
        }
        if c >= PREP_LOW_MIDI + d {
            out.push(c - d);
        }
        d += 1;
    }
    out
}

fn rms_diff(a: &Sound, b: &Sound, from_frame: u64, to_frame: u64) -> (f64, f64) {
    let lim = to_frame.min(a.frames()).min(b.frames());
    if lim <= from_frame {
        return (0.0, 0.0);
    }
    let mut diff_sq = 0.0;
    let mut ref_sq = 0.0;
    for i in from_frame..lim {
        let al = a.samples[(i * 2) as usize] as f64;
        let ar = a.samples[(i * 2 + 1) as usize] as f64;
        let bl = b.samples[(i * 2) as usize] as f64;
        let br = b.samples[(i * 2 + 1) as usize] as f64;
        let dl = al - bl;
        let dr = ar - br;
        diff_sq += dl * dl + dr * dr;
        ref_sq += bl * bl + br * br;
    }
    let n = ((lim - from_frame) * 2) as f64;
    ((diff_sq / n).sqrt(), (ref_sq / n).sqrt())
}

fn measure_release(short_s: &Sound, gate_s: f64) -> f64 {
    let n = short_s.frames();
    if n == 0 {
        return 0.12;
    }
    let mut peak = 0.0f32;
    for i in 0..(n * 2) as usize {
        peak = peak.max(short_s.samples[i].abs());
    }
    let floor = (peak * 0.01).max(0.0001);
    let gate_f = (gate_s * 48000.0).round() as u64;
    let mut last = gate_f;
    for i in gate_f..n {
        if short_s.samples[(i * 2) as usize].abs() >= floor
            || short_s.samples[(i * 2 + 1) as usize].abs() >= floor
        {
            last = i + 1;
        }
    }
    let tail = if last > gate_f {
        (last - gate_f) as f64 / 48000.0
    } else {
        0.03
    };
    tail.clamp(0.025, 2.5)
}

fn trigger(sound: &str, gate: f64, hz: f64, seed: u64, beat: f64, max_frames: u64) -> Trigger {
    Trigger {
        sound: sound.to_string(),
        gate,
        hz: if hz > 0.0 { vec![hz] } else { Vec::new() },
        from_hz: 0.0,
        gain: 1.0,
        vowel: String::new(),
        seed,
        beat,
        controls: Vec::new(),
        max_frames,
    }
}

pub fn probe_sound<K: Kit>(kit: &K, lane: &Lane, sound: &str, beat_s: f64) -> PrepMeta {
    let seed = seed_of(&format!("prep/{}/{sound}/probe", lane.id));
    let short_n = kit.play(trigger(sound, 0.08, 261.625565, seed, beat_s, 0));
    let med_n = kit.play(trigger(sound, 0.50, 261.625565, seed, beat_s, 0));
    let low_n = kit.play(trigger(sound, 0.50, 130.812783, seed, beat_s, 0));

    let (gate_diff, gate_ref) = rms_diff(&short_n, &med_n, 4800, 23000);
    let len_diff = med_n.frames().abs_diff(short_n.frames());
    let one_shot = gate_diff <= 0.05 * gate_ref.max(0.0005) && len_diff < 2400;

    let (pitch_diff, pitch_ref) = rms_diff(&low_n, &med_n, 0, 12000);
    let pitched = pitch_diff > 0.03 * pitch_ref.max(0.0005);
    let release_s = measure_release(&short_n, 0.08);
    let mut mono = false;
    for info in kit.sounds() {
        if info.sound == sound {
            mono = info.mono;
            break;
        }
    }
    let drum_sounds = if pitched {
        Vec::new()
    } else {
        lane.sounds.clone()
    };
    PrepMeta {
        lane: lane.id.clone(),
        sound: sound.to_string(),
        pitched,
        one_shot,
        release_s,
        mono,
        drum_sounds,
    }
}

pub fn prepare_key<K: Kit>(kit: &K, meta: &PrepMeta, midi: u64, beat_s: f64) -> Vec<f32> {
    let mut sound_name = meta.sound.clone();
    let mut hz = Vec::new();
    let mut gate = PREP_GATE_S;
    if meta.pitched {
        hz.push(pitch_hz(midi as f64));
        if meta.one_shot {
            gate = 0.25;
        }
    } else {
        gate = 0.25;
        if !meta.drum_sounds.is_empty() {
            let idx = if midi >= PREP_LOW_MIDI {
                (midi - PREP_LOW_MIDI) % meta.drum_sounds.len() as u64
            } else {
                midi % meta.drum_sounds.len() as u64
            };
            sound_name = meta.drum_sounds[idx as usize].clone();
        }
    }
    let mut t = trigger(
        &sound_name,
        gate,
        0.0,
        seed_of(&format!("prep/{}/{sound_name}/{midi}", meta.lane)),
        beat_s,
        PREP_MAX_FRAMES,
    );
    t.hz = hz;
    let rendered = kit.play(t);
    let max_f = rendered.frames().min(PREP_MAX_FRAMES);
    let sustain_floor = if meta.pitched && !meta.one_shot {
        ((gate * 48000.0) as u64).min(max_f)
    } else {
        0
    };
    let mut last = max_f;
    while last > sustain_floor {
        let idx = ((last - 1) * 2) as usize;
        if rendered.samples[idx].abs() >= 0.0001 || rendered.samples[idx + 1].abs() >= 0.0001 {
            break;
        }
        last -= 1;
    }
    let keep = if meta.pitched && !meta.one_shot {
        last
    } else {
        (last + 256).min(max_f)
    };
    let mut samples = rendered.samples;
    samples.truncate((keep * 2) as usize);
    samples
}

pub fn prepare_needed_sounds(
    song_dir: &str,
    lane_id: &str,
    sound: &str,
    out_dir: &str,
    keys: &[u64],
) -> Vec<String> {
    let Ok(loaded) = load_song(song_dir) else {
        return Vec::new();
    };
    let song = loaded.song;
    let Some(li) = song.lane_index(lane_id) else {
        return Vec::new();
    };
    let lane = &song.lanes[li as usize];
    if lane.sounds.is_empty() {
        return Vec::new();
    }
    let chosen = if sound.is_empty() || !lane.sounds.iter().any(|s| s == sound) {
        lane.sounds[0].clone()
    } else {
        sound.to_string()
    };
    let meta_file = prep_meta_path(out_dir);
    if !file_exists(&meta_file) {
        return vec![chosen];
    }
    let Ok(meta) = read_json::<PrepMeta>(&meta_file) else {
        return Vec::new();
    };
    let want: Vec<u64> = if !keys.is_empty() {
        keys.iter().copied().filter(|k| *k < 128).collect()
    } else if meta.pitched {
        middle_out_keys(60)
    } else {
        (0..meta.drum_sounds.len().min(61) as u64)
            .map(|i| PREP_LOW_MIDI + i)
            .collect()
    };
    let missing: Vec<u64> = want
        .into_iter()
        .filter(|k| !file_exists(&prep_key_path(out_dir, *k)))
        .collect();
    if missing.is_empty() {
        return Vec::new();
    }
    if meta.pitched || meta.drum_sounds.is_empty() {
        return vec![meta.sound];
    }
    let mut out = Vec::new();
    for k in missing {
        let idx = if k >= PREP_LOW_MIDI {
            (k - PREP_LOW_MIDI) % meta.drum_sounds.len() as u64
        } else {
            k % meta.drum_sounds.len() as u64
        };
        let name = meta.drum_sounds[idx as usize].clone();
        if !out.contains(&name) {
            out.push(name);
        }
    }
    out
}

pub fn prepare_sound<K: Kit>(
    kit: &K,
    song_dir: &str,
    lane_id: &str,
    sound: &str,
    out_dir: &str,
    keys: &[u64],
) -> Result<PrepMeta, SongError> {
    let loaded = load_song(song_dir)?;
    let song = loaded.song;
    let Some(li) = song.lane_index(lane_id) else {
        return Err(problem(
            "song.json",
            "lanes",
            &format!("there is no lane \"{lane_id}\""),
        ));
    };
    let lane = song.lanes[li as usize].clone();
    let chosen = if sound.is_empty() || !lane.sounds.iter().any(|s| s == sound) {
        lane.sounds[0].clone()
    } else {
        sound.to_string()
    };
    let beat_s = 60.0 / song.tempo;
    let meta_file = prep_meta_path(out_dir);
    let meta = if file_exists(&meta_file) {
        read_json(&meta_file)?
    } else {
        let probed = probe_sound(kit, &lane, &chosen, beat_s);
        write_json(&meta_file, &probed)?;
        probed
    };
    let want: Vec<u64> = if !keys.is_empty() {
        keys.iter().copied().filter(|k| *k < 128).collect()
    } else if meta.pitched {
        middle_out_keys(60)
    } else {
        (0..meta.drum_sounds.len().min(61) as u64)
            .map(|i| PREP_LOW_MIDI + i)
            .collect()
    };
    let missing: Vec<u64> = want
        .into_iter()
        .filter(|k| !file_exists(&prep_key_path(out_dir, *k)))
        .collect();
    if !missing.is_empty() {
        let rendered: Vec<Vec<f32>> = missing
            .par_iter()
            .map(|k| prepare_key(kit, &meta, *k, beat_s))
            .collect();
        for i in 0..missing.len() {
            write_f32(&prep_key_path(out_dir, missing[i]), &rendered[i])?;
        }
    }
    Ok(meta)
}
