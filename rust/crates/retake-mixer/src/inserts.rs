//! Stereo inserts adapted from FableSynth src/engine/ott-worklet.js (AGPL-3.0).
//! The graph owns all history. No strings, allocations or shared filter state in the sample loop.

use crate::controls::{control_at, insert_control, Control, MAX_LANES};
use crate::dsp::{flush, Ramp, SMOOTH_FRAMES};
use crate::live::Controls;
use crate::measure::{db_to_gain, gain_to_db};

pub(crate) fn pole(ms: f32) -> f32 {
    1.0 - (-1.0 / (48.0 * ms)).exp()
}

pub(crate) fn cutoff_coef(hz: f32) -> f32 {
    1.0 - (-std::f32::consts::PI * hz / 24000.0).exp()
}

#[derive(Clone, Copy, Debug)]
struct MatchEnergy {
    input: f32,
    wet: f32,
    gain: f32,
    target: f32,
    tick: u64,
}

impl Default for MatchEnergy {
    fn default() -> Self {
        Self {
            input: 0.0,
            wet: 0.0,
            gain: 1.0,
            target: 1.0,
            tick: 0,
        }
    }
}

impl MatchEnergy {
    fn next(&mut self, l: f32, r: f32, wl: f32, wr: f32) -> f32 {
        let power = 0.5 * (l * l + r * r);
        self.input = flush(self.input + 0.000069442 * (power - self.input));
        self.wet = flush(self.wet + 0.000069442 * (0.5 * (wl * wl + wr * wr) - self.wet));
        if self.tick == 0 && power > 1e-12 && self.input > 1e-12 && self.wet > 1e-16 {
            self.target = (self.input / self.wet).sqrt().clamp(0.003981072, 15.848932);
        }
        self.tick = (self.tick + 1) % 16;
        self.gain += (self.target - self.gain) * 0.000138879;
        self.gain
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Detector {
    pub attack: f32,
    pub release: f32,
    pub env: f32,
    last_attack: f32,
    last_release: f32,
}

impl Default for Detector {
    fn default() -> Self {
        Self {
            attack: 0.0,
            release: 0.0,
            env: 0.0,
            last_attack: -1.0,
            last_release: -1.0,
        }
    }
}

impl Detector {
    pub(crate) fn tune(&mut self, attack: f32, release: f32) {
        if attack != self.last_attack {
            self.last_attack = attack;
            self.attack = pole(attack.max(0.1));
        }
        if release != self.last_release {
            self.last_release = release;
            self.release = pole(release.max(0.1));
        }
    }

    fn db(&mut self, l: f32, r: f32) -> f32 {
        let peak = l.abs().max(r.abs());
        self.env = flush(
            self.env
                + (peak - self.env)
                    * (if peak > self.env {
                        self.attack
                    } else {
                        self.release
                    }),
        );
        gain_to_db(self.env)
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Compressor {
    pub gr: f32,
    pub det: Detector,
    makeup: MatchEnergy,
    pub key: u64,
    pub old_key: u64,
    pub want_key: u64,
    pub key_fade: u64,
    pub hp: f32,
    pub hp_on: bool,
    pub last_hp_hz: f32,
    pub lp_l: f32,
    pub lp_r: f32,
    pub old_lp_l: f32,
    pub old_lp_r: f32,
    pub makeup_mix: Ramp,
    pub wet: Ramp,
    pub threshold: Ramp,
    pub ratio: Ramp,
}

impl Default for Compressor {
    fn default() -> Self {
        Self {
            gr: 1.0,
            det: Detector::default(),
            makeup: MatchEnergy::default(),
            key: 0,
            old_key: 0,
            want_key: 0,
            key_fade: 0,
            hp: 0.0,
            hp_on: false,
            last_hp_hz: -1.0,
            lp_l: 0.0,
            lp_r: 0.0,
            old_lp_l: 0.0,
            old_lp_r: 0.0,
            makeup_mix: Ramp::at(1.0),
            wet: Ramp::at(0.0),
            threshold: Ramp::at(-16.0),
            ratio: Ramp::at(4.0),
        }
    }
}

impl Compressor {
    pub(crate) fn prepare_key(&mut self) {
        if self.key_fade == 0 && self.want_key != self.key {
            self.old_key = self.key;
            self.old_lp_l = self.lp_l;
            self.old_lp_r = self.lp_r;
            self.key = self.want_key;
            self.lp_l = 0.0;
            self.lp_r = 0.0;
            self.key_fade = SMOOTH_FRAMES;
        }
    }

    pub(crate) fn step(
        &mut self,
        l: f32,
        r: f32,
        kl: f32,
        kr: f32,
        okl: f32,
        okr: f32,
    ) -> (f32, f32) {
        self.prepare_key();
        let wet = self.wet.next();
        let threshold = self.threshold.next();
        let ratio = self.ratio.next();
        let mmix = self.makeup_mix.next();
        self.gr = 1.0;
        if wet == 0.0 {
            if self.key_fade > 0 {
                self.key_fade -= 1;
            }
            return (l, r);
        }
        let mut nx = l;
        let mut ny = r;
        let use_hp = self.key != 0 || self.hp_on;
        if use_hp {
            let sx = if self.key != 0 { kl } else { l };
            let sy = if self.key != 0 { kr } else { r };
            self.lp_l = flush(self.lp_l + self.hp * (sx - self.lp_l));
            self.lp_r = flush(self.lp_r + self.hp * (sy - self.lp_r));
            nx = sx - self.lp_l;
            ny = sy - self.lp_r;
        } else {
            self.lp_l = 0.0;
            self.lp_r = 0.0;
        }
        let mut x = nx;
        let mut y = ny;
        if self.key_fade > 0 {
            let mut ox = l;
            let mut oy = r;
            if self.old_key != 0 || self.hp_on {
                let osx = if self.old_key != 0 { okl } else { l };
                let osy = if self.old_key != 0 { okr } else { r };
                self.old_lp_l = flush(self.old_lp_l + self.hp * (osx - self.old_lp_l));
                self.old_lp_r = flush(self.old_lp_r + self.hp * (osy - self.old_lp_r));
                ox = osx - self.old_lp_l;
                oy = osy - self.old_lp_r;
            } else {
                self.old_lp_l = 0.0;
                self.old_lp_r = 0.0;
            }
            let w = self.key_fade as f32 / SMOOTH_FRAMES as f32;
            x = nx + w * (ox - nx);
            y = ny + w * (oy - ny);
            self.key_fade -= 1;
        }
        let over = (self.det.db(x, y) - threshold).max(0.0);
        let knee = if over < 9.0 {
            over * over / 18.0
        } else {
            over - 4.5
        };
        let mut g = db_to_gain(knee * (1.0 / ratio - 1.0));
        self.gr = 1.0 + wet * (g - 1.0);
        // External keys duck the signal; smoothly ramp makeup out/in on key switch so gain never jumps.
        if mmix > 0.0 {
            let mg = self.makeup.next(l, r, l * g, r * g);
            g *= 1.0 + mmix * (mg - 1.0);
        } else {
            let _ = self.makeup.next(l, r, l * g, r * g);
        }
        let gain = 1.0 + wet * (g - 1.0);
        (l * gain, r * gain)
    }
}

fn knee6(x: f32) -> f32 {
    if x <= -3.0 {
        0.0
    } else if x >= 3.0 {
        x
    } else {
        (x + 3.0) * (x + 3.0) / 12.0
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct OttBand {
    pub det: Detector,
    pub reduction: f32,
}

/// Static band response before envelope smoothing and automatic makeup.
pub fn ott_target(db: f32, up: f32, down: f32) -> f32 {
    let floor = ((db + 90.0) / 18.0).clamp(0.0, 1.0);
    let boost = (knee6(-36.0 - db) * 0.75).min(24.0) * up * floor;
    boost - knee6(db + 18.0) * 0.9 * down
}

impl OttBand {
    fn gain(&mut self, l: f32, r: f32, up: f32, down: f32) -> f32 {
        let db = self.det.db(l, r);
        let target = ott_target(db, up, down);
        let speed = if target < self.reduction {
            self.det.attack
        } else {
            self.det.release
        };
        self.reduction = flush(self.reduction + (target - self.reduction) * speed);
        db_to_gain(self.reduction)
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Ott {
    pub bands: [OttBand; 3],
    makeup: MatchEnergy,
    low: f32,
    high: f32,
    ll: f32,
    lr: f32,
    ml: f32,
    mr: f32,
    pub up: f32,
    pub down: f32,
    pub depth: Ramp,
}

impl Default for Ott {
    fn default() -> Self {
        Self {
            bands: [OttBand::default(); 3],
            makeup: MatchEnergy::default(),
            low: cutoff_coef(120.0),
            high: cutoff_coef(2500.0),
            ll: 0.0,
            lr: 0.0,
            ml: 0.0,
            mr: 0.0,
            up: 1.0,
            down: 1.0,
            depth: Ramp::at(0.0),
        }
    }
}

impl Ott {
    pub(crate) fn step(&mut self, l: f32, r: f32) -> (f32, f32) {
        let mix = self.depth.next();
        if mix == 0.0 {
            return (l, r);
        }
        // Complementary splits sum back to the dry input at unity.
        self.ll = flush(self.ll + self.low * (l - self.ll));
        self.lr = flush(self.lr + self.low * (r - self.lr));
        self.ml = flush(self.ml + self.high * (l - self.ll - self.ml));
        self.mr = flush(self.mr + self.high * (r - self.lr - self.mr));
        let hl = l - self.ll - self.ml;
        let hr = r - self.lr - self.mr;
        let a = self.bands[0].gain(self.ll, self.lr, self.up, self.down);
        let b = self.bands[1].gain(self.ml, self.mr, self.up, self.down);
        let c = self.bands[2].gain(hl, hr, self.up, self.down);
        let wl = self.ll * a + self.ml * b + hl * c;
        let wr = self.lr * a + self.mr * b + hr * c;
        let g = self.makeup.next(l, r, wl, wr);
        (l + mix * (wl * g - l), r + mix * (wr * g - r))
    }
}

#[derive(Clone, Copy, Debug)]
pub struct EqFilter {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    l1: f64,
    l2: f64,
    r1: f64,
    r2: f64,
}

impl Default for EqFilter {
    fn default() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            l1: 0.0,
            l2: 0.0,
            r1: 0.0,
            r2: 0.0,
        }
    }
}

impl EqFilter {
    pub fn design(hz: f32, db: f32, q: f32, shape: f32) -> Self {
        if db == 0.0 {
            return Self::default();
        }
        let a = 10.0f64.powf(db as f64 / 40.0);
        let w = 3.141592653589793 * hz as f64 / 24000.0;
        let c = w.cos();
        let alpha = w.sin() / (2.0 * q as f64);
        if shape == 1.0 {
            let norm = 1.0 / (1.0 + alpha / a);
            return Self {
                b0: (1.0 + alpha * a) * norm,
                b1: -2.0 * c * norm,
                b2: (1.0 - alpha * a) * norm,
                a1: -2.0 * c * norm,
                a2: (1.0 - alpha / a) * norm,
                l1: 0.0,
                l2: 0.0,
                r1: 0.0,
                r2: 0.0,
            };
        }
        let sign: f64 = if shape == 0.0 { 1.0 } else { -1.0 };
        let t = 2.0 * a.sqrt() * alpha;
        let x = a + 1.0 - sign * (a - 1.0) * c;
        let y = a + 1.0 + sign * (a - 1.0) * c;
        let norm = 1.0 / (y + t);
        Self {
            b0: a * (x + t) * norm,
            b1: 2.0 * a * (sign * (a - 1.0) - (a + 1.0) * c) * norm,
            b2: a * (x - t) * norm,
            a1: -2.0 * (sign * (a - 1.0) + (a + 1.0) * c) * norm,
            a2: (y - t) * norm,
            l1: 0.0,
            l2: 0.0,
            r1: 0.0,
            r2: 0.0,
        }
    }

    fn step(&mut self, l: f32, r: f32) -> (f32, f32) {
        let x = l as f64;
        let y = r as f64;
        let a = self.b0 * x + self.l1;
        let b = self.b0 * y + self.r1;
        self.l1 = self.b1 * x - self.a1 * a + self.l2;
        self.l2 = self.b2 * x - self.a2 * a;
        self.r1 = self.b1 * y - self.a1 * b + self.r2;
        self.r2 = self.b2 * y - self.a2 * b;
        (a as f32, b as f32)
    }

    /// Squared magnitude of the actual biquad on the unit circle, in dB.
    pub fn response(&self, hz: f32) -> f32 {
        let w = std::f64::consts::PI * hz as f64 / 24000.0;
        let c = w.cos();
        let s = w.sin();
        let nr = (self.b0 + self.b2) * c + self.b1;
        let ni = (self.b0 - self.b2) * s;
        let dr = (1.0 + self.a2) * c + self.a1;
        let di = (1.0 - self.a2) * s;
        (10.0 * ((nr * nr + ni * ni) / (dr * dr + di * di)).log10()) as f32
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct EqBand {
    active: EqFilter,
    old: EqFilter,
    fade: u64,
    hz: f32,
    db: f32,
    q: f32,
    shape: f32,
    want_hz: f32,
    want_db: f32,
    want_q: f32,
    want_shape: f32,
    pending: bool,
}

impl Default for EqBand {
    fn default() -> Self {
        Self {
            active: EqFilter::default(),
            old: EqFilter::default(),
            fade: 0,
            hz: 0.0,
            db: 0.0,
            q: 0.0,
            shape: 0.0,
            want_hz: 0.0,
            want_db: 0.0,
            want_q: 0.0,
            want_shape: 0.0,
            pending: false,
        }
    }
}

impl EqBand {
    fn tune(&mut self, hz: f32, db: f32, q: f32, shape: f32, first: bool) {
        if first {
            self.active = EqFilter::design(hz, db, q, shape);
            self.old = self.active;
            self.fade = 0;
            self.hz = hz;
            self.db = db;
            self.q = q;
            self.shape = shape;
            self.pending = false;
            return;
        }
        if self.fade > 0 {
            // Queue the latest target until the current crossfade completes, preventing discontinuities.
            self.want_hz = hz;
            self.want_db = db;
            self.want_q = q;
            self.want_shape = shape;
            self.pending = true;
            return;
        }
        if self.hz == hz && self.db == db && self.q == q && self.shape == shape {
            self.pending = false;
            return;
        }
        // Crossfade stable filters instead of interpolating across poles.
        self.old = self.active;
        self.active = EqFilter::design(hz, db, q, shape);
        self.fade = SMOOTH_FRAMES;
        self.hz = hz;
        self.db = db;
        self.q = q;
        self.shape = shape;
        self.pending = false;
    }

    fn step(&mut self, l: f32, r: f32) -> (f32, f32) {
        if self.fade == 0 && self.pending {
            self.pending = false;
            if self.want_hz != self.hz
                || self.want_db != self.db
                || self.want_q != self.q
                || self.want_shape != self.shape
            {
                self.old = self.active;
                self.active = EqFilter::design(self.want_hz, self.want_db, self.want_q, self.want_shape);
                self.fade = SMOOTH_FRAMES;
                self.hz = self.want_hz;
                self.db = self.want_db;
                self.q = self.want_q;
                self.shape = self.want_shape;
            }
        }
        if self.fade == 0 && self.db == 0.0 {
            return (l, r);
        }
        let (a, c) = self.active.step(l, r);
        if self.fade == 0 {
            return (a, c);
        }
        let (x, y) = self.old.step(l, r);
        let w = self.fade as f32 / SMOOTH_FRAMES as f32;
        self.fade -= 1;
        (a + w * (x - a), c + w * (y - c))
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Inserts {
    pub bypass: bool,
    pub(crate) eq: [EqBand; 4],
    pub comp: Compressor,
    pub ott: Ott,
}

impl Default for Inserts {
    fn default() -> Self {
        Self {
            bypass: true,
            eq: [EqBand::default(); 4],
            comp: Compressor::default(),
            ott: Ott::default(),
        }
    }
}

fn setting(c: &Controls, lane: u64, control: Control) -> f32 {
    c.get(lane, insert_control(lane == MAX_LANES, control))
}

impl Inserts {
    pub(crate) fn tune(&mut self, c: &Controls, lane: u64, first: bool, count: u64) {
        let eq = setting(c, lane, Control::EqOn) > 0.5;
        for i in 0..4u64 {
            let k = Control::Band1Gain.index() + 4 * i;
            let db = if eq {
                setting(c, lane, control_at(k))
            } else {
                0.0
            };
            if db != 0.0 || self.eq[i as usize].db != 0.0 || self.eq[i as usize].fade != 0 || self.eq[i as usize].pending
            {
                self.eq[i as usize].tune(
                    setting(c, lane, control_at(k + 1)),
                    db,
                    setting(c, lane, control_at(k + 2)),
                    setting(c, lane, control_at(k + 3)),
                    first,
                );
            }
        }
        let depth = if setting(c, lane, Control::OttOn) > 0.5 {
            setting(c, lane, Control::Depth) * 0.01
        } else {
            0.0
        };
        if depth > 0.0 && self.ott.depth.cur == 0.0 && self.ott.depth.target == 0.0 {
            self.ott = Ott::default();
        }
        self.ott.depth.aim(depth, 720);
        if depth > 0.0 {
            let time = setting(c, lane, Control::OttTime);
            self.ott.bands[0].det.tune(8.0 * time, 180.0 * time);
            self.ott.bands[1].det.tune(3.0 * time, 120.0 * time);
            self.ott.bands[2].det.tune(time, 80.0 * time);
            self.ott.up = setting(c, lane, Control::Up) * 0.01;
            self.ott.down = setting(c, lane, Control::Down) * 0.01;
        }
        let mut on = setting(c, lane, Control::CompOn);
        if on > 0.5 {
            let key = setting(c, lane, Control::Key) as u64;
            if first || (self.comp.wet.cur == 0.0 && self.comp.wet.target == 0.0) {
                self.comp = Compressor {
                    key,
                    old_key: key,
                    want_key: key,
                    makeup_mix: Ramp::at(if key == 0 { 1.0 } else { 0.0 }),
                    ..Compressor::default()
                };
            } else if key != self.comp.want_key {
                // Preserve detector, gain reduction, wet, threshold, ratio and makeup continuity.
                self.comp.want_key = key;
                if self.comp.key_fade == 0 && self.comp.key != key {
                    self.comp.old_key = self.comp.key;
                    self.comp.old_lp_l = self.comp.lp_l;
                    self.comp.old_lp_r = self.comp.lp_r;
                    self.comp.key = key;
                    self.comp.lp_l = 0.0;
                    self.comp.lp_r = 0.0;
                    self.comp.key_fade = SMOOTH_FRAMES;
                }
            }
            self.comp
                .makeup_mix
                .aim(if key == 0 { 1.0 } else { 0.0 }, 960);
            let hp_hz = setting(c, lane, Control::KeyHP);
            if hp_hz != self.comp.last_hp_hz {
                self.comp.last_hp_hz = hp_hz;
                self.comp.hp = cutoff_coef(hp_hz);
                self.comp.hp_on = hp_hz > 20.0;
            }
            self.comp
                .det
                .tune(setting(c, lane, Control::Attack), setting(c, lane, Control::Release));
            self.comp.threshold.aim(setting(c, lane, Control::Threshold), 960);
            self.comp.ratio.aim(setting(c, lane, Control::Ratio), 960);
            if key > count {
                on = 0.0;
            }
        }
        self.comp.wet.aim(on, 960);
        if first {
            self.ott.depth.snap();
            self.comp.wet.snap();
            self.comp.threshold.snap();
            self.comp.ratio.snap();
            self.comp.makeup_mix.snap();
        }
        self.bypass = !eq
            && on == 0.0
            && depth == 0.0
            && self.ott.depth.cur == 0.0
            && self.comp.wet.cur == 0.0;
        for i in 0..4usize {
            if self.eq[i].fade != 0 || self.eq[i].pending {
                self.bypass = false;
            }
        }
    }

    pub(crate) fn step(
        &mut self,
        l: f32,
        r: f32,
        kl: f32,
        kr: f32,
        okl: f32,
        okr: f32,
    ) -> (f32, f32) {
        if self.bypass {
            return (l, r);
        }
        let mut x = l;
        let mut y = r;
        for i in 0..4usize {
            let (a, b) = self.eq[i].step(x, y);
            x = a;
            y = b;
        }
        let (a, b) = self.ott.step(x, y);
        self.comp.step(a, b, kl, kr, okl, okr)
    }
}
