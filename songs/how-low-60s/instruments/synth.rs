#![allow(unused_mut, unused_variables, unused_assignments, dead_code, non_snake_case, unused_parens, unused_imports)]
use retake_engine::{Rng, Sound, Trigger};

pub(crate) fn vec_filled<T: Clone>(n: u64, v: T) -> Vec<T> {
    vec![v; n as usize]
}


// The engine room of How Low, taken from the original program. One `Eng` holds one note.
// Sends to the reverb and the echo are gone: the mixer of Retake makes them.

pub(crate) const SR: f32 = 48000.0;
pub(crate) const TAU: f32 = 6.2831853;
pub(crate) const BEAT: f32 = 0.42857143;

/// `vel` is the note level for the picture, `gain` also holds the loudness of the instrument.
#[derive(Clone, Debug, Default)]
pub struct Eng {
    pub snd: Sound,
    pub seed: u32,
    pub gain: f32,
    pub vel: f32,
}


/// Room for `dur` seconds. `scale` is the fixed loudness of the instrument.
pub fn start(t: Trigger, dur: f32, scale: f32) -> Eng {
    Eng { snd: Sound::new(dur as f64), seed: (t.seed % 4000000000 + 1) as u32, gain: t.gain as f32 * scale, vel: (t.gain as f32).min(1.0f32), ..Default::default() }
}


/// The finished note, with its level and without a click at the end.
pub fn finish(mut e: Eng) -> Sound {
    let mut g = e.gain;
    for i in 0..e.snd.samples.len() as u64 { e.snd.samples[(i) as usize] *= g };
    let Eng { snd, .. } = e;
    snd
}


impl Eng {
    #[inline]
    pub(crate) fn put(&mut self, i: u64, l: f32, r: f32) {
        let mut e = self;
    if i * 2 + 1 < e.snd.samples.len() as u64 {
        e.snd.samples[(i * 2) as usize] += l;
        e.snd.samples[(i * 2 + 1) as usize] += r;
    }
}
}

/// Records a parameter for the picture.
#[inline]
pub(crate) fn show(e: &mut Eng, name: &str, unit: &str, i: u64, v: f32) {
    if i < e.snd.frames() { e.snd.trace(name, unit, i, v as f64) }
}


#[inline]
pub fn rnd(s: &mut u32) -> f32 {
    *s = *s ^ (*s << 13);
    *s = *s ^ (*s >> 17);
    *s = *s ^ (*s << 5);
    *s as f32 * 0.0000000004656613 - 1.0
}


pub fn mtof(m: f32) -> f32 { 440.0 * ((m - 69.0f32) / 12.0f32).exp2() }

pub fn at(t: f32) -> u64 { if t <= 0.0 { 0 } else { (t * SR) as u64 } }

pub fn sat(x: f32) -> f32 { (x).tanh() }


#[inline]
pub fn blep(p: f32, dt: f32) -> f32 {
    if p < dt {
        let mut x = p / dt;
        x + x - x * x - 1.0
    } else if p > 1.0 - dt {
        let mut x = (p - 1.0) / dt;
        x * x + x + x + 1.0
    } else { 0.0 }
}

pub fn wrap1(x: f32) -> f32 { x - (x).floor() }

pub fn saw(p: f32, dt: f32) -> f32 { 2.0 * p - 1.0 - blep(p, dt) }

#[inline]
pub fn pulse(p: f32, dt: f32, w: f32) -> f32 {
    let mut a: f32 = if p < w { 1.0 } else { -1.0 };
    a + blep(p, dt) - blep(wrap1(p + 1.0 - w), dt)
}


/// Topology-preserving state variable filter: low, band and high pass from one tick.
#[derive(Clone, Copy, Debug)]
pub struct Svf {
    pub a: f32,
    pub b: f32,
    pub lp: f32,
    pub bp: f32,
    pub hp: f32,
}
impl Default for Svf {
    fn default() -> Self {
        Self {
            a: 0.0,
            b: 0.0,
            lp: 0.0,
            bp: 0.0,
            hp: 0.0,
        }
    }
}


#[inline]
pub fn svg(fc: f32) -> f32 {
    (3.14159265 * (fc).clamp(16.0f32, 21000.0f32) / SR).tan()
}

impl Svf {
    #[inline]
    pub fn tick(&mut self, x: f32, g: f32, k: f32) {
        let mut s = self;
    let mut h = 1.0 / (1.0 + g * (g + k));
    s.hp = (x - (g + k) * s.a - s.b) * h;
    s.bp = g * s.hp + s.a;
    s.lp = g * s.bp + s.b;
    s.a = g * s.hp + s.bp;
    s.b = g * s.bp + s.lp;
}
}


/// One subtractive or FM voice. `wave`: 0 sine, 1 saw, 2 pulse, 3 triangle, 4 two-operator FM, 5 noise.
#[derive(Clone, Copy, Debug)]
pub struct Patch {
    pub wave: u64,
    pub uni: u64,
    pub det: f32,
    pub wide: f32,
    pub pw: f32,
    pub sub: f32,
    pub cut: f32,
    pub q: f32,
    pub env: f32,
    pub ed: f32,
    pub ftype: u64,
    pub a: f32,
    pub d: f32,
    pub s: f32,
    pub r: f32,
    pub drive: f32,
    pub ratio: f32,
    pub index: f32,
    pub fd: f32,
    pub vib: f32,
    pub glide: f32,
    pub gt: f32,
    pub lfo: f32,
    pub lfod: f32,
    pub g: f32,
    pub draw: bool,
    pub pan: f32,
    pub rv: f32,
    pub dl: f32,
}
impl Default for Patch {
    fn default() -> Self {
        Self {
            wave: 1,
            uni: 1,
            det: 0.0,
            wide: 0.7,
            pw: 0.5,
            sub: 0.0,
            cut: 18000.0,
            q: 0.7,
            env: 0.0,
            ed: 0.2,
            ftype: 0,
            a: 0.002,
            d: 0.2,
            s: 0.7,
            r: 0.05,
            drive: 0.0,
            ratio: 2.0,
            index: 3.0,
            fd: 0.2,
            vib: 0.0,
            glide: 0.0,
            gt: 0.03,
            lfo: 0.0,
            lfod: 0.0,
            g: 0.3,
            draw: false,
            pan: 0.0,
            rv: 0.0,
            dl: 0.0,
        }
    }
}


pub(crate) fn tone(e: &mut Eng, p: Patch, t: f32, m: f32, dur: f32, vel: f32) {
    let mut i0 = at(t);
    let mut n = at(dur + p.r * 5.0);
    let mut ph: [f32; 9] = [0.0; 9];
    let mut rt: [f32; 9] = [1.0; 9];
    let mut gl: [f32; 9] = [0.7; 9];
    let mut gr: [f32; 9] = [0.7; 9];
    let mut u = p.uni as f32;
    for k in 0..p.uni {
        ph[(k) as usize] = if p.uni > 1 { rnd(&mut e.seed) * 0.5 + 0.5 } else { 0.0 };
        let mut c = if p.uni > 1 { k as f32 / (u - 1.0) * 2.0 - 1.0 } else { 0.0 };
        rt[(k) as usize] = (c * p.det / 12.0f32).exp2();
        // Alternate sides so that neighbours in pitch sit far apart.
        let mut side: f32 = if k % 2 == 0 { 1.0 } else { -1.0 };
        let mut pan = (p.pan + c * side * p.wide).clamp(-1.0f32, 1.0f32);
        gl[(k) as usize] = ((pan + 1.0f32) * 0.785398f32).cos();
        gr[(k) as usize] = ((pan + 1.0f32) * 0.785398f32).sin();
    }
    let mut norm = p.g * vel / (u).powf(0.6f32);
    let mut base = mtof(m);
    let mut fl = Svf { ..Default::default() };
    let mut fr = Svf { ..Default::default() };
    let mut g: f32 = 0.1;
    let mut mp: f32 = 0.0;
    let mut sp: f32 = 0.0;
    let mut freq = base;
    let mut dt = base / SR;
    for i in 0..n {
        let mut x = i as f32 / SR;
        if i % 16 == 0 {
            let mut semi = p.glide * (-x / p.gt).exp() + p.vib * (TAU * 5.6f32 * x).sin() * (x * 5.0f32).min(1.0f32);
            freq = base * (semi / 12.0f32).exp2();
            dt = freq / SR;
            let mut oct = p.env * (-x / p.ed).exp() + p.lfod * (TAU * p.lfo * x).sin();
            g = svg(p.cut * (oct).exp2());
        }
        let mut amp = if x < p.a { x / p.a } else { p.s + (1.0 - p.s) * (-(x - p.a) / p.d).exp() };
        if x > dur { amp *= (-(x - dur) / p.r).exp() };
        if p.draw {
            show(e, "pitch", "Hz", i0 + i, freq);
            { let vel = e.vel; show(e, "level", "", i0 + i, amp * vel * vel) }
        }
        let mut l: f32 = 0.0;
        let mut r: f32 = 0.0;
        if p.wave == 4 { mp = wrap1(mp + dt * p.ratio) };
        for k in 0..p.uni {
            let mut q = wrap1(ph[(k) as usize] + dt * rt[(k) as usize]);
            ph[(k) as usize] = q;
            let mut y = if p.wave == 1 { saw(q, dt) }
                else if p.wave == 2 { pulse(q, dt, p.pw) }
                else if p.wave == 3 { 4.0 * (q - 0.5f32).abs() - 1.0 }
                else if p.wave == 0 { (TAU * q).sin() }
                else if p.wave == 4 { (TAU * q + p.index * (-x / p.fd).exp() * (TAU * mp).sin()).sin() }
                else { rnd(&mut e.seed) };
            l += y * gl[(k) as usize];
            r += y * gr[(k) as usize];
        }
        if p.sub > 0.0 {
            sp = wrap1(sp + dt * 0.5);
            let mut y = p.sub * (TAU * sp).sin();
            l += y;
            r += y;
        }
        fl.tick(l, g, 1.0 / p.q);
        fr.tick(r, g, 1.0 / p.q);
        if p.ftype == 0 { l = fl.lp; r = fr.lp } else if p.ftype == 1 { l = fl.bp; r = fr.bp } else { l = fl.hp; r = fr.hp };
        if p.drive > 0.0 {
            l = sat(l * p.drive);
            r = sat(r * p.drive);
        }
        l *= amp * norm;
        r *= amp * norm;
        e.put(i0 + i, l, r)
    }
}


/// Antialiased tanh: the slope of its integral between neighbouring samples, so the clipper makes
/// far less of the harsh, unrelated high end that plain clipping folds back down.
#[derive(Clone, Copy, Debug)]
pub struct Clip {
    pub x: f32,
    pub f: f32,
}
impl Default for Clip {
    fn default() -> Self {
        Self {
            x: 0.0,
            f: 0.0,
        }
    }
}


#[inline]
pub(crate) fn lncosh(x: f32) -> f32 {
    let mut a = (x).abs();
    a + (1.0 + (-2.0f32 * a).exp()).ln() - 0.6931472
}

impl Clip {
    #[inline]
    pub fn tick(&mut self, x: f32) -> f32 {
        let mut c = self;
    let mut f = lncosh(x);
    let mut d = x - c.x;
    let mut y = if (d).abs() > 0.004 { (f - c.f) / d } else { ((x + c.x) * 0.5f32).tanh() };
    c.x = x;
    c.f = f;
    y
}
}


/// Three-band compression, down from above and up from below, blended with the dry signal.
/// The bands are split by subtraction, so with no gain change they add back up exactly.
pub(crate) fn bands(e: &mut Eng, depth: f32, lowup: bool) {
    let mut l1: [Svf; 2] = [Svf { ..Default::default() }; 2];
    let mut l2: [Svf; 2] = [Svf { ..Default::default() }; 2];
    let mut env: [f32; 3] = [0.0; 3];
    let mut gn: [f32; 3] = [1.0; 3];
    let mut thr: [f32; 3] = [0.20, 0.13, 0.055];
    let mut g1 = svg(170.0);
    let mut g2 = svg(2400.0);
    for i in 0..e.snd.frames() {
        let mut x: [f32; 6] = [0.0; 6];
        for c in 0..2u64 {
            let mut v = e.snd.samples[(i * 2 + c) as usize];
            l1[(c) as usize].tick(v, g1, 1.4);
            let mut rest = v - l1[(c) as usize].lp;
            l2[(c) as usize].tick(rest, g2, 1.4);
            x[(c) as usize] = l1[(c) as usize].lp;
            x[(2 + c) as usize] = l2[(c) as usize].lp;
            x[(4 + c) as usize] = rest - l2[(c) as usize].lp;
        }
        for b in 0..3u64 {
            let mut pk = ((x[(b * 2) as usize]).abs()).max((x[(b * 2 + 1) as usize]).abs());
            env[(b) as usize] += (pk - env[(b) as usize]) * (if pk > env[(b) as usize] { 0.004 } else { 0.00022 });
            if i % 8 == 0 {
                let mut r = env[(b) as usize] / thr[(b) as usize];
                let mut g: f32 = 1.0;
                if r > 1.0 { g = (r).powf(-0.65f32) }
                else if r > 0.03 && (b > 0 || lowup) { g = (2.6f32).min((r).powf(-0.40f32)) };
                gn[(b) as usize] = 1.0 + (g - 1.0) * depth;
            }
        }
        for c in 0..2u64 { e.snd.samples[(i * 2 + c) as usize] = x[(c) as usize] * gn[(0) as usize] + x[(2 + c) as usize] * gn[(1) as usize] + x[(4 + c) as usize] * gn[(2) as usize] };
    }
}


pub(crate) fn c01(x: f32) -> f32 { (x).clamp(0.0f32, 1.0f32) }

#[inline]
pub(crate) fn ss(a: f32, b: f32, x: f32) -> f32 {
    let mut u = c01((x - a) / (b - a));
    u * u * (3.0 - 2.0 * u)
}

/// A moving high pass over the note, from `f0` to `f1` Hz.
pub(crate) fn lift(e: &mut Eng, f0: f32, f1: f32) {
    let mut a = Svf { ..Default::default() };
    let mut b = Svf { ..Default::default() };
    let mut g: f32 = 0.1;
    let mut n = e.snd.frames();
    for i in 0..n {
        let mut hz = f0 * (f1 / f0).powf(i as f32 / n as f32);
        if i % 32 == 0 { g = svg(hz) };
        a.tick(e.snd.samples[(i * 2) as usize], g, 1.1);
        b.tick(e.snd.samples[(i * 2 + 1) as usize], g, 1.1);
        e.snd.samples[(i * 2) as usize] = a.hp;
        e.snd.samples[(i * 2 + 1) as usize] = b.hp;
    }
}


// Both voices already carry the trigger gain. Keep the original note length and traces.
// Fade a longer secondary release so fast repetitions never end on a hard cut.
pub(crate) fn layer(mut dry: Sound, wet: Sound, body: f32, color: f32) -> Sound {
    let mut n = (dry.frames()).min(wet.frames());
    for i in 0..dry.frames() {
        let mut fade = (1.0f32).min((n - (n).min(i)) as f32 / (SR * 0.018));
        for c in 0..2u64 {
            let mut j = i * 2 + c;
            dry.samples[(j) as usize] *= body;
            if i < n { dry.samples[(j) as usize] += wet.samples[(j) as usize] * color * fade };
        }
    }
    dry
}




