//! Building blocks of the live graph. Everything preallocates in `new`.

use crate::measure::db_to_gain;

/// Linear parameter ramp: a move becomes a bounded slope, so it makes no click.
#[derive(Clone, Copy, Debug)]
pub struct Ramp {
    pub cur: f32,
    pub target: f32,
    step: f32,
    left: u64,
}

/// 5 ms. Short, so a control move is at 90% within 30 ms of the move.
pub const SMOOTH_FRAMES: u64 = 240;

impl Ramp {
    pub fn at(v: f32) -> Self {
        Self {
            cur: v,
            target: v,
            step: 0.0,
            left: 0,
        }
    }

    pub fn aim(&mut self, target: f32, frames: u64) {
        if target != self.target {
            self.target = target;
            self.left = frames;
            self.step = (target - self.cur) / frames as f32;
        }
    }

    pub fn snap(&mut self) {
        self.cur = self.target;
        self.left = 0;
    }

    #[inline]
    pub fn next(&mut self) -> f32 {
        if self.left > 0 {
            self.left -= 1;
            self.cur = if self.left == 0 {
                self.target
            } else {
                self.cur + self.step
            };
        }
        self.cur
    }
}

impl Default for Ramp {
    fn default() -> Self {
        Self::at(0.0)
    }
}

#[inline]
pub(crate) fn flush(x: f32) -> f32 {
    if x.abs() < 0.00000000000000000001 {
        0.0
    } else {
        x
    }
}

/// Second order Butterworth high-pass (topology-preserving, safe to modulate).
#[derive(Clone, Copy, Debug)]
pub struct HighPass {
    pub a1: f32,
    pub a2: f32,
    pub a3: f32,
    l1: f32,
    l2: f32,
    r1: f32,
    r2: f32,
    last_hz: f32,
}

const K: f32 = 1.4142135;

impl HighPass {
    pub fn new() -> Self {
        let mut f = Self {
            a1: 0.0,
            a2: 0.0,
            a3: 0.0,
            l1: 0.0,
            l2: 0.0,
            r1: 0.0,
            r2: 0.0,
            last_hz: -1.0,
        };
        f.tune(20.0);
        f
    }

    pub fn tune(&mut self, hz: f32) {
        if hz == self.last_hz {
            return;
        }
        self.last_hz = hz;
        let g = (std::f32::consts::PI * hz / 48000.0).tan();
        self.a1 = 1.0 / (1.0 + g * (g + K));
        self.a2 = g * self.a1;
        self.a3 = g * self.a2;
    }

    pub fn left(&mut self, x: f32) -> f32 {
        let v3 = x - self.l2;
        let v1 = self.a1 * self.l1 + self.a2 * v3;
        let v2 = self.l2 + self.a2 * self.l1 + self.a3 * v3;
        self.l1 = flush(2.0 * v1 - self.l1);
        self.l2 = flush(2.0 * v2 - self.l2);
        x - K * v1 - v2
    }

    pub fn right(&mut self, x: f32) -> f32 {
        let v3 = x - self.r2;
        let v1 = self.a1 * self.r1 + self.a2 * v3;
        let v2 = self.r2 + self.a2 * self.r1 + self.a3 * v3;
        self.r1 = flush(2.0 * v1 - self.r1);
        self.r2 = flush(2.0 * v2 - self.r2);
        x - K * v1 - v2
    }
}

impl Default for HighPass {
    fn default() -> Self {
        Self::new()
    }
}

/// First order tilt around 1 kHz: `db` at the top, `-db` at the bottom, 0 dB at 1 kHz.
#[derive(Clone, Copy, Debug)]
pub struct Tilt {
    pub b0: f32,
    pub b1: f32,
    pub a1: f32,
    lx: f32,
    ly: f32,
    rx: f32,
    ry: f32,
    last_db: f32,
}

/// tan(pi * 1000 / 48000)
const TILT_K: f32 = 0.06554346;

impl Tilt {
    pub fn new() -> Self {
        let mut t = Self {
            b0: 1.0,
            b1: 0.0,
            a1: 0.0,
            lx: 0.0,
            ly: 0.0,
            rx: 0.0,
            ry: 0.0,
            last_db: f32::NAN,
        };
        t.tune(0.0);
        t
    }

    pub fn tune(&mut self, db: f32) {
        if db == self.last_db {
            return;
        }
        self.last_db = db;
        let a = db_to_gain(db);
        let d = 1.0 + a * TILT_K;
        self.b0 = (a + TILT_K) / d;
        self.b1 = (TILT_K - a) / d;
        self.a1 = (a * TILT_K - 1.0) / d;
    }

    // At 0 dB b0 = 1 and b1 = a1, so the output equals the input exactly.
    pub fn left(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + (self.b1 * self.lx - self.a1 * self.ly);
        self.lx = x;
        self.ly = flush(y);
        y
    }

    pub fn right(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + (self.b1 * self.rx - self.a1 * self.ry);
        self.rx = x;
        self.ry = flush(y);
        y
    }
}

impl Default for Tilt {
    fn default() -> Self {
        Self::new()
    }
}

/// Saturation. `d` is 0..1; 0 is exactly transparent. A -12 dBFS peak keeps its level.
#[inline]
pub fn saturate(x: f32, d: f32) -> f32 {
    let k = 1.0 + 11.0 * d;
    let shaped = (k * x).tanh() * 0.25 / (k * 0.25).tanh();
    x + (4.0 * d).min(1.0) * (shaped - x)
}

#[inline]
fn flush64(x: f64) -> f64 {
    if x.abs() < 1.0e-24 {
        0.0
    } else {
        x
    }
}

/// Overflow-proof first antiderivative of tanh(x): ln(cosh(x)).
#[inline]
fn adaa_tanh_f1(x: f64) -> f64 {
    let a = x.abs();
    a + (-2.0 * a).exp().ln_1p() - 0.693147180559945309417
}

/// 6th-order (3+3) polyphase HIIR half-band 2x upsampler (<0.01 dB ripple to 0.44*Fs, >94 dB stopband).
#[derive(Clone, Copy, Debug, Default)]
pub struct HalfbandUp {
    a0_0: f64,
    a0_1: f64,
    a0_2: f64,
    a1_0: f64,
    a1_1: f64,
    a1_2: f64,
}

impl HalfbandUp {
    #[inline]
    pub fn step(&mut self, x: f64) -> (f64, f64) {
        let p0 = 0.045362164348961 * x + self.a0_0;
        self.a0_0 = flush64(x - 0.045362164348961 * p0);
        let p1 = 0.337149687979074 * p0 + self.a0_1;
        self.a0_1 = flush64(p0 - 0.337149687979074 * p1);
        let out_old = 0.708064136363538 * p1 + self.a0_2;
        self.a0_2 = flush64(p1 - 0.708064136363538 * out_old);

        let q0 = 0.168087481234502 * x + self.a1_0;
        self.a1_0 = flush64(x - 0.168087481234502 * q0);
        let q1 = 0.522377854308354 * q0 + self.a1_1;
        self.a1_1 = flush64(q0 - 0.522377854308354 * q1);
        let out_new = 0.897445591172774 * q1 + self.a1_2;
        self.a1_2 = flush64(q1 - 0.897445591172774 * out_new);
        (out_old, out_new)
    }
}

/// 6th-order (3+3) polyphase HIIR half-band 2x decimator (>94 dB stopband rejection).
#[derive(Clone, Copy, Debug, Default)]
pub struct HalfbandDown {
    a0_0: f64,
    a0_1: f64,
    a0_2: f64,
    a1_0: f64,
    a1_1: f64,
    a1_2: f64,
}

impl HalfbandDown {
    #[inline]
    pub fn step(&mut self, older: f64, newer: f64) -> f64 {
        let p0 = 0.045362164348961 * newer + self.a0_0;
        self.a0_0 = flush64(newer - 0.045362164348961 * p0);
        let p1 = 0.337149687979074 * p0 + self.a0_1;
        self.a0_1 = flush64(p0 - 0.337149687979074 * p1);
        let out_a0 = 0.708064136363538 * p1 + self.a0_2;
        self.a0_2 = flush64(p1 - 0.708064136363538 * out_a0);

        let q0 = 0.168087481234502 * older + self.a1_0;
        self.a1_0 = flush64(older - 0.168087481234502 * q0);
        let q1 = 0.522377854308354 * q0 + self.a1_1;
        self.a1_1 = flush64(q0 - 0.522377854308354 * q1);
        let out_a1 = 0.897445591172774 * q1 + self.a1_2;
        self.a1_2 = flush64(q1 - 0.897445591172774 * out_a1);
        0.5 * (out_a0 + out_a1)
    }
}

/// 8x cascaded HIIR + ADAA1 saturation stage (zero allocations, exact bypass at d == 0).
#[derive(Clone, Copy, Debug, Default)]
pub struct Drive8x {
    up1: HalfbandUp,
    up2: HalfbandUp,
    up3: HalfbandUp,
    dn3: HalfbandDown,
    dn2: HalfbandDown,
    dn1: HalfbandDown,
    xp: f64,
    w: f64,
    primed: bool,
}

#[inline]
fn adaa_drive_sample(
    a: f64,
    xp: f64,
    fp: f64,
    k: f64,
    scale: f64,
    kf: f64,
    tiny: f64,
    wet: f64,
) -> (f64, f64) {
    let fa = adaa_tanh_f1(k * a);
    let dx = a - xp;
    let shaped = if dx.abs() <= tiny {
        let mid: f64 = k * 0.5 * (a + xp);
        scale * mid.tanh()
    } else {
        kf * (fa - fp) / dx
    };
    (a + wet * (shaped - a), fa)
}

impl Drive8x {
    pub fn snap(&mut self, active: bool) {
        self.w = if active { 1.0 } else { 0.0 };
    }

    pub fn step(&mut self, x_in: f32, d_in: f32) -> f32 {
        let d = d_in as f64;
        if d <= 0.0 && self.w <= 0.0 {
            self.xp = x_in as f64;
            self.primed = false;
            return x_in;
        }
        let step_w: f64 = 1.0 / SMOOTH_FRAMES as f64;
        if d > 0.0 {
            self.w = (self.w + step_w).min(1.0);
        } else {
            self.w = (self.w - step_w).max(0.0);
            if self.w <= 0.0 {
                self.xp = x_in as f64;
                self.primed = false;
                return x_in;
            }
        }
        let x = x_in as f64;
        let (u0, u1) = self.up1.step(x);
        let (v0, v1) = self.up2.step(u0);
        let (v2, v3) = self.up2.step(u1);
        let (a0, a1) = self.up3.step(v0);
        let (a2, a3) = self.up3.step(v1);
        let (a4, a5) = self.up3.step(v2);
        let (a6, a7) = self.up3.step(v3);

        let k = 1.0 + 11.0 * d;
        let k25: f64 = k * 0.25;
        let scale = 0.25 / k25.tanh();
        let kf = scale / k;
        let tiny = 1.0e-5 / k;
        let wet = (4.0 * d).min(1.0);

        let xp0 = if self.primed { self.xp } else { a0 };
        self.primed = true;
        let fp0 = adaa_tanh_f1(k * xp0);
        let (o0, f0) = adaa_drive_sample(a0, xp0, fp0, k, scale, kf, tiny, wet);
        let (o1, f1) = adaa_drive_sample(a1, a0, f0, k, scale, kf, tiny, wet);
        let (o2, f2) = adaa_drive_sample(a2, a1, f1, k, scale, kf, tiny, wet);
        let (o3, f3) = adaa_drive_sample(a3, a2, f2, k, scale, kf, tiny, wet);
        let (o4, f4) = adaa_drive_sample(a4, a3, f3, k, scale, kf, tiny, wet);
        let (o5, f5) = adaa_drive_sample(a5, a4, f4, k, scale, kf, tiny, wet);
        let (o6, f6) = adaa_drive_sample(a6, a5, f5, k, scale, kf, tiny, wet);
        let (o7, _) = adaa_drive_sample(a7, a6, f6, k, scale, kf, tiny, wet);
        self.xp = a7;

        let d0 = self.dn3.step(o0, o1);
        let d1 = self.dn3.step(o2, o3);
        let d2 = self.dn3.step(o4, o5);
        let d3 = self.dn3.step(o6, o7);
        let e0 = self.dn2.step(d0, d1);
        let e1 = self.dn2.step(d2, d3);
        let y = self.dn1.step(e0, e1);
        (x + self.w * (y - x)) as f32
    }
}

/// Transient shaper state: a peak follower and a fast and a slow average of it.
#[derive(Clone, Copy, Debug)]
pub struct Punch {
    peak: f32,
    fast: f32,
    slow: f32,
}

impl Punch {
    pub fn new() -> Self {
        Self {
            peak: 0.0,
            fast: 0.0,
            slow: 0.0,
        }
    }

    /// Gain for this frame. `amount` is -1 (soft) .. 1 (sharp).
    pub fn gain(&mut self, level: f32, amount: f32) -> f32 {
        // Peak follower: instant attack, 50 ms release.
        self.peak = flush(level.max(self.peak * 0.99958));
        self.fast = flush(self.fast + (self.peak - self.fast) * 0.0206); // 1 ms
        self.slow = flush(self.slow + (self.peak - self.slow) * 0.00069); // 30 ms
        if amount == 0.0 {
            return 1.0;
        }
        let ratio = ((self.fast + 0.001) / (self.slow + 0.001)).clamp(0.25, 4.0);
        ratio.powf(amount)
    }
}

impl Default for Punch {
    fn default() -> Self {
        Self::new()
    }
}

/// Ducking envelope shared by all lanes: 5 ms down, 200 ms back.
#[derive(Clone, Copy, Debug)]
pub struct Pump {
    env: f32,
    phase: u64,
    attacking: bool,
}

const PUMP_ATTACK: f32 = 0.004166667; // 1/240
const PUMP_RELEASE: u64 = 9600;

impl Pump {
    pub fn new() -> Self {
        Self {
            env: 0.0,
            phase: PUMP_RELEASE,
            attacking: false,
        }
    }

    pub fn kick(&mut self) {
        self.attacking = true;
    }

    pub fn next(&mut self) -> f32 {
        if self.attacking {
            self.env += PUMP_ATTACK;
            if self.env >= 1.0 {
                self.env = 1.0;
                self.attacking = false;
                self.phase = 0;
            }
        } else if self.phase < PUMP_RELEASE {
            self.phase += 1;
            self.env = 0.5 + 0.5 * (std::f32::consts::PI * self.phase as f32 / PUMP_RELEASE as f32).cos();
        } else {
            self.env = 0.0;
        }
        self.env
    }
}

impl Default for Pump {
    fn default() -> Self {
        Self::new()
    }
}

// ---- reverb: 4 allpass diffusers into an 8 line feedback delay network ----

const LINES: u64 = 8;
const LINE_CAP: u64 = 4096;
const AP_CAP: u64 = 512;

fn line_len(i: u64) -> u64 {
    const V: [u64; 8] = [1433, 1601, 1867, 2053, 2251, 2399, 2617, 2797];
    V[i as usize]
}

fn ap_len(i: u64) -> u64 {
    const V: [u64; 4] = [142, 107, 379, 277];
    V[i as usize]
}

const REVERB_WAKE_EPS: f32 = 1.0e-9;
const REVERB_SLEEP_EPS: f32 = 1.0e-8;
/// Longer than allpass chain (905) + longest FDN line (2797) = 3702 frames.
const REVERB_SLEEP_FRAMES: u64 = 4096;

#[derive(Clone, Debug)]
pub struct Reverb {
    lines: Vec<f32>,
    aps: Vec<f32>,
    pub gains: Vec<f32>,
    tone: f32,
    pos: u64,
    pub input: f32,
    last_room: f32,
    active: bool,
    quiet_frames: u64,
}

impl Reverb {
    pub fn new() -> Self {
        let mut r = Self {
            lines: vec![0.0f32; (LINES * LINE_CAP) as usize],
            aps: vec![0.0f32; (4 * AP_CAP) as usize],
            gains: vec![0.0f32; LINES as usize],
            tone: 0.0,
            pos: 0,
            input: 0.0,
            last_room: -1.0,
            active: false,
            quiet_frames: 0,
        };
        r.tune(1.8);
        r
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    /// `seconds` is the time to decay by 60 dB.
    pub fn tune(&mut self, seconds: f32) {
        if seconds == self.last_room {
            return;
        }
        self.last_room = seconds;
        let mut mean = 0.0f32;
        for i in 0..LINES {
            let g = 10.0f32.powf(-3.0 * line_len(i) as f32 / (seconds * 48000.0));
            self.gains[i as usize] = g;
            mean += g / 8.0;
        }
        // Keeps the return level similar for short and long rooms.
        self.input = (1.0 - mean * mean).sqrt();
    }

    pub fn step(&mut self, l: f32, right: f32) -> (f32, f32) {
        let has_in = l.abs() > REVERB_WAKE_EPS || right.abs() > REVERB_WAKE_EPS;
        if !self.active {
            if !has_in {
                return (0.0, 0.0);
            }
            self.active = true;
            self.quiet_frames = 0;
        }
        // A dull input keeps the tail warm; damping inside the loop would shorten the set length.
        self.tone = flush(self.tone + 0.6 * ((l + right) * 0.5 - self.tone));
        let mut x = self.tone * self.input;
        for i in 0..4u64 {
            let n = ap_len(i);
            let at = (i * AP_CAP + self.pos % n) as usize;
            let delayed = self.aps[at];
            let v = x + 0.6 * delayed;
            self.aps[at] = flush(v);
            x = delayed - 0.6 * v;
        }
        let mut s = [0.0f32; 8];
        for i in 0..LINES {
            let read = (self.pos + LINE_CAP - line_len(i)) % LINE_CAP;
            let v = self.lines[(i * LINE_CAP + read) as usize];
            s[i as usize] = flush(v * self.gains[i as usize]);
        }
        let out_l = (s[0] - s[2] + s[4] - s[6]) * 0.7;
        let out_r = (s[1] - s[3] + s[5] - s[7]) * 0.7;
        // Fast Walsh-Hadamard, orthogonal after scaling.
        for half in 0..3u64 {
            let h: u64 = if half == 0 {
                1
            } else if half == 1 {
                2
            } else {
                4
            };
            for i in 0..LINES {
                if (i / h) % 2 == 0 {
                    let a = s[i as usize];
                    let b = s[(i + h) as usize];
                    s[i as usize] = a + b;
                    s[(i + h) as usize] = a - b;
                }
            }
        }
        for i in 0..LINES {
            self.lines[(i * LINE_CAP + self.pos % LINE_CAP) as usize] = x + s[i as usize] * 0.35355339;
        }
        self.pos += 1;
        if has_in
            || out_l.abs() > REVERB_SLEEP_EPS
            || out_r.abs() > REVERB_SLEEP_EPS
            || self.tone.abs() > REVERB_SLEEP_EPS
        {
            self.quiet_frames = 0;
        } else {
            self.quiet_frames += 1;
            if self.quiet_frames >= REVERB_SLEEP_FRAMES {
                self.active = false;
                self.quiet_frames = 0;
            }
        }
        (out_l, out_r)
    }
}

impl Default for Reverb {
    fn default() -> Self {
        Self::new()
    }
}

// ---- echo: tempo synced stereo delay ----

/// 4 s: a half note at 30 BPM.
pub const ECHO_CAP: u64 = 192000;
const ECHO_FADE: u64 = 1440;

#[derive(Clone, Debug)]
pub struct Delay {
    buf: Vec<f32>,
    pos: u64,
    delay: u64,
    next: u64,
    want: u64,
    fade: u64,
}

impl Delay {
    pub fn new() -> Self {
        Self {
            buf: vec![0.0f32; (ECHO_CAP * 2) as usize],
            pos: 0,
            delay: 12000,
            next: 12000,
            want: 12000,
            fade: 0,
        }
    }

    /// Changes of time crossfade between two read points.
    pub fn aim(&mut self, frames: u64) {
        self.want = frames.clamp(1, ECHO_CAP - 1);
    }

    pub fn snap(&mut self) {
        self.delay = self.want;
        self.next = self.want;
        self.fade = 0;
    }

    pub fn step(&mut self, l: f32, r: f32, feedback: f32) -> (f32, f32) {
        if self.fade == 0 && self.want != self.delay {
            self.next = self.want;
            self.fade = ECHO_FADE;
        }
        let w = (self.pos % ECHO_CAP) as usize;
        let a = ((self.pos + ECHO_CAP - self.delay) % ECHO_CAP) as usize;
        let mut yl = self.buf[a * 2];
        let mut yr = self.buf[a * 2 + 1];
        if self.fade > 0 {
            let b = ((self.pos + ECHO_CAP - self.next) % ECHO_CAP) as usize;
            let t = 1.0 - self.fade as f32 / ECHO_FADE as f32;
            yl += t * (self.buf[b * 2] - yl);
            yr += t * (self.buf[b * 2 + 1] - yr);
            self.fade -= 1;
            if self.fade == 0 {
                self.delay = self.next;
            }
        }
        self.buf[w * 2] = flush(l + yl * feedback);
        self.buf[w * 2 + 1] = flush(r + yr * feedback);
        self.pos += 1;
        (yl, yr)
    }
}

impl Default for Delay {
    fn default() -> Self {
        Self::new()
    }
}

// ---- true peak limiter ----

/// Attack look-ahead (2 ms).
const LOOK: u64 = 96;
const QUEUE: u64 = 128;
/// Frames of delay through the limiter.
pub const LIMITER_LATENCY: u64 = 111;
/// Margin under the ceiling for what 4x sampling cannot see.
pub const LIMITER_MARGIN_DB: f32 = 0.2;

#[derive(Clone, Debug)]
pub struct Limiter {
    left: crate::measure::TruePeak,
    right: crate::measure::TruePeak,
    delay: Vec<f32>,
    last_peak: f32,
    n: u64,
    q_gain: Vec<f32>,
    q_at: Vec<u64>,
    q_head: u64,
    q_len: u64,
    released: f32,
    ring: Vec<f32>,
    sum: f64,
    below: u64,
    /// Smallest gain since the meter was last read.
    pub reduction: f32,
}

impl Limiter {
    pub fn new() -> Self {
        Self {
            left: crate::measure::TruePeak::new(),
            right: crate::measure::TruePeak::new(),
            delay: vec![0.0f32; (LIMITER_LATENCY * 2) as usize],
            last_peak: 0.0,
            n: 0,
            q_gain: vec![1.0f32; QUEUE as usize],
            q_at: vec![0u64; QUEUE as usize],
            q_head: 0,
            q_len: 0,
            released: 1.0,
            ring: vec![1.0f32; LOOK as usize],
            sum: LOOK as f64,
            below: 0,
            reduction: 1.0,
        }
    }

    /// `ceiling` is linear. Returns the frame that entered LIMITER_LATENCY frames ago.
    pub fn step(&mut self, l: f32, r: f32, ceiling: f32) -> (f32, f32) {
        let peak = self.left.push(l).max(self.right.push(r));
        // A sample borders two intervals; its gain must satisfy both.
        let both = peak.max(self.last_peak);
        self.last_peak = peak;
        let need = if both > ceiling { ceiling / both } else { 1.0 };

        while self.q_len > 0 && self.q_gain[((self.q_head + self.q_len - 1) % QUEUE) as usize] >= need {
            self.q_len -= 1;
        }
        let tail = ((self.q_head + self.q_len) % QUEUE) as usize;
        self.q_gain[tail] = need;
        self.q_at[tail] = self.n;
        self.q_len += 1;
        if self.q_at[self.q_head as usize] + LOOK <= self.n {
            self.q_head = (self.q_head + 1) % QUEUE;
            self.q_len -= 1;
        }
        let held = self.q_gain[self.q_head as usize];
        let recovered = self.released + (1.0 - self.released) * 0.00021; // 100 ms
        self.released = if recovered > 0.99999 {
            held.min(1.0)
        } else {
            held.min(recovered)
        };

        let slot = (self.n % LOOK) as usize;
        let old = self.ring[slot];
        if old < 1.0 {
            self.below -= 1;
        }
        if self.released < 1.0 {
            self.below += 1;
        }
        self.ring[slot] = self.released;
        self.sum = self.sum + self.released as f64 - old as f64;
        if self.below == 0 {
            self.sum = LOOK as f64;
        }
        let gain = (self.sum / LOOK as f64) as f32;
        if gain < self.reduction {
            self.reduction = gain;
        }

        let d = (self.n % LIMITER_LATENCY) as usize;
        let out_l = self.delay[d * 2];
        let out_r = self.delay[d * 2 + 1];
        self.delay[d * 2] = l;
        self.delay[d * 2 + 1] = r;
        self.n += 1;
        (out_l * gain, out_r * gain)
    }
}

impl Default for Limiter {
    fn default() -> Self {
        Self::new()
    }
}
