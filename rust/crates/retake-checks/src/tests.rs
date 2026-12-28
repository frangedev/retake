use retake_mixer::{default_state, merge, parse_proposals, Control};

use crate::{
    check_audio, check_broken_numbers, check_clipping, check_held, check_silence, check_tail,
    check_true_peak, integrated_loudness, tail_seconds, true_peak_db,
};

fn sine(frames: u64, hz: f64, left: f32, right: f32) -> Vec<f32> {
    let mut out = Vec::with_capacity((frames * 2) as usize);
    for i in 0..frames {
        let v = (std::f64::consts::TAU * hz * i as f64 / 48000.0).sin() as f32;
        out.push(v * left);
        out.push(v * right);
    }
    out
}

#[test]
fn bs1770_minus_three_lufs_for_one_channel() {
    let l = integrated_loudness(&sine(48000 * 3, 997.0, 1.0, 0.0));
    assert!((l - -3.01).abs() < 0.02, "{l}");
}

#[test]
fn clipping_broken_numbers_and_lost_sound() {
    let x = sine(48000, 440.0, 0.5, 0.5);
    assert!(check_clipping(&x).passed && check_broken_numbers(&x).passed);
    assert!(check_silence(&x, &x).passed);
    let mut bad = x.clone();
    bad[9600] = 1.0;
    bad[9601] = -1.5;
    bad[200] = f32::NAN;
    bad[201] = f32::INFINITY;
    let clip = check_clipping(&bad);
    assert!(!clip.passed && clip.value == 3.0);
    let broken = check_broken_numbers(&bad);
    assert!(!broken.passed && broken.value == 2.0);
    let mut cut = x.clone();
    for i in 24000..48000 {
        cut[i * 2] = 0.0;
        cut[i * 2 + 1] = 0.0;
    }
    let lost = check_silence(&x, &cut);
    assert!(!lost.passed);
    assert_eq!(check_audio(&x, &x, -1.0).len(), 5);
}

#[test]
fn true_peak_and_tail() {
    let mut x = Vec::new();
    for i in 0..4800u64 {
        let v = (1.5707963267948966 * i as f64 + 0.7853981633974483).sin() as f32;
        x.push(v);
        x.push(v);
    }
    let p = true_peak_db(&x);
    assert!(p >= -0.05 && p < 1.0, "{p}");
    assert!(!check_true_peak(&x, -1.0).passed);
    assert!(check_true_peak(&x, 1.0).passed);

    let mut tail = Vec::new();
    for i in 0..48000u64 {
        let t = i as f64 / 48000.0;
        let env = if t < 0.1 {
            1.0
        } else {
            10f64.powf(-(t - 0.1) * 4.0)
        };
        let v = (env * (std::f64::consts::TAU * 500.0 * t).sin() * 0.5) as f32;
        tail.push(v);
        tail.push(v);
    }
    let t = tail_seconds(&tail, 0, 4800, 48000);
    assert!((t - 0.5).abs() < 0.05, "{t}");
    assert!(check_tail(&tail, 0, 4800, 48000, 0.6).passed);
    assert!(!check_tail(&tail, 0, 4800, 48000, 0.3).passed);
}

#[test]
fn held_values_survive_merge() {
    let lanes = ["bass"];
    let mut before = default_state(&lanes);
    before.set_by_hand("bass", Control::Level, -8.0);
    before.set_by_hand("", Control::Ceiling, -3.0);
    let p = parse_proposals(r#"{"master":{"ceiling":-1},"lanes":{"bass":{"level":0,"pan":20}}}"#)
        .unwrap();
    let merged = merge(&before, &p);
    let ok = check_held(&before, &merged);
    assert!(ok.passed, "{}", ok.sentence);
    let mut tampered = merged.clone();
    tampered.set_by_hand("bass", Control::Level, -7.0);
    assert!(!check_held(&before, &tampered).passed);
}
