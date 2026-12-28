use std::sync::atomic::AtomicU64;
use std::sync::Arc;
use std::thread;

use crate::controls::*;
use crate::dsp::*;
use crate::inserts::{cutoff_coef, EqFilter, Inserts};
use crate::live::*;
use crate::mastering::{clip_gain, Finishing};
use crate::measure::*;
use crate::monitor::{RackMeters, SPECTRUM_BINS};
use crate::plate::PlateTank;
use crate::render::*;
use crate::state::*;

struct TestRng {
    state: u64,
}

impl TestRng {
    fn seeded(seed: u64) -> Self {
        Self { state: seed }
    }
    fn below(&mut self, n: u64) -> u64 {
        self.state = self.state.wrapping_mul(6364136223846793005).wrapping_add(1);
        if n == 0 {
            0
        } else {
            self.state % n
        }
    }
}

fn sine(frames: u64, hz: f64, amp: f32) -> Vec<f32> {
    let mut out = Vec::with_capacity((frames * 2) as usize);
    for i in 0..frames {
        let v = (6.283185307179586 * hz * i as f64 / 48000.0).sin() as f32 * amp;
        out.push(v);
        out.push(v);
    }
    out
}

fn noise(frames: u64, amp: f32, seed: u64) -> Vec<f32> {
    let mut random = TestRng::seeded(seed);
    let mut out = Vec::with_capacity((frames * 2) as usize);
    for _ in 0..frames * 2 {
        out.push((random.below(20001) as f32 / 10000.0 - 1.0) * amp);
    }
    out
}

fn one_lane(samples: Vec<f32>) -> LaneSet {
    LaneSet {
        frames: samples.len() as u64 / 2,
        lanes: vec![samples],
        kicks: Vec::new(),
        trim_db: 0.0,
    }
}

fn lane_ids() -> Vec<String> {
    vec!["a".into()]
}

fn ids() -> Vec<String> {
    vec!["kick".into(), "bass".into()]
}

fn state_with(lane: &[(Control, f32)]) -> MixerState {
    let mut s = default_state(&lane_ids());
    for &(c, v) in lane {
        s.set_by_hand("a", c, v);
    }
    s
}

fn render(samples: Vec<f32>, settings: &[(Control, f32)], tail: u64) -> Vec<f32> {
    render_mix(
        &one_lane(samples),
        &state_with(settings),
        &lane_ids(),
        120.0,
        tail,
    )
}

fn peak(x: &[f32], ch: u64, from: u64, to: u64) -> f32 {
    let mut p = 0.0f32;
    for i in from..to {
        p = p.max(x[(i * 2 + ch) as usize].abs());
    }
    p
}

fn max_step(x: &[f32], ch: u64) -> f32 {
    let mut m = 0.0f32;
    for i in 1..x.len() / 2 {
        m = m.max((x[i * 2 + ch as usize] - x[(i - 1) * 2 + ch as usize]).abs());
    }
    m
}

fn decay_seconds(x: &[f32]) -> f32 {
    let frames = x.len() / 2;
    let mut total = vec![0.0f64; frames + 1];
    for k in 0..frames {
        let i = frames - 1 - k;
        let l = x[i * 2] as f64;
        let r = x[i * 2 + 1] as f64;
        total[i] = total[i + 1] + l * l + r * r;
    }
    let mut t5 = 0u64;
    let mut t35 = 0u64;
    for i in 0..frames {
        let db = 10.0 * (total[i] / total[0]).log10();
        if t5 == 0 && db <= -5.0 {
            t5 = i as u64;
        }
        if t35 == 0 && db <= -35.0 {
            t35 = i as u64;
            break;
        }
    }
    (t35 - t5) as f32 * 2.0 / 48000.0
}

fn run_with(
    set: LaneSet,
    state: MixerState,
    frames: u64,
    at: u64,
    change: impl Fn(&Controls),
) -> Vec<f32> {
    let c = Controls::new();
    c.apply(&state, &lane_ids());
    let mut m = Mixer::new(set);
    c.play();
    m.start_at(&c, 0);
    let mut out = vec![0.0f32; (frames * 2) as usize];
    let mut done = 0u64;
    while done < frames {
        if done == at {
            change(&c);
        }
        let end = (done + 256).min(frames);
        process(
            &mut m,
            &c,
            &mut out[(done * 2) as usize..(end * 2) as usize],
        );
        done += 256;
    }
    out
}

fn bh_max_spur_dbfs(sig: &[f32], f0: f64, guard_hz: f64) -> f64 {
    let n = sig.len();
    let mut re = vec![0.0f64; n];
    let mut im = vec![0.0f64; n];
    for i in 0..n {
        let ph = 6.283185307179586 * i as f64 / n as f64;
        let w = 0.35875 - 0.48829 * ph.cos() + 0.14128 * (2.0 * ph).cos() - 0.01168 * (3.0 * ph).cos();
        re[i] = sig[i] as f64 * w;
    }
    let mut j: u64 = 0;
    for i in 1..n {
        let mut bit = (n as u64) >> 1;
        while (j & bit) != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if (i as u64) < j {
            re.swap(i, j as usize);
        }
    }
    let mut len: u64 = 2;
    while len <= n as u64 {
        let ang = -6.283185307179586 / len as f64;
        let wr = ang.cos();
        let wi = ang.sin();
        let half = len >> 1;
        let mut i: u64 = 0;
        while i < n as u64 {
            let mut cr: f64 = 1.0;
            let mut ci: f64 = 0.0;
            for k in 0..half {
                let a = (i + k) as usize;
                let b = (i + k + half) as usize;
                let ur = re[a];
                let ui = im[a];
                let xr = re[b];
                let xi = im[b];
                let vr = xr * cr - xi * ci;
                let vi = xr * ci + xi * cr;
                re[a] = ur + vr;
                im[a] = ui + vi;
                re[b] = ur - vr;
                im[b] = ui - vi;
                let ncr = cr * wr - ci * wi;
                ci = cr * wi + ci * wr;
                cr = ncr;
            }
            i += len;
        }
        len <<= 1;
    }
    let scale = 2.0 / (0.35875 * n as f64);
    let mut spur: f64 = 0.0;
    let half = n >> 1;
    for k in 4..half {
        let hz = k as f64 * 48000.0 / n as f64;
        if (hz - f0).abs() > guard_hz {
            let amp = (re[k] * re[k] + im[k] * im[k]).sqrt() * scale;
            if amp > spur {
                spur = amp;
            }
        }
    }
    20.0 * spur.max(1.0e-12).log10()
}

fn run_rapid_ab(block_size: u64) -> Vec<f32> {
    let c = Controls::new();
    c.apply(&default_state(&lane_ids()), &lane_ids());
    let mut m = Mixer::new(one_lane(sine(4096, 220.0, 0.4)));
    let _ = m.put_set(1, one_lane(sine(4096, 660.0, 0.3)));
    c.play();
    m.start_at(&c, 0);
    let mut out = vec![0.0f32; 2048 * 2];
    let mut done = 0u64;
    while done < 2048 {
        if done == 256 {
            c.select_set(1);
        }
        if done == 512 {
            c.select_set(0);
        }
        if done == 1024 {
            c.select_set(1);
        }
        if done == 1280 {
            c.select_set(0);
        }
        let n = block_size.min(2048 - done);
        process(
            &mut m,
            &c,
            &mut out[(done * 2) as usize..((done + n) * 2) as usize],
        );
        done += n;
    }
    out
}

#[test]
fn table_holds_every_prd_control() {
    assert_eq!(controls().len() as u64, CONTROL_COUNT);
    let level = Control::Level.spec();
    assert!(level.min == -48.0 && level.max == 12.0 && level.always);
    assert_eq!(level.off, Some(OFF_DB));
    let echo = Control::Echo.spec();
    assert!(!echo.always && echo.max == 0.0);
    assert!(!Control::LowCut.spec().always && !Control::Punch.spec().always && !Control::Pump.spec().always);
    assert_eq!(Control::MasterLevel.spec().max, 6.0);
    assert!(Control::Ceiling.spec().min == -6.0 && Control::Ceiling.spec().max == -1.0);
    assert_eq!(Control::Repeats.spec().max, 85.0);
    for i in 0..CONTROL_COUNT {
        let s = control_at(i).spec();
        assert_eq!(s.control.index(), i);
        assert_eq!(find_control(s.scope, &s.key), Some(s.control));
        assert_eq!(s.clamp(s.default), s.default);
    }
}

#[test]
fn values_format_with_units_and_plain_words() {
    assert_eq!(Control::Level.spec().format(-8.0), "-8 dB");
    assert_eq!(Control::Level.spec().format(-8.5), "-8.5 dB");
    assert_eq!(Control::Level.spec().format(OFF_DB), "Off");
    assert_eq!(Control::Level.spec().word(-20.0), "quiet");
    assert_eq!(Control::Level.spec().word(0.0), "even");
    assert_eq!(Control::Level.spec().word(6.0), "loud");
    assert_eq!(Control::Pan.spec().format(-100.0), "100% left");
    assert_eq!(Control::Pan.spec().format(0.0), "center");
    assert_eq!(Control::Pan.spec().format(35.0), "35% right");
    assert_eq!(Control::Tone.spec().format(2.5), "+2.5 dB");
    assert_eq!(Control::Tone.spec().word(-3.0), "dark");
    assert_eq!(Control::Drive.spec().word(70.0), "dirty");
    assert_eq!(Control::Space.spec().word(-20.0), "room");
    assert_eq!(Control::Space.spec().word(OFF_DB), "dry");
    assert_eq!(Control::Punch.spec().format(-40.0), "-40%");
    assert_eq!(Control::LowCut.spec().format(80.0), "80 Hz");
    assert_eq!(Control::LowCut.spec().format(0.0), "Off");
    assert_eq!(Control::Reverb.spec().format(1.85), "1.85 s");
    assert_eq!(Control::EchoTime.spec().format(0.1875), "3/16");
}

#[test]
fn slider_positions_map_to_values_and_back() {
    for s in controls() {
        for k in 0..=20u64 {
            let p = k as f32 / 20.0;
            let v = s.from_position(p);
            assert_eq!(s.clamp(v), v);
            let again = s.from_position(s.to_position(v));
            assert!((again - v).abs() <= s.fine_step * 0.51);
        }
        assert_eq!(s.from_position(1.0), s.max);
        if let Some(o) = s.off {
            assert!(s.from_position(0.0) == o && s.to_position(o) == 0.0);
        } else {
            assert_eq!(s.from_position(0.0), s.min);
        }
    }
    let cut = Control::LowCut.spec();
    assert!((cut.from_position(0.51) - 89.44).abs() < 1.0);
    assert_eq!(Control::Level.spec().nudge(-48.0, -1.0, false), OFF_DB);
    assert_eq!(Control::Level.spec().nudge(OFF_DB, 1.0, false), -48.0);
    assert_eq!(Control::Level.spec().nudge(-8.0, 1.0, true), -7.9);
    assert_eq!(Control::EchoTime.spec().nudge(0.125, 1.0, false), 0.1875);
}

#[test]
fn touch_holds_release_returns_default_accept_takes_suggestion() {
    let mut defaults = default_state(&ids());
    defaults.set_by_hand("kick", Control::Level, -3.0);
    let mut s = default_state(&ids());
    s.set_by_hand("kick", Control::Level, -20.0);
    assert!(s.entry("kick", Control::Level).held && s.value("kick", Control::Level) == -20.0);
    let proposals = parse_proposals(r#"{"master":{},"lanes":{"kick":{"level":-6}}}"#).unwrap();
    let mut merged = merge(&s, &proposals);
    assert_eq!(merged.value("kick", Control::Level), -20.0);
    assert_eq!(merged.entry("kick", Control::Level).suggested, Some(-6.0f32));
    merged.accept("kick", Control::Level);
    assert!(merged.value("kick", Control::Level) == -6.0 && merged.entry("kick", Control::Level).held);
    assert!(merged.entry("kick", Control::Level).suggested.is_none());
    merged.release(&defaults, "kick", Control::Level);
    assert!(merged.value("kick", Control::Level) == -3.0 && !merged.entry("kick", Control::Level).held);
}

#[test]
fn no_proposal_changes_a_held_value() {
    for seed in 0..8u64 {
        let mut random = TestRng::seeded(seed + 77);
        let lanes = ids();
        for trial in 0..300u64 {
            let mut state = default_state(&lanes);
            let mut proposals = no_proposals();
            let mut held = Vec::new();
            let mut wanted = Vec::new();
            for i in 0..CONTROL_COUNT {
                let spec = control_at(i).spec();
                let lane = lanes[(trial % 2) as usize].clone();
                let is_held = random.below(2) == 0;
                if is_held {
                    state.set_by_hand(
                        &lane,
                        spec.control,
                        spec.from_position(random.below(1001) as f32 / 1000.0),
                    );
                }
                let ask = if random.below(8) == 0 {
                    100000.0f32
                } else {
                    spec.from_position(random.below(1001) as f32 / 1000.0)
                };
                if spec.scope == Scope::Master {
                    proposals.master.insert(spec.key.clone(), ask);
                } else {
                    proposals
                        .lanes
                        .entry(lane.clone())
                        .or_default()
                        .insert(spec.key.clone(), ask);
                }
                held.push(is_held);
                wanted.push(spec.clamp(ask));
            }
            let after = merge(&state, &proposals);
            for i in 0..CONTROL_COUNT {
                let c = control_at(i);
                let lane = lanes[(trial % 2) as usize].clone();
                let was = state.entry(&lane, c);
                let now = after.entry(&lane, c);
                if held[i as usize] {
                    assert!(now.held && now.value.to_bits() == was.value.to_bits());
                    assert_eq!(now.suggested.unwrap_or(now.value), wanted[i as usize]);
                } else {
                    assert!(!now.held && now.value == wanted[i as usize] && now.suggested.is_none());
                }
            }
            let twice = merge(&after, &proposals);
            for i in 0..CONTROL_COUNT {
                let lane = lanes[(trial % 2) as usize].clone();
                assert_eq!(
                    twice.value(&lane, control_at(i)),
                    after.value(&lane, control_at(i))
                );
            }
        }
    }
}

#[test]
fn merge_ignores_unknown_keys_and_broken_numbers() {
    let state = default_state(&ids());
    let mut p = no_proposals();
    p.master.insert("nonsense".into(), 1.0);
    p.master.insert("level".into(), f32::NAN);
    let mut strip = std::collections::HashMap::new();
    strip.insert("level".into(), -9.0);
    p.lanes.insert("snare".into(), strip);
    let after = merge(&state, &p);
    assert_eq!(after.value("", Control::MasterLevel), 0.0);
    assert!(!after.master.contains_key("nonsense"));
    assert_eq!(after.value("snare", Control::Level), -9.0);
    assert_eq!(after.value("snare", Control::Pan), 0.0);
}

#[test]
fn mixer_json_and_proposals_survive_round_trip() {
    let dir = std::env::temp_dir().join("retake-mixer-roundtrip");
    let _ = std::fs::create_dir_all(&dir);
    let mixer_path = dir.join("mixer.json");
    let proposals_path = dir.join("proposals.json");
    let mut state = default_state(&ids());
    state.set_by_hand("bass", Control::Pan, -40.0);
    state.set_by_hand("", Control::Ceiling, -2.5);
    let merged = merge(
        &state,
        &parse_proposals(r#"{"master":{"ceiling":-4},"lanes":{}}"#).unwrap(),
    );
    save_state(mixer_path.to_str().unwrap(), &merged).unwrap();
    let back = load_state(mixer_path.to_str().unwrap()).unwrap();
    assert!(back.value("bass", Control::Pan) == -40.0 && back.entry("bass", Control::Pan).held);
    assert_eq!(back.value("", Control::Ceiling), -2.5);
    assert_eq!(back.entry("", Control::Ceiling).suggested, Some(-4.0f32));
    let mut p = no_proposals();
    p.master.insert("reverb".into(), 2.5);
    save_proposals(proposals_path.to_str().unwrap(), &p).unwrap();
    assert_eq!(
        load_proposals(proposals_path.to_str().unwrap())
            .unwrap()
            .master
            .get("reverb")
            .copied(),
        Some(2.5f32)
    );
}

#[test]
fn fast_find_control_matches_every_spec_key() {
    let all = controls();
    assert_eq!(all.len() as u64, CONTROL_COUNT);
    for s in all {
        assert_eq!(find_control(s.scope, &s.key), Some(s.control));
    }
    assert_eq!(find_control(Scope::Master, "mute"), None);
    assert_eq!(find_control(Scope::Master, "pan"), None);
    assert_eq!(find_control(Scope::Master, "drive"), None);
    assert_eq!(find_control(Scope::Lane, "ceiling"), None);
    assert_eq!(find_control(Scope::Lane, "plate"), None);
    assert_eq!(find_control(Scope::Lane, "mastering"), None);
    assert_eq!(find_control(Scope::Lane, ""), None);
    assert_eq!(find_control(Scope::Master, "unknown_key"), None);
    assert_eq!(find_control(Scope::Lane, "level"), Some(Control::Level));
    assert_eq!(find_control(Scope::Master, "level"), Some(Control::MasterLevel));
    assert_eq!(find_control(Scope::Lane, "echo"), Some(Control::Echo));
    assert_eq!(find_control(Scope::Master, "echo"), Some(Control::EchoTime));
    assert_eq!(find_control(Scope::Lane, "pump"), Some(Control::Pump));
    assert_eq!(find_control(Scope::Master, "pump"), Some(Control::MasterPump));
    assert_eq!(find_control(Scope::Lane, "eq2_gain"), Some(Control::Band2Gain));
    assert_eq!(
        find_control(Scope::Master, "eq2_gain"),
        Some(Control::MasterBand2Gain)
    );
}

#[test]
fn neutral_settings_pass_audio_through_unchanged() {
    let input = noise(9000, 0.5, 3);
    let out = render(input.clone(), &[], 0);
    assert_eq!(out.len(), input.len());
    for i in 0..out.len() {
        assert_eq!(out[i], input[i]);
    }
}

#[test]
fn tilt_response() {
    let freqs: [f64; 3] = [100.0, 1000.0, 10000.0];
    let want: [f32; 3] = [-5.86, 0.0, 5.90];
    let signs: [f32; 2] = [1.0, -1.0];
    for k in 0..2usize {
        for i in 0..3usize {
            let out = render(sine(24000, freqs[i], 0.1), &[(Control::Tone, 6.0 * signs[k])], 0);
            let db = gain_to_db(peak(&out, 0, 12000, 24000) / 0.1);
            assert!((db - want[i] * signs[k]).abs() < 0.1);
        }
    }
}

#[test]
fn pan_law() {
    let pans: [f32; 5] = [-100.0, -50.0, 0.0, 50.0, 100.0];
    for i in 0..5usize {
        let out = render(sine(4800, 1000.0, 0.25), &[(Control::Pan, pans[i])], 0);
        let l = peak(&out, 0, 2000, 4800) / 0.25;
        let r = peak(&out, 1, 2000, 4800) / 0.25;
        assert!((l * l + r * r - 2.0).abs() < 0.002);
        if i == 2 {
            assert!(l == r && (l - 1.0).abs() < 0.0001);
        }
        if i == 0 {
            assert!((gain_to_db(l) - 3.01).abs() < 0.02 && r < 0.00001);
        }
        if i == 4 {
            assert!((gain_to_db(r) - 3.01).abs() < 0.02 && l < 0.00001);
        }
    }
}

#[test]
fn level_mute_and_solo() {
    let out = render(sine(4800, 1000.0, 0.25), &[(Control::Level, -6.0)], 0);
    assert!((gain_to_db(peak(&out, 0, 2000, 4800) / 0.25) - -6.0).abs() < 0.02);
    let muted = render(sine(4800, 1000.0, 0.25), &[(Control::Mute, 1.0)], 0);
    assert_eq!(peak(&muted, 0, 0, 4800), 0.0);
    let lanes = vec!["a".to_string(), "b".to_string()];
    let mut s = default_state(&lanes);
    s.set_by_hand("b", Control::Solo, 1.0);
    let set = LaneSet {
        frames: 4800,
        lanes: vec![sine(4800, 1000.0, 0.25), sine(4800, 200.0, 0.1)],
        kicks: Vec::new(),
        trim_db: 0.0,
    };
    let out2 = render_mix(&set, &s, &lanes, 120.0, 0);
    assert!((peak(&out2, 0, 0, 4800) - 0.1).abs() < 0.001);
}

#[test]
fn low_cut_slope() {
    let at = render(sine(48000, 200.0, 0.25), &[(Control::LowCut, 200.0)], 0);
    assert!((gain_to_db(peak(&at, 0, 24000, 48000) / 0.25) - -3.01).abs() < 0.1);
    let low = render(sine(48000, 50.0, 0.25), &[(Control::LowCut, 200.0)], 0);
    assert!((gain_to_db(peak(&low, 0, 24000, 48000) / 0.25) - -24.1).abs() < 0.5);
}

#[test]
fn drive_and_punch() {
    let quiet = render(sine(4800, 1000.0, 0.25), &[(Control::Drive, 100.0)], 0);
    assert!((peak(&quiet, 0, 0, 4800) - 0.25).abs() < 0.001);
    let loud = render(sine(4800, 1000.0, 0.8), &[(Control::Drive, 100.0)], 0);
    assert!(peak(&loud, 0, 0, 4800) > 0.24 && peak(&loud, 0, 0, 4800) < 0.28);
    let sharp = render(sine(24000, 1000.0, 0.2), &[(Control::Punch, 100.0)], 0);
    let soft = render(sine(24000, 1000.0, 0.2), &[(Control::Punch, -100.0)], 0);
    assert!(peak(&sharp, 0, 0, 480) > 0.3);
    assert!(peak(&soft, 0, 240, 480) < 0.14);
    assert!((peak(&sharp, 0, 20000, 24000) - 0.2).abs() < 0.005);
    assert!((peak(&soft, 0, 20000, 24000) - 0.2).abs() < 0.005);
}

#[test]
fn pump_dips_on_kick() {
    let lanes = lane_ids();
    let mut s = default_state(&lanes);
    s.set_by_hand("a", Control::Pump, 100.0);
    s.set_by_hand("", Control::MasterPump, 50.0);
    let dc = vec![0.4f32; 48000];
    let set = LaneSet {
        frames: 24000,
        lanes: vec![dc],
        kicks: vec![4800],
        trim_db: 0.0,
    };
    let out = render_mix(&set, &s, &lanes, 120.0, 0);
    assert_eq!(out[4799 * 2], 0.4);
    assert!((out[(4800 + 240) * 2] - 0.2).abs() < 0.002);
    assert!((out[20000 * 2] - 0.4).abs() < 0.0001);
    assert!(max_step(&out, 0) < 0.001);
}

#[test]
fn echo_repeats_on_tempo_grid() {
    let mut s = state_with(&[(Control::Echo, 0.0)]);
    s.set_by_hand("", Control::Repeats, 50.0);
    let mut click = vec![0.0f32; 96000];
    click[0] = 0.5;
    click[1] = 0.5;
    let out = render_mix(&one_lane(click), &s, &lane_ids(), 120.0, 0);
    assert_eq!(out[12000 * 2], 0.5);
    assert!((out[24000 * 2] - 0.25).abs() < 0.0001);
    assert_eq!(peak(&out, 0, 1, 12000), 0.0);
}

#[test]
fn reverb_decay() {
    let lengths: [f32; 3] = [0.6, 1.8, 4.0];
    for k in 0..3usize {
        let mut r = Reverb::new();
        r.tune(lengths[k]);
        let mut out = Vec::with_capacity(48000 * 12);
        for i in 0..48000 * 6u64 {
            let x = if i == 0 { 1.0f32 } else { 0.0f32 };
            let (a, b) = r.step(x, x);
            out.push(a);
            out.push(b);
        }
        let got = decay_seconds(&out);
        assert!((got - lengths[k]).abs() <= lengths[k] * 0.15);
    }
}

#[test]
fn limiter_true_peak_ceiling() {
    let ceilings: [f32; 2] = [-1.0, -6.0];
    for k in 0..2usize {
        let mut s = default_state(&lane_ids());
        s.set_by_hand("", Control::Ceiling, ceilings[k]);
        s.set_by_hand("a", Control::Level, 12.0);
        let mut input = noise(24000, 1.0, 9);
        for i in 0..24000u64 {
            let v = (1.5707963267948966 * i as f64 + 0.7853981633974483).sin() as f32;
            input.push(v);
            input.push(v);
        }
        for i in 0..24000u64 {
            let v = if (i / 50) % 2 == 0 { 0.9f32 } else { -0.9f32 };
            input.push(v);
            input.push(v);
        }
        let out = render_mix(&one_lane(input), &s, &lane_ids(), 120.0, 4800);
        let got = gain_to_db(true_peak(&out));
        assert!(got <= ceilings[k]);
        assert!(got > ceilings[k] - 1.5);
    }
}

#[test]
fn no_control_move_makes_a_large_step() {
    let steady = 0.25 * 6.2831853 * 200.0 / 48000.0;
    for i in 0..CONTROL_COUNT {
        let spec = control_at(i).spec();
        let targets: [f32; 2] = [spec.min, spec.max];
        for k in 0..2usize {
            let control = spec.control;
            let to = if control == Control::Mute || control == Control::Solo {
                1.0f32
            } else {
                targets[k]
            };
            let state = state_with(&[(Control::Space, -12.0), (Control::Echo, -12.0)]);
            let out = run_with(
                one_lane(sine(48000, 200.0, 0.25)),
                state,
                48000,
                24576,
                |c| c.set(0, control, to),
            );
            let body = peak(&out, 0, 36000, 48000).max(peak(&out, 1, 36000, 48000));
            let own = steady
                * (body / 0.25).max(1.0)
                * (if control == Control::Drive {
                    3.0
                } else if control == Control::Tone {
                    1.3
                } else {
                    1.0
                });
            let got = max_step(&out, 0).max(max_step(&out, 1));
            if got > own * 1.5 + 0.002 {
                panic!("{} to {}: step {}, wave {}", spec.key, to, got, own);
            }
        }
    }
    assert!(steady > 0.0);
}

#[test]
fn transport_moves_are_click_free() {
    let steady = 0.25 * 6.2831853 * 200.0 / 48000.0;
    let limit = steady * 2.0;
    let paused = run_with(
        one_lane(sine(48000, 200.0, 0.25)),
        state_with(&[]),
        24064,
        12032,
        |c| c.pause(),
    );
    assert!(max_step(&paused, 0) < limit);
    assert_eq!(peak(&paused, 0, 14000, 24064), 0.0);
    let sought = run_with(
        one_lane(sine(48000, 200.0, 0.25)),
        state_with(&[]),
        24064,
        12032,
        |c| c.seek(120),
    );
    assert!(max_step(&sought, 0) < limit);
    let looped = run_with(
        one_lane(sine(48000, 200.0, 0.25)),
        state_with(&[]),
        24064,
        0,
        |c| c.set_loop(1000, 5170),
    );
    assert!(max_step(&looped, 0) < limit);
    assert!(peak(&looped, 0, 20000, 24064) > 0.2);
}

#[test]
fn ab_swaps_without_gap() {
    let c = Controls::new();
    c.apply(&default_state(&lane_ids()), &lane_ids());
    let mut m = Mixer::new(one_lane(sine(48000, 200.0, 0.25)));
    let old = m.put_set(1, one_lane(sine(48000, 200.0, 0.1)));
    assert_eq!(old.frames, 0);
    c.play();
    m.start_at(&c, 0);
    let mut out = vec![0.0f32; 24000 * 2];
    process(&mut m, &c, &mut out[..12000 * 2]);
    c.select_set(1);
    process(&mut m, &c, &mut out[12000 * 2..]);
    assert!(max_step(&out, 0) < 0.25 * 6.2831853 * 200.0 / 48000.0 * 1.3);
    assert!((peak(&out, 0, 11000, 12000) - 0.25).abs() < 0.001);
    assert!(
        (peak(&out, 0, 12000 + 480 + LIMITER_LATENCY, 16000) - 0.1).abs() < 0.001
    );
    assert_eq!(c.position(), 24000);
}

#[test]
fn any_block_size_gives_the_same_samples() {
    let settings: [(Control, f32); 7] = [
        (Control::Tone, 3.0),
        (Control::LowCut, 80.0),
        (Control::Drive, 40.0),
        (Control::Punch, 50.0),
        (Control::Space, -10.0),
        (Control::Echo, -8.0),
        (Control::Level, 6.0),
    ];
    let sizes: [u64; 4] = [1, 37, 256, 5000];
    let mut first: Vec<f32> = Vec::new();
    for k in 0..4usize {
        let c = Controls::new();
        c.apply(&state_with(&settings), &lane_ids());
        let set = LaneSet {
            frames: 10000,
            lanes: vec![noise(10000, 0.5, 4)],
            kicks: vec![100, 6000],
            trim_db: 0.0,
        };
        let mut m = Mixer::new(set);
        c.play();
        c.set_loop(500, 9000);
        m.start_at(&c, 0);
        let mut out = vec![0.0f32; 15000 * 2];
        let mut done = 0u64;
        while done < 15000 {
            let n = sizes[k].min(15000 - done);
            process(
                &mut m,
                &c,
                &mut out[(done * 2) as usize..((done + n) * 2) as usize],
            );
            done += n;
        }
        if k == 0 {
            first = out;
        } else {
            for i in 0..out.len() {
                assert_eq!(out[i], first[i]);
            }
        }
    }
    assert_eq!(first.len(), 30000);
}

#[test]
fn process_runs_while_things_move() {
    let c = Controls::new();
    c.apply(&default_state(&lane_ids()), &lane_ids());
    let set = LaneSet {
        frames: 48000,
        lanes: vec![noise(48000, 0.5, 4)],
        kicks: vec![10, 5000],
        trim_db: 0.0,
    };
    let mut m = Mixer::new(set);
    let other = m.put_set(1, one_lane(noise(48000, 0.5, 5)));
    assert_eq!(other.frames, 0);
    let mut out = vec![0.0f32; 1024];
    c.play();
    for block in 0..100u64 {
        if block == 10 {
            c.set(0, Control::Tone, 4.0);
            c.set(0, Control::Space, -6.0);
            c.set(0, Control::Echo, -6.0);
            c.set(0, Control::Drive, 50.0);
        }
        if block == 20 {
            c.set(0, Control::EchoTime, 0.25);
            c.set(0, Control::LowCut, 100.0);
            c.set(0, Control::Punch, 80.0);
        }
        if block == 30 {
            c.select_set(1);
            c.set(0, Control::Reverb, 4.0);
        }
        if block == 40 {
            c.seek(100);
        }
        if block == 50 {
            c.set_loop(0, 2000);
        }
        if block == 70 {
            c.pause();
        }
        process(&mut m, &c, &mut out);
    }
    assert!(c.master_peak() > 0.1 && c.lane_peak(0) > 0.1);
    assert!(c.momentary_lufs() > -40.0);
}

#[test]
fn live_meter_997hz_reference() {
    let mut meter = LoudnessMeter::new();
    let x = sine(48000 * 5, 997.0, db_to_gain(-23.0));
    for i in 0..48000 * 5u64 {
        meter.push(x[(i * 2) as usize], x[(i * 2 + 1) as usize]);
    }
    assert!((meter.momentary - -23.0).abs() < 0.1);
    assert!((meter.short_term - -23.0).abs() < 0.1);
    assert!((meter.integrated - -23.0).abs() < 0.1);
}

#[test]
fn play_after_end_and_loop_after_seek() {
    let c = Controls::new();
    c.apply(&default_state(&lane_ids()), &lane_ids());
    let mut m = Mixer::new(one_lane(sine(4800, 200.0, 0.25)));
    let mut out = vec![0.0f32; 9600 * 2];
    c.play();
    process(&mut m, &c, &mut out);
    assert!(!c.is_playing() && c.position() == 4800);
    c.play();
    process(&mut m, &c, &mut out[..2000]);
    assert_eq!(c.position(), 1000);
    c.set_loop(1000, 3000);
    c.seek(2990);
    process(&mut m, &c, &mut out);
    assert!(c.is_playing() && c.position() >= 1000 && c.position() < 3600);
}

#[test]
fn second_thread_moves_controls_while_audio_runs() {
    let c = Arc::new(Controls::new());
    c.apply(&default_state(&lane_ids()), &lane_ids());
    let mut m = Mixer::new(one_lane(sine(48000, 200.0, 0.25)));
    let mut out = vec![0.0f32; 512];
    c.play();
    let ui_c = Arc::clone(&c);
    let ui = thread::spawn(move || {
        for i in 0..100000u64 {
            ui_c.set(0, Control::Level, -((i % 20) as f32));
        }
    });
    for _ in 0..180u64 {
        process(&mut m, &c, &mut out);
    }
    ui.join().unwrap();
    assert_eq!(c.position(), 46080);
    assert_eq!(c.get(0, Control::Level), -19.0);
}

#[test]
fn drive8x_aliasing() {
    let n_fft: u64 = 4096;
    let warmup: u64 = 1024;
    let amp = 10.0f64.powf(-1.0 / 20.0) as f32;
    for d in [0.5f32, 1.0f32] {
        let mut drv = Drive8x::default();
        drv.snap(true);
        let mut os_buf = vec![0.0f32; n_fft as usize];
        let mut naive_buf = vec![0.0f32; n_fft as usize];
        for i in 0..warmup + n_fft {
            let x = (6.283185307179586 * 15000.0 * i as f64 / 48000.0).sin() as f32 * amp;
            let y = drv.step(x, d);
            let yn = saturate(x, d);
            if i >= warmup {
                os_buf[(i - warmup) as usize] = y;
                naive_buf[(i - warmup) as usize] = yn;
            }
        }
        assert!(bh_max_spur_dbfs(&naive_buf, 15000.0, 250.0) > -30.0);
        assert!(bh_max_spur_dbfs(&os_buf, 15000.0, 250.0) <= -70.0);
    }
}

#[test]
fn rapid_ab_bit_identical_across_block_sizes() {
    let a = run_rapid_ab(32);
    let b = run_rapid_ab(64);
    assert_eq!(a.len(), b.len());
    for i in 0..a.len() {
        assert_eq!(a[i], b[i]);
    }
}

#[test]
fn process_with_live_routes_through_fader_mute_and_master() {
    let c = Controls::new();
    c.apply(&default_state(&lane_ids()), &lane_ids());
    let mut m = Mixer::new(one_lane(vec![0.0f32; 4096 * 2]));
    let live = sine(2048, 440.0, 0.25);
    let mut out = vec![0.0f32; 2048 * 2];
    process_with_live(&mut m, &c, Some(0), &live, &mut out);
    let mut peak_0db = 0.0f32;
    for x in &out {
        peak_0db = peak_0db.max(x.abs());
    }
    assert!(peak_0db > 0.15);

    c.set(0, Control::Level, -12.0);
    let mut out_quiet = vec![0.0f32; 2048 * 2];
    process_with_live(&mut m, &c, Some(0), &live, &mut out_quiet);
    let mut peak_quiet = 0.0f32;
    for i in 1024..2048usize {
        peak_quiet = peak_quiet.max(out_quiet[i * 2].abs());
    }
    assert!(peak_quiet < peak_0db * 0.4 && peak_quiet > 0.02);

    c.set(0, Control::Mute, 1.0);
    let mut out_mute = vec![0.0f32; 2048 * 2];
    process_with_live(&mut m, &c, Some(0), &live, &mut out_mute);
    let mut tail_mute = 0.0f32;
    for i in 1500..2048usize {
        tail_mute = tail_mute.max(out_mute[i * 2].abs());
    }
    assert!(tail_mute < 0.001);
}

#[test]
fn auto_pause_when_loop_unreachable() {
    let c = Controls::new();
    c.apply(&default_state(&lane_ids()), &lane_ids());
    let mut m = Mixer::new(one_lane(sine(2048, 440.0, 0.2)));
    c.set_loop(0, 4096);
    c.play();
    m.start_at(&c, 1900);
    let mut out = vec![0.0f32; 512 * 2];
    process(&mut m, &c, &mut out);
    assert!(!c.is_playing());

    let c2 = Controls::new();
    c2.apply(&default_state(&lane_ids()), &lane_ids());
    let mut m2 = Mixer::new(one_lane(sine(8192, 440.0, 0.2)));
    c2.set_loop(0, 2000);
    c2.play();
    m2.start_at(&c2, 8000);
    process(&mut m2, &c2, &mut out);
    assert!(!c2.is_playing());
}

#[test]
fn live_lane_beyond_lanes_and_shrunk_keys() {
    let ids = vec!["pad".to_string(), "key".to_string()];
    let c = Controls::new();
    c.apply(&default_state(&ids), &ids);
    let mut m = Mixer::new(LaneSet::empty());
    let live = sine(1024, 440.0, 0.25);
    let mut out = vec![0.0f32; 1024 * 2];
    process_with_live(&mut m, &c, Some(1), &live, &mut out);
    let mut pk = 0.0f32;
    for x in &out {
        pk = pk.max(x.abs());
    }
    assert!(pk > 0.1);

    let c2 = Controls::new();
    let mut s = default_state(&ids);
    s.set_by_hand("key", Control::Mute, 1.0);
    s.set_by_hand("pad", Control::CompOn, 1.0);
    s.set_by_hand("pad", Control::Threshold, -30.0);
    s.set_by_hand("pad", Control::Ratio, 10.0);
    s.set_by_hand("pad", Control::Attack, 0.5);
    s.set_by_hand("pad", Control::Release, 50.0);
    s.set_by_hand("pad", Control::Key, 2.0);
    c2.apply(&s, &ids);
    let two = LaneSet {
        frames: 16384,
        lanes: vec![sine(16384, 440.0, 0.25), sine(16384, 220.0, 0.9)],
        kicks: Vec::new(),
        trim_db: 0.0,
    };
    let mut m2 = Mixer::new(two);
    c2.play();
    m2.start_at(&c2, 0);
    let mut buf = vec![0.0f32; 4096 * 2];
    process(&mut m2, &c2, &mut buf);
    let mut ducked_pk = 0.0f32;
    for i in 2048..4096usize {
        ducked_pk = ducked_pk.max(buf[i * 2].abs());
    }
    assert!(ducked_pk < 0.08);
    let one = LaneSet {
        frames: 16384,
        lanes: vec![sine(16384, 440.0, 0.25)],
        kicks: Vec::new(),
        trim_db: 0.0,
    };
    let _old = m2.put_set(0, one);
    let mut buf2 = vec![0.0f32; 8192 * 2];
    process(&mut m2, &c2, &mut buf2);
    let key_base = (2 * CHUNK * 2) as usize;
    for i in 0..(CHUNK * 2) as usize {
        assert_eq!(m2.keys[key_base + i], 0.0);
    }
    let mut recovered_pk = 0.0f32;
    for i in 6144..8192usize {
        recovered_pk = recovered_pk.max(buf2[i * 2].abs());
    }
    assert!(recovered_pk > 0.15);
}

#[test]
fn cached_dsp_coefficients() {
    let mut hp = HighPass::new();
    hp.tune(180.0);
    let a1 = hp.a1;
    let a2 = hp.a2;
    let a3 = hp.a3;
    hp.tune(180.0);
    assert!(hp.a1 == a1 && hp.a2 == a2 && hp.a3 == a3);
    hp.tune(320.0);
    assert!(hp.a1 != a1);

    let mut tilt = Tilt::new();
    tilt.tune(4.5);
    let b0 = tilt.b0;
    let b1 = tilt.b1;
    let ta1 = tilt.a1;
    tilt.tune(4.5);
    assert!(tilt.b0 == b0 && tilt.b1 == b1 && tilt.a1 == ta1);
    tilt.tune(-3.0);
    assert!(tilt.b0 != b0);

    let mut rev = Reverb::new();
    rev.tune(2.4);
    let g0 = rev.gains[0];
    let inp = rev.input;
    rev.tune(2.4);
    assert!(rev.gains[0] == g0 && rev.input == inp);
    rev.tune(0.5);
    assert!(rev.gains[0] != g0);

    let mut plate = PlateTank::new();
    plate.tune(2.4);
    let d0 = plate.decay;
    plate.tune(2.4);
    assert_eq!(plate.decay, d0);
    plate.tune(0.6);
    assert!(plate.decay != d0);
}

#[test]
fn reverb_and_plate_sleep_wake_and_blend() {
    let mut r = Reverb::new();
    r.tune(0.3);
    assert!(!r.is_active());
    let (z0, z1) = r.step(0.0, 0.0);
    assert!(z0 == 0.0 && z1 == 0.0 && !r.is_active());
    let _ = r.step(0.5, 0.5);
    assert!(r.is_active());
    let mut max_out = 0.0f32;
    for _ in 0..48000u64 {
        let (a, b) = r.step(0.0, 0.0);
        max_out = max_out.max(a.abs().max(b.abs()));
    }
    assert!(max_out > 0.01);
    for _ in 0..48000u64 {
        let _ = r.step(0.0, 0.0);
    }
    assert!(!r.is_active());
    let _ = r.step(0.5, 0.5);
    assert!(r.is_active());
    let mut max_out2 = 0.0f32;
    for _ in 0..8000u64 {
        let (a, b) = r.step(0.0, 0.0);
        max_out2 = max_out2.max(a.abs().max(b.abs()));
    }
    assert!((max_out2 - max_out).abs() < 0.002);

    let mut p = PlateTank::new();
    p.tune(0.3);
    p.damp = Ramp::at(0.5);
    assert!(!p.is_active());
    let (pz0, pz1) = p.step(0.0);
    assert!(pz0 == 0.0 && pz1 == 0.0 && !p.is_active());
    let _ = p.step(0.5);
    assert!(p.is_active());
    let mut pmax = 0.0f32;
    for _ in 0..48000u64 {
        let (a, b) = p.step(0.0);
        pmax = pmax.max(a.abs().max(b.abs()));
    }
    assert!(pmax > 0.01);
    for _ in 0..96000u64 {
        let _ = p.step(0.0);
    }
    assert!(!p.is_active());
    let _ = p.step(0.5);
    assert!(p.is_active());

    let c0 = Controls::new();
    let mut s0 = state_with(&[(Control::Space, -6.0)]);
    s0.set_by_hand("", Control::Plate, 0.0);
    c0.apply(&s0, &lane_ids());
    let mut m0 = Mixer::new(one_lane(sine(4096, 440.0, 0.25)));
    c0.play();
    m0.start_at(&c0, 0);
    let mut buf0 = vec![0.0f32; 4096 * 2];
    process(&mut m0, &c0, &mut buf0);
    assert!(m0.reverb.is_active() && !m0.plate.is_active());

    let c1 = Controls::new();
    let mut s1 = state_with(&[(Control::Space, -6.0)]);
    s1.set_by_hand("", Control::Plate, 100.0);
    c1.apply(&s1, &lane_ids());
    let mut m1 = Mixer::new(one_lane(sine(4096, 440.0, 0.25)));
    c1.play();
    m1.start_at(&c1, 0);
    let mut buf1 = vec![0.0f32; 4096 * 2];
    process(&mut m1, &c1, &mut buf1);
    assert!(!m1.reverb.is_active() && m1.plate.is_active());
}

#[test]
fn measure_mix_stream_matches_render() {
    let ids = vec!["a".to_string(), "b".to_string()];
    let mut s = default_state(&ids);
    s.set_by_hand("a", Control::Level, -2.0);
    s.set_by_hand("a", Control::Tone, 3.0);
    s.set_by_hand("a", Control::Drive, 35.0);
    s.set_by_hand("a", Control::Space, -10.0);
    s.set_by_hand("a", Control::Echo, -12.0);
    s.set_by_hand("a", Control::Pump, 60.0);
    s.set_by_hand("b", Control::LowCut, 120.0);
    s.set_by_hand("b", Control::CompOn, 1.0);
    s.set_by_hand("b", Control::Threshold, -24.0);
    s.set_by_hand("", Control::Plate, 40.0);
    s.set_by_hand("", Control::FinishOn, 1.0);
    s.set_by_hand("", Control::Push, 3.0);
    s.set_by_hand("", Control::SoftClip, 50.0);

    let frames: u64 = 24050;
    let set = LaneSet {
        frames,
        lanes: vec![noise(frames, 0.35, 11), sine(frames, 330.0, 0.25)],
        kicks: vec![0, 6000, 12000, 18000],
        trim_db: -1.5,
    };

    let rendered = render_mix(&set, &s, &ids, 128.0, 0);
    let mut ref_meter = LoudnessMeter::new();
    let mut ref_peaks = Vec::new();
    let mut best = 0.0f32;
    for i in 0..frames {
        let l = rendered[(i * 2) as usize];
        let r = rendered[(i * 2 + 1) as usize];
        ref_meter.push(l, r);
        best = best.max(l.abs().max(r.abs()));
        if (i + 1) % 96 == 0 {
            ref_peaks.push(best);
            best = 0.0;
        }
    }

    let (stream_peaks, stream_lufs) = measure_mix_stream(&set, &s, &ids, 128.0, 500);
    assert_eq!(stream_peaks.len(), ref_peaks.len());
    for i in 0..ref_peaks.len() {
        assert_eq!(stream_peaks[i], ref_peaks[i]);
    }
    assert_eq!(stream_lufs, ref_meter.integrated);

    let rev = AtomicU64::new(7);
    let (c_peaks, c_lufs) =
        measure_mix_stream_cancel(&set, &s, &ids, 128.0, 500, &rev, 7).expect("cancel match");
    assert!(c_peaks == ref_peaks && c_lufs == ref_meter.integrated);
    assert!(measure_mix_stream_cancel(&set, &s, &ids, 128.0, 500, &rev, 6).is_none());

    let (ep, el) = measure_mix_stream(&LaneSet::empty(), &s, &ids, 120.0, 500);
    assert!(ep.is_empty() && el == OFF_DB);
}

#[test]
fn finish_transparent_and_fades() {
    let c = Controls::new();
    let mut f = Finishing::default();
    c.set(0, Control::FinishOn, 1.0);
    f.tune(&c, true);
    let (a, b) = f.step(0.7, -0.5);
    assert!(a == 0.7 && b == -0.5);
    c.set(0, Control::Width, 0.0);
    f.tune(&c, true);
    let (m, n) = f.step(0.7, -0.5);
    assert!((m - n).abs() < 0.000001 && (m - 0.1).abs() < 0.000001);
    c.set(0, Control::FinishOn, 0.0);
    f.tune(&c, false);
    for i in 0..SMOOTH_FRAMES {
        let (l, r) = f.step(0.7, -0.5);
        if i == 0 {
            assert!((l - m).abs() < 0.004);
        }
        if i == SMOOTH_FRAMES - 1 {
            assert!(l == 0.7 && r == -0.5);
        }
    }
}

#[test]
fn mono_bass_attenuates_low_sides() {
    let c = Controls::new();
    c.set(0, Control::FinishOn, 1.0);
    c.set(0, Control::MonoBass, 150.0);
    for hz in [30.0f32, 3000.0f32] {
        let mut f = Finishing::default();
        f.tune(&c, true);
        let mut peak_v = 0.0f32;
        for i in 0..9600u64 {
            let x = 0.25 * (i as f32 * hz * std::f32::consts::PI / 24000.0).sin();
            let (l, r) = f.step(0.2 + x, 0.2 - x);
            assert!((l + r - 0.4).abs() < 0.000001);
            if i > 4800 {
                peak_v = peak_v.max((l - r).abs());
            }
        }
        if hz < 150.0 {
            assert!(peak_v < 0.025);
        } else {
            assert!(peak_v > 0.49);
        }
    }
}

#[test]
fn soft_clip_stereo_linked() {
    let c = Controls::new();
    let mut f = Finishing::default();
    c.set(0, Control::FinishOn, 1.0);
    c.set(0, Control::Push, 12.0);
    c.set(0, Control::SoftClip, 100.0);
    c.set(0, Control::Trim, -6.0);
    f.tune(&c, true);
    let mut l = 0.0f32;
    let mut r = 0.0f32;
    for _ in 0..64u64 {
        let (a, b) = f.step(-0.9, 0.45);
        l = a;
        r = b;
    }
    assert!(l < -0.49 && l > -0.502 && (r + l * 0.5).abs() < 0.00001);
    assert!(clip_gain(0.5, 1.0) == 1.0 && clip_gain(3.0, 0.0) == 1.0);
}

#[test]
fn master_soft_clip_aliasing() {
    let n_fft: u64 = 4096;
    let warmup: u64 = 1024;
    let amp = 10.0f64.powf(-1.0 / 20.0) as f32;
    let c = Controls::new();
    c.set(0, Control::FinishOn, 1.0);
    c.set(0, Control::Push, 6.0);
    c.set(0, Control::SoftClip, 100.0);
    let mut f = Finishing::default();
    f.tune(&c, true);
    let push_g = db_to_gain(6.0);
    let mut os_buf = vec![0.0f32; n_fft as usize];
    let mut naive_buf = vec![0.0f32; n_fft as usize];
    for i in 0..warmup + n_fft {
        let x = (6.283185307179586 * 15000.0 * i as f64 / 48000.0).sin() as f32 * amp;
        let (ol, _) = f.step(x, x);
        let px = x * push_g;
        let yn = px * clip_gain(px.abs(), 1.0);
        if i >= warmup {
            os_buf[(i - warmup) as usize] = ol;
            naive_buf[(i - warmup) as usize] = yn;
        }
    }
    assert!(bh_max_spur_dbfs(&naive_buf, 15000.0, 250.0) > -40.0);
    assert!(bh_max_spur_dbfs(&os_buf, 15000.0, 250.0) <= -70.0);
}

#[test]
fn fablesynth_compressor_and_ott_step_response() {
    let c = Controls::new();
    c.set(0, Control::CompOn, 1.0);
    c.set(0, Control::Threshold, -22.0);
    c.set(0, Control::OttOn, 1.0);
    c.set(0, Control::Depth, 60.0);
    let mut fx = Inserts::default();
    fx.tune(&c, 0, true, 1);
    for i in 0..16001u64 {
        let x: f32 = if i % 32 < 16 { 0.4 } else { -0.4 };
        let (a, b) = fx.comp.step(x, x * 0.5, 0.0, 0.0, 0.0, 0.0);
        let (l, r) = fx.ott.step(x, x * 0.5);
        assert!(b == a * 0.5 && r == l * 0.5);
        if i == 1000 {
            assert!((l - 0.261637).abs() < 0.001 && (a - 0.188146).abs() < 0.001);
        }
        if i == 8000 {
            assert!((l - 0.238449).abs() < 0.001 && (a - 0.307447).abs() < 0.001);
        }
        if i == 16000 {
            assert!((l - 0.259664).abs() < 0.001 && (a - 0.366109).abs() < 0.001);
        }
    }
}

#[test]
fn fablesynth_plate_impulse() {
    let mut plate = PlateTank::new();
    plate.tune(1.2361215);
    plate.damp = Ramp::at(1.0 - cutoff_coef(16000.0 * (-2.1f32).exp2()));
    let mut left = 0.0f32;
    let mut right = 0.0f32;
    for i in 0..24000u64 {
        let (l, r) = plate.step(if i == 0 { 1.0 } else { 0.0 });
        if i < 428 {
            assert_eq!(l, 0.0);
        }
        if i == 428 {
            assert!((l + 0.03270487).abs() < 0.00001);
        }
        left += l * l;
        right += r * r;
    }
    assert!((left - 0.934167).abs() < 0.001 && (right - 0.943673).abs() < 0.001);
}

#[test]
fn sidechain_uses_muted_lane_and_key_hp() {
    let ids = vec!["pad".to_string(), "key".to_string()];
    let set = LaneSet {
        frames: 24000,
        lanes: vec![sine(24000, 440.0, 0.1), sine(24000, 40.0, 0.8)],
        kicks: Vec::new(),
        trim_db: 0.0,
    };
    let mut s = default_state(&ids);
    s.set_by_hand("key", Control::Mute, 1.0);
    s.set_by_hand("pad", Control::CompOn, 1.0);
    s.set_by_hand("pad", Control::Threshold, -25.0);
    s.set_by_hand("pad", Control::Key, 2.0);
    let ducked = render_mix(&set, &s, &ids, 120.0, 0);
    s.set_by_hand("pad", Control::KeyHP, 500.0);
    let filtered = render_mix(&set, &s, &ids, 120.0, 0);
    assert!(peak(&ducked, 0, 12000, 22000) < 0.04);
    assert!(peak(&filtered, 0, 12000, 22000) > 0.085);
}

#[test]
fn eq_dynamics_bypass_exact() {
    let input = sine(12000, 900.0, 0.06);
    let dry = render(input.clone(), &[], 0);
    let off = render(
        input.clone(),
        &[
            (Control::Band2Gain, 6.0),
            (Control::MasterBand2Gain, 6.0),
            (Control::Depth, 90.0),
            (Control::Threshold, -40.0),
        ],
        0,
    );
    assert_eq!(dry, off);
    let both = render(
        input,
        &[
            (Control::EqOn, 1.0),
            (Control::Band2Gain, 6.0),
            (Control::MasterEqOn, 1.0),
            (Control::MasterBand2Gain, 6.0),
        ],
        0,
    );
    assert!((peak(&both, 0, 6000, 11000) - 0.23886).abs() < 0.001);
}

#[test]
fn insert_controls_round_trip() {
    let mut s = default_state(&ids());
    s.set_by_hand("bass", Control::Key, 1.0);
    s.set_by_hand("bass", Control::Depth, 47.0);
    s.set_by_hand("", Control::MasterDepth, 22.0);
    s.set_by_hand("", Control::Plate, 100.0);
    let decoded = parse_state(&serde_json::to_string(&s).unwrap()).unwrap();
    assert_eq!(decoded.value("bass", Control::Depth), 47.0);
    assert_eq!(decoded.value("bass", Control::Key), 1.0);
    assert!(decoded.value("", Control::MasterDepth) == 22.0 && decoded.value("", Control::Plate) == 100.0);
}

#[test]
fn switching_fx_chain_on_during_playback() {
    let c = Controls::new();
    c.apply(&default_state(&lane_ids()), &lane_ids());
    let mut m = Mixer::new(one_lane(noise(16384, 0.4, 17)));
    let mut out = vec![0.0f32; 1024];
    c.play();
    for block in 0..32u64 {
        if block == 4 {
            c.set(0, Control::CompOn, 1.0);
            c.set(0, Control::Key, 1.0);
            c.set(0, Control::OttOn, 1.0);
            c.set(0, Control::EqOn, 1.0);
            c.set(0, Control::Band1Gain, 3.0);
            c.set(0, Control::MasterCompOn, 1.0);
            c.set(0, Control::Plate, 100.0);
        }
        process(&mut m, &c, &mut out);
        for sample in &out {
            assert!(sample.is_finite() && sample.abs() <= 1.0);
        }
    }
    assert!(c.master_peak() > 0.0);
}

#[test]
fn eq_graph_follows_biquad_gain() {
    assert!((EqFilter::design(900.0, 6.0, 0.9, 1.0).response(900.0) - 6.0).abs() < 0.001);
    assert!((EqFilter::design(120.0, -3.0, 0.7, 0.0).response(0.0) + 3.0).abs() < 0.001);
    assert!((EqFilter::design(6000.0, 4.0, 0.7, 2.0).response(24000.0) - 4.0).abs() < 0.001);
}

#[test]
fn compressor_key_switch_has_no_click() {
    let ids = vec!["a".to_string(), "b".to_string()];
    let c = Controls::new();
    let mut s = default_state(&ids);
    s.set_by_hand("a", Control::CompOn, 1.0);
    s.set_by_hand("a", Control::Threshold, -36.0);
    s.set_by_hand("a", Control::Ratio, 12.0);
    s.set_by_hand("a", Control::Attack, 0.5);
    s.set_by_hand("a", Control::Release, 200.0);
    s.set_by_hand("a", Control::Key, 0.0);
    c.apply(&s, &ids);
    let set = LaneSet {
        frames: 16000,
        lanes: vec![sine(16000, 200.0, 0.7), sine(16000, 200.0, 0.05)],
        kicks: Vec::new(),
        trim_db: 0.0,
    };
    let mut m = Mixer::new(set);
    c.play();
    m.start_at(&c, 0);
    let mut out = vec![0.0f32; 16000 * 2];
    let mut done = 0u64;
    while done < 16000 {
        if done == 6144 {
            c.set(0, Control::Key, 2.0);
        }
        if done == 10240 {
            c.set(0, Control::Key, 0.0);
        }
        let n = 256u64.min(16000 - done);
        process(
            &mut m,
            &c,
            &mut out[(done * 2) as usize..((done + n) * 2) as usize],
        );
        done += n;
    }
    assert!(max_step(&out, 0) < 0.04);
}

#[test]
fn rapid_eq_automation_no_discontinuity() {
    let c = Controls::new();
    let s = state_with(&[
        (Control::EqOn, 1.0),
        (Control::Band2Hz, 200.0),
        (Control::Band2Gain, 0.0),
    ]);
    c.apply(&s, &lane_ids());
    let mut m = Mixer::new(one_lane(sine(12000, 200.0, 0.35)));
    c.play();
    m.start_at(&c, 0);
    let mut out = vec![0.0f32; 12000 * 2];
    let mut done = 0u64;
    while done < 12000 {
        if done == 2048 {
            c.set(0, Control::Band2Gain, 12.0);
        } else if done > 2048 && done < 4096 {
            c.set(
                0,
                Control::Band2Gain,
                12.0 + ((done - 2048) / 64) as f32 * 0.1,
            );
        }
        let n = 64u64.min(12000 - done);
        process(
            &mut m,
            &c,
            &mut out[(done * 2) as usize..((done + n) * 2) as usize],
        );
        done += n;
    }
    assert!(max_step(&out, 0) < 0.06);
}

#[test]
fn self_mode_compressor_applies_key_hp() {
    let ids = vec!["bass".to_string()];
    let set = LaneSet {
        frames: 24000,
        lanes: vec![sine(24000, 40.0, 0.8)],
        kicks: Vec::new(),
        trim_db: 0.0,
    };
    let mut s_off = default_state(&ids);
    s_off.set_by_hand("bass", Control::CompOn, 1.0);
    s_off.set_by_hand("bass", Control::Threshold, -25.0);
    s_off.set_by_hand("bass", Control::Key, 0.0);
    s_off.set_by_hand("bass", Control::KeyHP, 20.0);
    let c_off = Controls::new();
    c_off.apply(&s_off, &ids);
    let mut fx_off = Inserts::default();
    fx_off.tune(&c_off, 0, true, 1);

    let mut s_hp = default_state(&ids);
    s_hp.set_by_hand("bass", Control::CompOn, 1.0);
    s_hp.set_by_hand("bass", Control::Threshold, -25.0);
    s_hp.set_by_hand("bass", Control::Key, 0.0);
    s_hp.set_by_hand("bass", Control::KeyHP, 500.0);
    let c_hp = Controls::new();
    c_hp.apply(&s_hp, &ids);
    let mut fx_hp = Inserts::default();
    fx_hp.tune(&c_hp, 0, true, 1);

    let inp = &set.lanes[0];
    let mut min_gr_off = 1.0f32;
    let mut min_gr_hp = 1.0f32;
    for i in 0..24000usize {
        let x = inp[i * 2];
        let _ = fx_off.comp.step(x, x, 0.0, 0.0, 0.0, 0.0);
        let _ = fx_hp.comp.step(x, x, 0.0, 0.0, 0.0, 0.0);
        if i >= 12000 {
            if fx_off.comp.gr < min_gr_off {
                min_gr_off = fx_off.comp.gr;
            }
            if fx_hp.comp.gr < min_gr_hp {
                min_gr_hp = fx_hp.comp.gr;
            }
        }
    }
    assert!(min_gr_hp > min_gr_off * 2.0);
}

#[test]
fn ott_does_not_reset_mid_fade() {
    let c = Controls::new();
    c.set(0, Control::OttOn, 1.0);
    c.set(0, Control::Depth, 80.0);
    let mut fx = Inserts::default();
    fx.tune(&c, 0, true, 1);
    for _ in 0..200u64 {
        let _ = fx.ott.step(0.25, 0.25);
    }
    assert!(fx.ott.depth.cur > 0.7);
    c.set(0, Control::OttOn, 0.0);
    fx.tune(&c, 0, false, 1);
    for _ in 0..100u64 {
        let _ = fx.ott.step(0.25, 0.25);
    }
    let cur_before = fx.ott.depth.cur;
    assert!(cur_before > 0.0 && fx.ott.depth.target == 0.0);
    c.set(0, Control::OttOn, 1.0);
    fx.tune(&c, 0, false, 1);
    assert!((fx.ott.depth.cur - cur_before).abs() < 0.001);
    assert!(fx.ott.bands[0].det.env > 0.0);
}

#[test]
fn rack_fft_preserves_opposite_polarity() {
    let c = Controls::new();
    let mut m = Mixer::new(LaneSet::empty());
    let mut x = sine(12288, 937.5, 0.5);
    for i in 0..12288usize {
        x[2 * i + 1] = -x[2 * i];
    }
    c.monitor.publish(&m, &x);
    let mut meters = RackMeters::default();
    c.read_rack(&mut meters);
    let mut top = 0u64;
    for i in 1..SPECTRUM_BINS {
        if meters.spectrum[i as usize] > meters.spectrum[top as usize] {
            top = i;
        }
    }
    assert!(top >= 65 && top <= 67 && (meters.spectrum[top as usize] + 6.02).abs() < 0.1);
    assert!(meters.spectrum[10] < -80.0);
    let mut blank = vec![0.0f32; 512];
    process(&mut m, &c, &mut blank);
    c.monitor_rack(true);
    process(&mut m, &c, &mut blank);
    let mut fresh = RackMeters::default();
    c.read_rack(&mut fresh);
    for db in fresh.spectrum {
        assert!(db <= -100.0);
    }
}

#[test]
fn active_rack_meters_do_not_change_samples() {
    let c = Controls::new();
    c.apply(&default_state(&lane_ids()), &lane_ids());
    c.set(0, Control::MasterCompOn, 1.0);
    c.set(0, Control::MasterThreshold, -32.0);
    c.set(0, Control::MasterOttOn, 1.0);
    c.set(0, Control::FinishOn, 1.0);
    c.set(0, Control::Push, 12.0);
    c.set(0, Control::SoftClip, 80.0);
    c.set(0, Control::Space, -6.0);
    let mut a = Mixer::new(one_lane(noise(16384, 0.85, 13)));
    let mut b = Mixer::new(one_lane(noise(16384, 0.85, 13)));
    let mut x = vec![0.0f32; 32768];
    let mut y = vec![0.0f32; 32768];
    c.play();
    for i in 0..32usize {
        process(&mut a, &c, &mut x[i * 1024..(i + 1) * 1024]);
    }
    c.play();
    c.monitor_rack(true);
    for i in 0..32usize {
        process(&mut b, &c, &mut y[i * 1024..(i + 1) * 1024]);
    }
    for i in 0..32768usize {
        assert_eq!(x[i], y[i]);
    }
    let mut meters = RackMeters::default();
    c.read_rack(&mut meters);
    assert!(meters.comp < -1.0 && meters.clip < -0.5 && meters.limiter < -0.1);
    assert!(meters.send > -50.0 && meters.wet > -100.0 && meters.bands[2] < 0.0);
}
