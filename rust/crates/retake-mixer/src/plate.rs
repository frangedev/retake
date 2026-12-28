//! FableSynth PlateReverb (src/engine/ott-worklet.js, AGPL-3.0).
//! Dattorro tank. All delays and signed taps scale from 29,761 Hz to 48 kHz.

use crate::dsp::{flush, Ramp};
use crate::inserts::cutoff_coef;

fn plate_frames(samples: u64) -> u64 {
    (samples * 48000 + 14880) / 29761
}

#[derive(Clone, Debug)]
struct PlateLine {
    buf: Vec<f32>,
    pos: u64,
    delay: u64,
}

impl PlateLine {
    fn new(samples: u64, extra: u64) -> Self {
        let delay = plate_frames(samples);
        Self {
            buf: vec![0.0f32; (delay + extra + 6) as usize],
            pos: 0,
            delay,
        }
    }

    #[inline]
    fn tap(&self, d: u64) -> f32 {
        let len = self.buf.len() as u64;
        self.buf[if self.pos >= d {
            (self.pos - d) as usize
        } else {
            (self.pos + len - d) as usize
        }]
    }

    fn modulated(&self, phase: f32) -> f32 {
        let at = self.delay as f32 + 16.0 * 48000.0 / 29761.0 * phase.sin();
        let i = at as u64;
        let t = at - i as f32;
        let a = self.tap(i - 1);
        let b = self.tap(i);
        let c = self.tap(i + 1);
        let d = self.tap(i + 2);
        let p = 0.5 * (c - a);
        let q = a - 2.5 * b + 2.0 * c - 0.5 * d;
        let r = 0.5 * (d - a) + 1.5 * (b - c);
        ((r * t + q) * t + p) * t + b
    }

    fn write(&mut self, x: f32) {
        self.buf[self.pos as usize] = flush(x);
        self.pos += 1;
        if self.pos == self.buf.len() as u64 {
            self.pos = 0;
        }
    }

    fn pass(&mut self, x: f32, gain: f32) -> f32 {
        let delayed = self.tap(self.delay);
        let v = x - gain * delayed;
        self.write(v);
        delayed + gain * v
    }
}

#[derive(Clone, Debug)]
struct Tank {
    mod_ap: PlateLine,
    first: PlateLine,
    last: PlateLine,
    diffuse: PlateLine,
    phase: f64,
    rate: f64,
    lp: f32,
}

impl Tank {
    fn new(left: bool) -> Self {
        if left {
            Self {
                mod_ap: PlateLine::new(672, 30),
                first: PlateLine::new(4453, 0),
                last: PlateLine::new(3720, 0),
                diffuse: PlateLine::new(1800, 0),
                phase: 0.0,
                rate: 0.5,
                lp: 0.0,
            }
        } else {
            Self {
                mod_ap: PlateLine::new(908, 30),
                first: PlateLine::new(4217, 0),
                last: PlateLine::new(3163, 0),
                diffuse: PlateLine::new(2656, 0),
                phase: 1.57079632679,
                rate: 0.31,
                lp: 0.0,
            }
        }
    }

    fn feed(&mut self, x: f32, decay: f32, damp: f32) {
        self.phase += 6.28318530718 * self.rate / 48000.0;
        if self.phase > 6.28318530718 {
            self.phase -= 6.28318530718;
        }
        let modulated = self.mod_ap.modulated(self.phase as f32);
        let v = x + 0.7 * modulated;
        self.mod_ap.write(v);
        let d = self.first.tap(self.first.delay);
        self.first.write(modulated - 0.7 * v);
        self.lp = flush(d + damp * (self.lp - d));
        let scattered = self
            .diffuse
            .pass(self.lp * decay, (decay + 0.15).clamp(0.25, 0.5));
        self.last.write(scattered);
    }
}

const PLATE_WAKE_EPS: f32 = 1.0e-9;
const PLATE_SLEEP_EPS: f32 = 1.0e-8;
/// Longer than 6 input diffusers (~3240) + full tank branch (~17651) frames.
const PLATE_SLEEP_FRAMES: u64 = 24000;

#[derive(Clone, Debug)]
pub(crate) struct PlateTank {
    input: Vec<PlateLine>,
    left: Tank,
    right: Tank,
    hp: f32,
    pub decay: f32,
    pub damp: Ramp,
    pub mix: Ramp,
    last_room: f32,
    last_damp_in: f32,
    last_damp_coef: f32,
    active: bool,
    quiet_frames: u64,
}

impl PlateTank {
    pub(crate) fn new() -> Self {
        let mut input = Vec::new();
        for n in [142u64, 107, 379, 277, 613, 491] {
            input.push(PlateLine::new(n, 0));
        }
        Self {
            input,
            left: Tank::new(true),
            right: Tank::new(false),
            hp: 0.0,
            decay: 0.5,
            damp: Ramp::at(0.0),
            mix: Ramp::at(0.0),
            last_room: -1.0,
            last_damp_in: -1.0,
            last_damp_coef: 0.0,
            active: false,
            quiet_frames: 0,
        }
    }

    #[allow(dead_code)]
    pub(crate) fn is_active(&self) -> bool {
        self.active
    }

    pub(crate) fn aim_damp(&mut self, damp_pct: f32) {
        if damp_pct != self.last_damp_in {
            self.last_damp_in = damp_pct;
            self.last_damp_coef = 1.0 - cutoff_coef(16000.0 * (-0.042 * damp_pct).exp2());
        }
        self.damp.aim(self.last_damp_coef, 720);
    }

    pub(crate) fn tune(&mut self, seconds: f32) {
        if seconds == self.last_room {
            return;
        }
        self.last_room = seconds;
        // Retake already displays RT60 in seconds. Each branch applies decay twice.
        let branch: f32 =
            (672.0 + 4453.0 + 1800.0 + 3720.0 + 908.0 + 4217.0 + 2656.0 + 3163.0) / (2.0 * 29761.0);
        self.decay = 10.0f32.powf(-3.0 * branch / (2.0 * seconds));
    }

    pub(crate) fn step(&mut self, input: f32) -> (f32, f32) {
        let damp = self.damp.next();
        let has_in = input.abs() > PLATE_WAKE_EPS;
        if !self.active {
            if !has_in {
                return (0.0, 0.0);
            }
            self.active = true;
            self.quiet_frames = 0;
        }
        self.hp = flush(self.hp + 0.015585237 * (input - self.hp));
        let mut x = input - self.hp;
        for i in 0..6usize {
            x = self.input[i].pass(
                x,
                if i < 2 {
                    0.75
                } else if i < 4 {
                    0.625
                } else {
                    0.6
                },
            );
        }
        let l = self.left.last.tap(self.left.last.delay);
        let r = self.right.last.tap(self.right.last.delay);
        self.left.feed(x + r * self.decay, self.decay, damp);
        self.right.feed(x + l * self.decay, self.decay, damp);
        let vl = self.right.first.tap(plate_frames(266))
            + self.right.first.tap(plate_frames(2974))
            - self.right.diffuse.tap(plate_frames(1913))
            + self.right.last.tap(plate_frames(1996))
            - self.left.first.tap(plate_frames(1990))
            - self.left.diffuse.tap(plate_frames(187))
            - self.left.last.tap(plate_frames(1066));
        let vr = self.left.first.tap(plate_frames(353))
            + self.left.first.tap(plate_frames(3627))
            - self.left.diffuse.tap(plate_frames(1228))
            + self.left.last.tap(plate_frames(2673))
            - self.right.first.tap(plate_frames(2111))
            - self.right.diffuse.tap(plate_frames(335))
            - self.right.last.tap(plate_frames(121));
        let out_l = 0.6 * vl;
        let out_r = 0.6 * vr;
        if has_in
            || out_l.abs() > PLATE_SLEEP_EPS
            || out_r.abs() > PLATE_SLEEP_EPS
            || self.hp.abs() > PLATE_SLEEP_EPS
        {
            self.quiet_frames = 0;
        } else {
            self.quiet_frames += 1;
            if self.quiet_frames >= PLATE_SLEEP_FRAMES {
                self.active = false;
                self.quiet_frames = 0;
            }
        }
        (out_l, out_r)
    }
}

impl Default for PlateTank {
    fn default() -> Self {
        Self::new()
    }
}
