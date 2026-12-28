#![allow(unused_mut, unused_variables, unused_assignments, dead_code, non_snake_case, unused_parens, unused_imports)]
use retake_engine::{Rng, Sound, Trigger};

fn vec_filled<T: Clone>(n: u64, v: T) -> Vec<T> {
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




/// Loudness of the lane: a note at 0 dB plays at this factor.
pub(crate) const KICK_GAIN: f32 = 0.36;

/// The big kick: sub thump, chest punch, beater click.
pub fn kick(t: Trigger) -> Sound {
    let mut e = start(t.clone(), 0.55, KICK_GAIN);
    bigkick(&mut e, 0.0, 1.0);
    finish(e)
}


/// The soft kick of the intro.
pub fn kick_soft(t: Trigger) -> Sound {
    let mut e = start(t.clone(), 0.6, KICK_GAIN);
    drum(&mut e, Kick { f: 48.0, ad: 0.14, drive: 1.2, g: 0.6, ..Default::default() }, 0.0, 1.0);
    finish(e)
}


/// The big kick behind a high pass. The note's pitch is the filter frequency.
pub fn kick_far(t: Trigger) -> Sound {
    let mut e = start(t.clone(), 0.55, KICK_GAIN);
    bigkick(&mut e, 0.0, 1.0);
    let mut hz = t.frequency(1000.0) as f32;
    lift(&mut e, hz, hz * 0.85);
    finish(e)
}


/// `f` settles from `f * up`; `drive` above 4 turns it into a hardcore kick.
#[derive(Clone, Copy, Debug)]
pub struct Kick {
    pub f: f32,
    pub up: f32,
    pub pd: f32,
    pub ad: f32,
    pub hold: f32,
    pub drive: f32,
    pub click: f32,
    pub g: f32,
    pub rv: f32,
    pub len: f32,
}
impl Default for Kick {
    fn default() -> Self {
        Self {
            f: 48.0,
            up: 5.0,
            pd: 0.028,
            ad: 0.22,
            hold: 0.0,
            drive: 1.4,
            click: 0.3,
            g: 0.9,
            rv: 0.0,
            len: 0.6,
        }
    }
}


pub(crate) fn drum(e: &mut Eng, k: Kick, t: f32, vel: f32) {
    let mut i0 = at(t);
    let mut n = at(k.len);
    let mut p: f32 = 0.0;
    let mut s = Svf { ..Default::default() };
    let mut mid = Svf { ..Default::default() };
    let mut gc = svg(2500.0);
    let mut gm = svg(1100.0);
    let mut nrm = 1.0 / sat(k.drive);
    for i in 0..n {
        let mut x = i as f32 / SR;
        let mut f = k.f * (1.0 + (k.up - 1.0) * (-x / k.pd).exp() + k.up * 1.6 * (-x / 0.004f32).exp());
        p = wrap1(p + f / SR);
        let mut a = if x < k.hold { 1.0 } else { (-(x - k.hold) / k.ad).exp() };
        { let vel = e.vel; show(e, "level", "", i0 + i, a * vel * vel) };
        show(e, "drop", "Hz", i0 + i, f);
        let mut y = (TAU * p).sin();
        if k.drive > 4.0 {
            // Boost the mids between two clippers, which is where the bark comes from.
            y = sat(y * k.drive * 0.5 * a);
            mid.tick(y, gm, 0.9);
            y = sat((y + mid.bp * 1.7) * 1.8);
        } else {
            y = sat(y * k.drive * a) * nrm;
        }
        s.tick(rnd(&mut e.seed), gc, 0.8);
        y += s.bp * k.click * (-x / 0.0035f32).exp();
        let mut on = if i < 24 { i as f32 / 24.0 } else if n - i < 480 { (n - i) as f32 / 480.0 } else { 1.0 };
        y *= k.g * vel * on;
        e.put(i0 + i, y, y)
    }
}


/// Sub thump, chest punch, beater click.
pub(crate) fn bigkick(e: &mut Eng, t: f32, vel: f32) {
    drum(e, Kick { f: 47.0, up: 6.5, pd: 0.022, ad: 0.15, hold: 0.03, drive: 1.5, click: 0.55, g: 0.92, len: 0.55, ..Default::default() }, t, vel);
    tone(e, Patch { wave: 0, glide: 26.0, gt: 0.014, d: 0.035, s: 0.0, a: 0.0004, g: 0.30, ..Default::default() }, t, 44.0, 0.09, vel);
    // A pitched beater cuts through the sub, then dies before the drum settles.
    tone(e, Patch { wave: 4, ratio: 2.37, index: 1.8, fd: 0.006, glide: 12.0, gt: 0.008, cut: 2400.0, d: 0.021, s: 0.0, a: 0.0006, g: 0.24, ..Default::default() }, t, 54.0, 0.065, vel);
    tone(e, Patch { wave: 5, ftype: 2, cut: 4600.0, d: 0.005, s: 0.0, a: 0.0002, g: 0.29, ..Default::default() }, t, 60.0, 0.03, vel);
}




/// Loudness of the lane: a note at 0 dB plays at this factor.
pub(crate) const SNARE_GAIN: f32 = 0.36;

/// The big snare of five layers.
pub fn snare(t: Trigger) -> Sound {
    let mut e = start(t.clone(), 0.55, SNARE_GAIN);
    bigsnare(&mut e, 0.0, 1.0);
    snap(&mut e, 0.41);
    finish(e)
}


/// The garage snare: short, high, dry, with a clap.
pub fn crack(t: Trigger) -> Sound {
    let mut e = start(t.clone(), 0.4, SNARE_GAIN);
    crack_hit(&mut e, 0.0, 1.0);
    snap(&mut e, 0.34);
    let mut shell = crate::drumx::snare(t.clone(), crate::drumx::snare_tight_funk());
    layer(finish(e), shell, 0.84, 0.40)
}


/// The garage snare behind a high pass. The note's pitch is the filter frequency.
pub fn crack_far(t: Trigger) -> Sound {
    let mut e = start(t.clone(), 0.4, SNARE_GAIN);
    crack_hit(&mut e, 0.0, 1.0);
    let mut hz = t.frequency(1000.0) as f32;
    lift(&mut e, hz, hz * 0.85);
    finish(e)
}


/// The soft snare of the intro.
pub fn snare_soft(t: Trigger) -> Sound {
    let mut e = start(t.clone(), 0.4, SNARE_GAIN);
    hit(&mut e, Snare { f: 224.0, tone: 0.67, nd: 0.043, g: 0.38, bright: 3000.0, drive: 1.0, ..Default::default() }, 0.0, 1.0);
    finish(e)
}


/// The fast hits of the build. The note's pitch is the pitch of the body.
pub fn roll(t: Trigger) -> Sound {
    let mut e = start(t.clone(), 0.22, SNARE_GAIN);
    hit(&mut e, Snare { f: t.frequency(230.0) as f32, nd: 0.03, td: 0.03, g: 0.40, bright: 3800.0, ..Default::default() }, 0.0, 1.0);
    finish(e)
}


pub fn rim(t: Trigger) -> Sound {
    let mut e = start(t.clone(), 0.12, SNARE_GAIN);
    hit(&mut e, Snare { f: 430.0, td: 0.016, nd: 0.014, noise: 0.25, tone: 0.8, bright: 3800.0, g: 0.42, ..Default::default() }, 0.0, 1.0);
    finish(e)
}


/// The clap on its own, on top of the trap snare.
pub fn clap(t: Trigger) -> Sound {
    let mut e = start(t.clone(), 0.3, SNARE_GAIN);
    claps(&mut e, 0.0, 1.0, true);
    let mut hands = crate::drumx::clap(t.clone(), crate::drumx::clap_studio());
    layer(finish(e), hands, 0.55, 0.42)
}


pub fn tom(t: Trigger) -> Sound {
    let mut e = start(t.clone(), 0.4, SNARE_GAIN);
    drum(&mut e, Kick { f: t.frequency(110.0) as f32, up: 1.9, pd: 0.045, ad: 0.12, drive: 1.3, click: 0.35, g: 0.70, len: 0.4, ..Default::default() }, 0.0, 1.0);
    finish(e)
}


#[derive(Clone, Copy, Debug)]
pub struct Snare {
    pub f: f32,
    pub tone: f32,
    pub noise: f32,
    pub nd: f32,
    pub td: f32,
    pub bright: f32,
    pub drive: f32,
    pub g: f32,
    pub rv: f32,
    pub gate: f32,
}
impl Default for Snare {
    fn default() -> Self {
        Self {
            f: 185.0,
            tone: 0.5,
            noise: 0.6,
            nd: 0.11,
            td: 0.07,
            bright: 3200.0,
            drive: 1.2,
            g: 0.6,
            rv: 0.1,
            gate: 0.5,
        }
    }
}


pub(crate) fn hit(e: &mut Eng, k: Snare, t: f32, vel: f32) {
    let mut i0 = at(t);
    let mut n = at((k.gate).min(k.nd * 7.0f32));
    let mut p: f32 = 0.0;
    let mut ring: f32 = 0.0;
    let mut a = Svf { ..Default::default() };
    let mut b = Svf { ..Default::default() };
    let mut g = svg(k.bright);
    for i in 0..n {
        let mut x = i as f32 / SR;
        let mut f = k.f * (1.0 + 0.9 * (-x / 0.012f32).exp());
        p = wrap1(p + f / SR);
        // The shell mode must keep its own phase across each wrap of the head.
        ring = wrap1(ring + 1.83 * f / SR);
        let mut shell = 0.54 * (TAU * ring).sin() * (-x / 0.041f32).exp();
        let mut tone = ((TAU * p).sin() + shell) * (-x / k.td).exp() * k.tone;
        a.tick(rnd(&mut e.seed), g, 0.9);
        b.tick(rnd(&mut e.seed), g, 0.9);
        let mut en = (-x / k.nd).exp() * k.noise;
        { let vel = e.vel; show(e, "level", "", i0 + i, (en).max((-x / k.td).exp() * k.tone) * vel * vel) };
        show(e, "body pitch", "Hz", i0 + i, f);
        show(e, "noise", "", i0 + i, en);
        let mut on: f32 = if n - i < 300 { (n - i) as f32 / 300.0 } else { 1.0 };
        let mut l = sat((tone + (a.bp + a.hp * 0.7) * en) * k.drive) * k.g * vel * on;
        let mut r = sat((tone + (b.bp + b.hp * 0.7) * en) * k.drive) * k.g * vel * on;
        e.put(i0 + i, l, r)
    }
}


pub(crate) fn claps(e: &mut Eng, t: f32, vel: f32, draw: bool) {
    let mut i0 = at(t);
    let mut a = Svf { ..Default::default() };
    let mut b = Svf { ..Default::default() };
    let mut g = svg(1500.0);
    for i in 0..14000u64 {
        let mut x = i as f32 / SR;
        let mut en: f32 = if x < 0.030 { (-wrap1(x / 0.010f32) * 4.0f32).exp() } else { (-(x - 0.030f32) / 0.075f32).exp() };
        if draw { { let vel = e.vel; show(e, "level", "", i0 + i, en * vel * vel) } }
        a.tick(rnd(&mut e.seed), g, 0.75);
        b.tick(rnd(&mut e.seed), g, 0.75);
        let mut l = (a.bp + a.hp * 0.3) * en * vel * 0.62;
        let mut r = (b.bp + b.hp * 0.3) * en * vel * 0.62;
        e.put(i0 + i, l, r)
    }
}


// Accentuate the stick and first few cycles of the shell, then tuck the wires back.
pub(crate) fn snap(e: &mut Eng, amount: f32) {
    for i in 0..e.snd.frames() {
        let mut x = i as f32 / SR;
        let mut gain = 1.0 + amount * (1.0 - ss(0.008, 0.035, x)) - 0.14 * ss(0.042, 0.102, x);
        for c in 0..2u64 { e.snd.samples[(i * 2 + c) as usize] *= gain };
    }
}


/// Five layers: a 200 Hz body, a crack, a short wire tail, a clap, and a metal ring.
pub(crate) fn bigsnare(e: &mut Eng, t: f32, vel: f32) {
    hit(e, Snare { f: 196.0, tone: 1.16, td: 0.060, noise: 0.45, nd: 0.05, bright: 2600.0, drive: 1.2, g: 0.66, rv: 0.08, ..Default::default() }, t, vel);
    tone(e, Patch { wave: 5, ftype: 1, cut: 2150.0, q: 0.92, d: 0.026, s: 0.0, a: 0.0003, g: 0.50, rv: 0.20, ..Default::default() }, t, 60.0, 0.12, vel);
    tone(e, Patch { wave: 5, uni: 2, wide: 1.0, ftype: 2, cut: 3700.0, d: 0.061, s: 0.0, a: 0.0006, g: 0.46, rv: 0.40, ..Default::default() }, t, 60.0, 0.5, vel);
    claps(e, t + 0.004, vel * 0.68, false);
    for m in [83.3f32, 90.7, 97.2] { tone(e, Patch { wave: 0, d: 0.05, s: 0.0, a: 0.0004, g: 0.075, rv: 0.3, ..Default::default() }, t, m, 0.12, vel) }
}


/// Garage snare: short, high, dry.
pub(crate) fn crack_hit(e: &mut Eng, t: f32, vel: f32) {
    hit(e, Snare { f: 232.0, tone: 0.71, td: 0.042, nd: 0.043, noise: 0.7, bright: 3900.0, drive: 1.1, g: 0.58, rv: 0.10, ..Default::default() }, t, vel);
    claps(e, t + 0.006, vel * 0.5, false);
}




/// Loudness of the lane: a note at 0 dB plays at this factor.
pub(crate) const HATS_GAIN: f32 = 0.36;

/// A closed hat. Each hit has its own place between left and right.
pub fn hat(t: Trigger) -> Sound {
    let mut e = start(t.clone(), 0.1, HATS_GAIN);
    let mut pan = rnd(&mut e.seed) * 0.4;
    metal(&mut e, 0.0, 0.018, 1.0, pan);
    finish(e)
}


pub fn hat_open(t: Trigger) -> Sound {
    let mut e = start(t.clone(), 0.36, HATS_GAIN);
    metal(&mut e, 0.0, 0.072, 1.0, 0.18);
    finish(e)
}


/// A crash. It rings as long as the note.
pub fn crash(t: Trigger) -> Sound {
    let mut e = start(t.clone(), t.gate as f32, HATS_GAIN);
    metal(&mut e, 0.0, 0.78, 1.0, 0.0);
    finish(e)
}


pub(crate) const METAL: [f32; 6] = [205.3, 304.4, 369.6, 522.7, 540.0, 800.0];

/// Hats, rides and crashes: six inharmonic squares plus noise through a high pass.
pub(crate) fn metal(e: &mut Eng, t: f32, dec: f32, vel: f32, pan: f32) {
    let mut i0 = at(t);
    let mut n = (at(dec * 5.0)).min(e.snd.frames() - i0);
    let mut ph: [f32; 6] = [0.0; 6];
    let mut s = Svf { ..Default::default() };
    let mut s2 = Svf { ..Default::default() };
    // Tiny differences in strike position and damping, repeatable from the note seed.
    let mut spread = rnd(&mut e.seed);
    let mut tuning = 1.9 + 0.045 * spread;
    let mut decay = dec * (0.94 + 0.055 * rnd(&mut e.seed));
    for k in 0..6u64 { ph[(k) as usize] = rnd(&mut e.seed) * 0.5 + 0.5 };
    let mut stick = Svf { ..Default::default() };
    let mut edge = Svf { ..Default::default() };
    let mut rim = Svf { ..Default::default() };
    let mut gs = svg(3860.0 + spread * 360.0);
    let mut ge = svg(5890.0 + spread * 190.0);
    let mut grt = svg(6720.0 - spread * 220.0);
    let mut g = svg(7100.0 + spread * 370.0);
    let mut width: f32 = if dec > 0.1 { 0.36 } else if dec > 0.04 { 0.15 } else { 0.0 };
    let mut gl = ((pan + 1.0f32) * 0.785398f32).cos();
    let mut gr = ((pan + 1.0f32) * 0.785398f32).sin();
    for i in 0..n {
        let mut m: f32 = 0.0;
        for k in 0..6u64 {
            let mut dt = METAL[(k) as usize] * tuning / SR;
            ph[(k) as usize] = wrap1(ph[(k) as usize] + dt);
            m += pulse(ph[(k) as usize], dt, 0.5) * 0.18;
        }
        let mut x = i as f32 / SR;
        let mut noise = rnd(&mut e.seed);
        let mut tip = (-x / 0.0045f32).exp();
        stick.tick(noise, gs, 0.52);
        edge.tick(m + noise * 0.26, ge, 0.43);
        s.tick(m + noise * (0.51 + 0.16 * tip), g, 0.9);
        s2.tick(s.hp, g, 1.2);
        let mut amp = (-x / decay).exp() * vel;
        { let vel = e.vel; show(e, "level", "", i0 + i, amp * vel) };
        let mut ring = edge.bp * (0.12 + 0.13 * tip);
        let mut v = (s2.hp + stick.bp * tip * 0.45) * amp * 0.5;
        rim.tick(m - noise * 0.35, grt, 0.48);
        let mut side = width * rim.bp * 0.24;
        e.put(i0 + i, (v + (ring + side) * amp) * gl, (v + (ring - side) * amp) * gr)
    }
}





/// Loudness of the lane: a note at 0 dB plays at this factor.
pub(crate) const BASS_GAIN: f32 = 0.88;

/// MIDI number of the note.
pub(crate) fn midi(t: Trigger) -> f32 { hz_midi(t.frequency(43.65)) }

pub(crate) fn hz_midi(hz: f64) -> f32 { 69.0 + 12.0 * (hz as f32 / 440.0).log2() }


/// The rubbery garage bass: an FM organ with a soft knock at the front.
pub fn organ(t: Trigger) -> Sound {
    let mut dur = t.gate as f32;
    let mut e = start(t.clone(), dur + 0.09, BASS_GAIN);
    let mut m = midi(t.clone());
    tone(&mut e, Patch { wave: 0, d: 0.25, s: 0.7, a: 0.003, r: 0.018, g: 0.50, draw: true, ..Default::default() }, 0.0, m, dur, 1.0);
    tone(&mut e, Patch { wave: 4, ratio: 2.0, index: 1.5, fd: 0.09, d: 0.16, s: 0.35, a: 0.002, r: 0.018, g: 0.34, cut: 2600.0, ..Default::default() }, 0.0, m + 12.0, dur, 1.0);
    tone(&mut e, Patch { wave: 4, ratio: 3.0, index: 1.0, fd: 0.02, d: 0.02, s: 0.0, a: 0.0005, r: 0.01, g: 0.22, ..Default::default() }, 0.0, m + 24.0, 0.05, 1.0);
    bands(&mut e, 0.45, false);
    let mut ladder = crate::moogx::play(t.clone(), crate::moogx::funky_worm_bass());
    layer(finish(e), ladder, 0.94, 1.24)
}


/// Phaser bass. The three differ in how fast the phaser moves: sweeps per beat.
pub fn sweep(t: Trigger) -> Sound { phaser(t, 0.55) }

pub fn sweep_slow(t: Trigger) -> Sound { phaser(t, 0.27) }

pub fn sweep_fast(t: Trigger) -> Sound { phaser(t, 1.5) }

pub(crate) fn phaser(t: Trigger, cyc: f32) -> Sound {
    play_bass(t, Bass { cyc, start: 0.5, lo: 90.0, hi: 7000.0, fb: 0.70, gate: 0.15, ..Default::default() })
}


/// Growls with 1.5, 2 and 3 wobbles per beat.
pub fn growl(t: Trigger) -> Sound { growls(t, 1.5) }

pub fn growl2(t: Trigger) -> Sound { growls(t, 2.0) }

pub fn growl3(t: Trigger) -> Sound { growls(t, 3.0) }

pub(crate) fn growls(t: Trigger, cyc: f32) -> Sound { play_bass(t, Bass { kind: 1, cyc, gate: 0.75, fb: 0.4, ..Default::default() }) }


/// A bass that says "yoi": the mouth opens once per note.
pub fn yoi(t: Trigger) -> Sound { play_bass(t, Bass { kind: 2, cyc: 0.5, gate: 0.0, fb: 0.4, ..Default::default() }) }


pub(crate) fn play_bass(t: Trigger, b: Bass) -> Sound {
    let mut dur = t.gate as f32;
    let mut e = start(t.clone(), dur, BASS_GAIN);
    let mut mine = b;
    mine.m = midi(t.clone());
    bass(&mut e, 0.0, dur, mine);
    bands(&mut e, 0.45, false);
    finish(e)
}


/// An 808. With `from`, it starts there and slides to `pitch` in the middle of the note.
pub fn eight(t: Trigger) -> Sound {
    let mut dur = t.gate as f32;
    let mut e = start(t.clone(), dur, BASS_GAIN);
    let mut to = midi(t.clone());
    slide808(&mut e, 0.0, dur, if t.from_hz > 0.0 { hz_midi(t.from_hz) } else { to }, to, dur * 0.54);
    bands(&mut e, 0.45, false);
    finish(e)
}


/// A centred fundamental under the octave, with a short third harmonic at the attack.
pub fn floor(t: Trigger) -> Sound {
    let mut dur = t.gate as f32;
    let mut e = start(t.clone(), dur + 0.1, BASS_GAIN);
    let mut m = midi(t.clone());
    tone(&mut e, Patch { wave: 0, a: 0.008, d: 0.5, s: 0.8, r: 0.02, g: 0.37, draw: true, ..Default::default() }, 0.0, m, dur, 1.0);
    tone(&mut e, Patch { wave: 0, a: 0.004, d: 0.33, s: 0.62, r: 0.02, g: 0.29, ..Default::default() }, 0.0, m + 12.0, dur, 1.0);
    tone(&mut e, Patch { wave: 0, a: 0.002, d: 0.085, s: 0.12, r: 0.02, g: 0.115, ..Default::default() }, 0.0, m + 19.02, dur, 1.0);
    bands(&mut e, 0.45, false);
    finish(e)
}


/// `cyc`: phaser sweeps per beat. `kind`: 0 phaser reese, 1 growl, 2 yoi, 3 screech.
#[derive(Clone, Copy, Debug)]
pub struct Bass {
    pub kind: u64,
    pub m: f32,
    pub cyc: f32,
    pub lo: f32,
    pub hi: f32,
    pub fb: f32,
    pub start: f32,
    pub gate: f32,
    pub bend: f32,
    pub g: f32,
    pub sub: f32,
}
impl Default for Bass {
    fn default() -> Self {
        Self {
            kind: 0,
            m: 29.0,
            cyc: 1.0,
            lo: 130.0,
            hi: 3600.0,
            fb: 0.62,
            start: 0.0,
            gate: 0.5,
            bend: 0.0,
            g: 1.0,
            sub: 1.0,
        }
    }
}


/// A swept all-pass phaser, twelve stages a side. Each side sweeps slightly out of step.
#[derive(Clone, Copy, Debug)]
pub struct Phaser {
    pub z: [f32; 12],
    pub last: f32,
}
impl Default for Phaser {
    fn default() -> Self {
        Self {
            z: [0.0; 12],
            last: 0.0,
        }
    }
}

impl Phaser {
    #[inline]
    pub(crate) fn tick(&mut self, x: f32, a: f32, fb: f32) -> f32 {
        let mut p = self;
    // Sum after the feedback joins, or the notches never reach zero.
    let mut d = x + sat(p.last * fb);
    let mut v = d;
    for k in 0..12u64 {
        let mut y = a * v + p.z[(k) as usize];
        p.z[(k) as usize] = v - a * y;
        v = y;
    }
    p.last = v;
    (d + v) * 0.42
}
}


pub(crate) fn bass(e: &mut Eng, t: f32, dur: f32, b: Bass) {
    let mut i0 = at(t);
    let mut n = at(dur);
    let mut ph: [f32; 7] = [0.0; 7];
    let mut rt: [f32; 7] = [1.0; 7];
    for k in 0..7u64 {
        ph[(k) as usize] = hash7(k);
        rt[(k) as usize] = ((k as f32 - 1.0) * 0.07 / 12.0).exp2();
    }
    let mut up: f32 = if b.kind == 3 { 36.0 } else { 12.0 };
    let mut f = mtof(b.m + up);
    let mut sp: f32 = 0.0;
    let mut fm: f32 = 0.0;
    let mut mouth: f32 = 0.0;
    let mut l = Phaser { ..Default::default() };
    let mut r = Phaser { ..Default::default() };
    let mut al: f32 = 0.0;
    let mut ar: f32 = 0.0;
    let mut v1 = Svf { ..Default::default() };
    let mut v2 = Svf { ..Default::default() };
    let mut v1r = Svf { ..Default::default() };
    let mut v2r = Svf { ..Default::default() };
    let mut lpl = Svf { ..Default::default() };
    let mut lpr = Svf { ..Default::default() };
    let mut hpl = Svf { ..Default::default() };
    let mut hpr = Svf { ..Default::default() };
    let mut g1: f32 = 0.1;
    let mut g2: f32 = 0.1;
    let mut gc: f32 = 0.1;
    let mut ghp = svg(105.0);
    let mut w: f32 = 0.0;
    let mut u: f32 = 0.0;
    let mut kl = Clip { ..Default::default() };
    let mut kr = Clip { ..Default::default() };
    let mut dt = f / SR;
    let mut sdt = mtof(b.m) / SR;
    for i in 0..n {
        let mut x = i as f32 / SR;
        if i % 16 == 0 {
            u = x / dur;
            let mut c = b.start + x / BEAT * b.cyc;
            w = 0.5 - 0.5 * (TAU * c).cos();
            let mut wr = 0.5 - 0.5 * (TAU * (c + 0.07f32)).cos();
            let mut tl = (3.14159265 * (b.lo * (b.hi / b.lo).powf(w)).min(12000.0f32) / SR).tan();
            let mut tr = (3.14159265 * (b.lo * (b.hi / b.lo).powf(wr)).min(12000.0f32) / SR).tan();
            al = (tl - 1.0) / (tl + 1.0);
            ar = (tr - 1.0) / (tr + 1.0);
            let mut bend = ((b.bend * u + 5.0 * (-x / 0.012f32).exp()) / 12.0).exp2();
            dt = f * bend / SR;
            sdt = mtof(b.m) * (12.0 * (-x / 0.010f32).exp() / 12.0).exp2() / SR;
            // Mouth: "oo" to "ee" and back for the yoi, along the wobble for the growl.
            mouth = if b.kind == 2 { (3.14159 * (u).powf(0.7f32)).sin() } else { w };
            let mut mo = mouth;
            g1 = svg(300.0 + 520.0 * mo);
            g2 = svg(720.0 + 1900.0 * mo);
            gc = svg(if b.kind == 0 { 2600.0 * (w * 1.7f32).exp2() } else if b.kind == 3 { 9000.0 } else { 420.0 * (mo * 4.4f32).exp2() });
        }
        let mut sl: f32 = 0.0;
        let mut sr: f32 = 0.0;
        for k in 0..3u64 {
            ph[(k) as usize] = wrap1(ph[(k) as usize] + dt * rt[(k) as usize]);
            let mut y = saw(ph[(k) as usize], dt);
            if k != 2 { sl += y };
            if k != 0 { sr += y };
        }
        let mut mid = (sl + sr) * 0.25;
        sl = sl * 0.22 + mid * 0.45;
        sr = sr * 0.22 + mid * 0.45;
        if b.kind == 1 || b.kind == 2 {
            // FM grit from an operator two octaves up, driven harder as the mouth opens.
            fm = wrap1(fm + dt * 0.5);
            // Let the upper partials bite on the opening of each vowel.
            let mut modulator = (TAU * fm * 4.0 + 0.82 * mouth * (TAU * fm * 3.0f32).sin()).sin();
            let mut q = (TAU * fm + (0.42f32 + 2.65f32 * mouth) * modulator).sin();
            sl = sl * 0.6 + q * 0.35;
            sr = sr * 0.6 + q * 0.35;
        }
        sl = l.tick(sl, al, b.fb);
        sr = r.tick(sr, ar, b.fb);
        lpl.tick(sl, gc, 0.8);
        lpr.tick(sr, gc, 0.8);
        sl = lpl.lp;
        sr = lpr.lp;
        if b.kind == 1 || b.kind == 2 {
            v1.tick(sl, g1, 0.30);
            v2.tick(sl, g2, 0.24);
            v1r.tick(sr, g1, 0.30);
            v2r.tick(sr, g2, 0.24);
            sl = sl * 0.40 + v1.bp * 0.34 + v2.bp * 0.30;
            sr = sr * 0.40 + v1r.bp * 0.34 + v2r.bp * 0.30;
        }
        // Clip the reese gently here: hard clipping would fill the notches back in.
        let mut dr: f32 = if b.kind == 0 { 0.6 } else { 1.0 };
        sl = kl.tick(sl * dr);
        sr = kr.tick(sr * dr);
        hpl.tick(sl, ghp, 1.4);
        hpr.tick(sr, ghp, 1.4);
        let mut am = 1.0 - b.gate + b.gate * w;
        let mut en = (1.0f32).min((x / 0.003f32).min((dur - x) / 0.010f32));
        show(e, "pitch", "Hz", i, sdt * SR);
        { let vel = e.vel; show(e, "level", "", i, am * en * vel) };
        show(e, "cutoff", "Hz", i, (gc).atan() * SR / 3.14159265);
        show(e, "wobble", "", i, w);
        sp = wrap1(sp + sdt);
        // One clean mono sine holds the floor while everything above it moves.
        let mut sub = (TAU * sp).sin() * 0.315 * b.sub * (0.78 + 0.22 * am);
        let mut o = en * b.g;
        e.put(i0 + i, (hpl.hp * am * 0.80 + sub) * o, (hpr.hp * am * 0.80 + sub) * o)
    }
}


pub(crate) fn hash7(k: u64) -> f32 { [0.0f32, 0.31, 0.72, 0.13, 0.55, 0.88, 0.42][(k) as usize] }


/// An 808 that slides. The clipped copy gives it a voice on phone speakers.
pub(crate) fn slide808(e: &mut Eng, t: f32, dur: f32, m: f32, to: f32, when: f32) {
    let mut i0 = at(t);
    let mut n = at(dur);
    let mut p: f32 = 0.0;
    let mut c = Clip { ..Default::default() };
    let mut h = Svf { ..Default::default() };
    let mut gh = svg(140.0);
    for i in 0..n {
        let mut x = i as f32 / SR;
        let mut travel = ss(when, when + 0.09, x);
        let mut f = mtof(m + (to - m) * travel + 12.0 * (-x / 0.014f32).exp());
        p = wrap1(p + f / SR);
        let mut y = (TAU * p).sin();
        // A second burst of harmonics follows the slide without bending the sub twice.
        let mut accent = 4.0 * travel * (1.0 - travel) * (1.0f32).min((to - m).abs() * 0.5f32);
        let mut bite = (-x / 0.12f32).exp() + accent;
        let mut drive = 2.4 + 2.6 * bite;
        let mut edge = (TAU * p * 3.0 + 1.6 * bite * (TAU * p * 2.0f32).sin()).sin();
        h.tick(c.tick(y * drive + edge * (0.28 + 0.64 * bite) + 0.18), gh, 1.4);
        show(e, "drive", "", i, drive);
        let mut en = (1.0f32).min((x / 0.003f32).min((dur - x) / 0.018f32)) * (-x / 1.3f32).exp();
        show(e, "pitch", "Hz", i, f);
        { let vel = e.vel; show(e, "level", "", i, en * vel) };
        let mut o = (y * 0.52 + h.hp * 0.42) * en;
        e.put(i0 + i, o, o)
    }
}




/// Loudness of the lane: a note at 0 dB plays at this factor.
pub(crate) const CHORDS_GAIN: f32 = 0.55;

pub(crate) fn notes_of(t: Trigger) -> Vec<f32> { t.hz.iter().copied().map(|hz| hz_midi(hz)).collect::<Vec<_>>() }


/// Draws the notes of the chord.
pub(crate) fn show_chord(e: &mut Eng, t: Trigger) {
    let mut n = e.snd.frames();
    for k in 0..t.hz.len() as u64 {
        for i in 0..n { e.snd.trace_note(k, "pitch", "Hz", i, t.hz[(k) as usize]) }
    }
}


/// A warm saw bed with a slower, brighter pulse layer above it.
pub fn pad(t: Trigger) -> Sound {
    let mut dur = t.gate as f32;
    let mut e = start(t.clone(), dur + 0.5, CHORDS_GAIN);
    for m in notes_of(t.clone()) {
        tone(&mut e, Patch { wave: 1, uni: 3, det: 0.12, wide: 1.0, cut: 820.0, lfo: 0.5 / BEAT, lfod: 0.48, a: 0.06, s: 1.0, r: 0.10, g: 0.13, ..Default::default() }, 0.0, m, dur, 1.0);
        tone(&mut e, Patch { wave: 2, pw: 0.32, uni: 2, det: 0.055, wide: 0.85, cut: 1650.0, env: -2.0, ed: 0.18, a: 0.17, s: 0.72, r: 0.10, g: 0.039, ..Default::default() }, 0.0, m + 12.0, dur, 1.0)
    }
    show_chord(&mut e, t.clone());
    for i in 0..e.snd.frames() {
        let mut x = i as f32 / SR;
        let mut amp = (x / 0.06f32).min(1.0f32) * (if x > dur { (-(x - dur) / 0.10f32).exp() } else { 1.0 });
        { let vel = e.vel; show(&mut e, "level", "", i, amp * vel) }
    }
    bands(&mut e, 0.45, true);
    let mut strings = crate::junox::play(t.clone(), crate::junox::warm_strings());
    let mut glass = crate::grainy::play(t.clone(), crate::grainy::Patch {
        env_attack: 0.21, env_release: 0.36, sub_level: 0.0, ..crate::grainy::glass_cathedral()
    });
    let mut bed = layer(finish(e), strings, 0.55, 0.39);
    layer(bed, glass, 1.0, 0.45)
}


/// Electric piano chord.
pub fn keys(t: Trigger) -> Sound {
    let mut dur = t.gate as f32;
    let mut e = start(t.clone(), dur + 0.3, CHORDS_GAIN);
    let mut notes = notes_of(t.clone());
    for k in 0..notes.len() as u64 {
        let mut pan = k as f32 * 0.35 - 0.55;
        tone(&mut e, Patch { wave: 4, ratio: 1.0, index: 1.1, fd: 0.25, d: 0.5, s: 0.35, a: 0.002, r: 0.06, g: 0.15, pan, ..Default::default() }, 0.0, notes[(k) as usize], dur, 1.0);
        // Harder strikes excite more of the tine. The pickup rings on after the click.
        let mut bite = e.vel * e.vel;
        tone(&mut e, Patch { wave: 4, ratio: 6.93, index: 0.4 + bite, fd: 0.034, d: 0.066, s: 0.0, a: 0.0007, r: 0.02, g: 0.052, cut: 5400.0, pan: -pan, ..Default::default() }, 0.0, notes[(k) as usize], 0.1, 1.0);
        tone(&mut e, Patch { wave: 0, d: 0.17, s: 0.08, a: 0.009, r: 0.048, g: 0.042, pan: -pan, ..Default::default() }, 0.0, notes[(k) as usize] + 12.07, dur, 1.0)
    }
    show_chord(&mut e, t.clone());
    for i in 0..e.snd.frames() {
        let mut x = i as f32 / SR;
        let mut amp = (0.35 + 0.65 * (-x / 0.5f32).exp()) * (if x > dur { (-(x - dur) / 0.06f32).exp() } else { 1.0 });
        { let vel = e.vel; show(&mut e, "level", "", i, amp * vel) };
        show(&mut e, "brightness", "", i, 1.1 * (-x / 0.25f32).exp())
    }
    bands(&mut e, 0.45, true);
    let mut piano = crate::dxxx::play(t.clone(), crate::dxxx::epiano1());
    let mut organ = crate::hammondx::play(t.clone(), crate::hammondx::funky_click_stabs());
    let mut tine = layer(finish(e), piano, 0.44, 0.61);
    layer(tine, organ, 1.0, 0.20)
}


/// Glass bell. Two close modes beat against each other while the higher ones die away.
pub fn bell(t: Trigger) -> Sound {
    let mut dur = t.gate as f32;
    let mut e = start(t.clone(), dur + 0.5, CHORDS_GAIN);
    let mut m = hz_midi(t.frequency(523.25));
    tone(&mut e, Patch { wave: 4, ratio: 2.71, index: 1.24, fd: 0.052, d: 0.46, s: 0.08, a: 0.001, r: 0.10, g: 0.34, draw: true, ..Default::default() }, 0.0, m, dur, 1.0);
    let mut ratios = [1.006f32, 2.01, 2.72, 4.13, 6.79];
    let mut decay = [0.39f32, 0.26, 0.18, 0.095, 0.038];
    let mut gains = [0.105f32, 0.104, 0.088, 0.062, 0.038];
    for k in 0..ratios.len() as u64 {
        let mut pitch = m + 12.0 * (ratios[(k) as usize]).log2();
        let mut pan: f32 = if k % 2 == 0 { -0.48 } else { 0.48 };
        tone(&mut e, Patch { wave: 0, a: 0.002, d: decay[(k) as usize], s: 0.0, r: 0.085, g: gains[(k) as usize], pan, ..Default::default() }, 0.0, pitch, dur, 1.0)
    }
    bands(&mut e, 0.45, true);
    let mut strike = crate::prophetx::play(t.clone(), crate::prophetx::Patch {
        amp_release: 0.22, ..crate::prophetx::poly_mod_bell()
    });
    layer(finish(e), strike, 0.84, 0.89)
}


/// Saw walls that breathe. `rate` is the swells per beat; the filter moves between two cutoffs.
pub fn swell(t: Trigger) -> Sound { wall(t, 1.5, 650.0, 10000.0, 0.80, 0.0, 0.0) }

pub fn swell_short(t: Trigger) -> Sound { wall(t, 0.75, 700.0, 10000.0, 0.80, 0.0, 0.0) }

pub fn swell_fast(t: Trigger) -> Sound { wall(t, 3.0, 600.0, 11600.0, 0.80, 0.0, 0.0) }

pub fn swell_even(t: Trigger) -> Sound { wall(t, 1.0, 700.0, 9000.0, 0.85, 0.0, 0.0) }

pub fn swell_soft(t: Trigger) -> Sound { wall(t, 0.25, 500.0, 1700.0, 0.40, 0.0, 0.0) }

pub fn swell_last(t: Trigger) -> Sound { wall(t, 0.12, 400.0, 2600.0, 0.55, 0.0, 0.0) }

/// The two walls of the build lose their floor before the drop.
pub fn build1(t: Trigger) -> Sound { wall(t, 0.25, 300.0, 2200.0, 0.55, 90.0, 460.0) }

pub fn build2(t: Trigger) -> Sound { wall(t, 0.5, 700.0, 6000.0, 0.60, 460.0, 1300.0) }


pub(crate) fn wall(t: Trigger, rate: f32, lo: f32, hi: f32, g: f32, cut0: f32, cut1: f32) -> Sound {
    let mut dur = t.gate as f32;
    let mut e = start(t.clone(), dur, CHORDS_GAIN);
    let mut notes = notes_of(t.clone());
    saws(&mut e, 0.0, dur, &notes, rate, lo, hi, g);
    show_chord(&mut e, t.clone());
    if cut0 > 0.0 { lift(&mut e, cut0, cut1) }
    bands(&mut e, 0.45, true);
    finish(e)
}


/// Noise that rises through the note.
pub fn riser(t: Trigger) -> Sound {
    let mut dur = t.gate as f32;
    let mut e = start(t.clone(), dur, CHORDS_GAIN);
    noise_sweep(&mut e, 0.0, dur, 500.0, 10000.0, 0.22, true);
    finish(e)
}


/// A wall of saws that breathes: level and filter follow one tempo-locked swell.
pub(crate) fn saws(e: &mut Eng, t: f32, dur: f32, notes: &[f32], rate: f32, lo: f32, hi: f32, g: f32) {
    let mut i0 = at(t);
    let mut n = at(dur);
    let mut v = notes.len() as u64 * 7;
    let mut ph: Vec<f32> = vec_filled::<f32>(v, 0.0);
    let mut dt: Vec<f32> = vec_filled::<f32>(v, 0.0);
    let mut gl: Vec<f32> = vec_filled::<f32>(v, 0.0);
    let mut gr: Vec<f32> = vec_filled::<f32>(v, 0.0);
    for k in 0..v {
        let mut u = (k % 7) as f32 / 3.0 - 1.0;
        ph[(k) as usize] = rnd(&mut e.seed) * 0.5 + 0.5;
        dt[(k) as usize] = mtof(notes[(k / 7) as usize] + u * 0.15) / SR;
        let mut pan = u * (if (k % 7) % 2 == 0 { 0.95 } else { -0.95 });
        // The middle saw of each note carries the pitch, dead centre.
        let mut a: f32 = if k % 7 == 3 { 1.3 } else { 0.75 };
        gl[(k) as usize] = a * ((pan + 1.0f32) * 0.785398f32).cos();
        gr[(k) as usize] = a * ((pan + 1.0f32) * 0.785398f32).sin();
    }
    let mut a = Svf { ..Default::default() };
    let mut b = Svf { ..Default::default() };
    let mut ha = Svf { ..Default::default() };
    let mut hb = Svf { ..Default::default() };
    let mut ca = Clip { ..Default::default() };
    let mut cb = Clip { ..Default::default() };
    let mut gh = svg(210.0);
    let mut gc: f32 = 0.1;
    let mut am: f32 = 0.0;
    let mut w: f32 = 0.0;
    let mut nr = g / (v as f32).sqrt();
    for i in 0..n {
        let mut x = i as f32 / SR;
        if i % 16 == 0 {
            w = 0.5 - 0.5 * (TAU * (x / BEAT * rate + 0.18f32)).cos();
            let mut top = (hi).min(8200.0f32);
            gc = svg(lo * (top / lo).powf(w));
            am = 0.22 + 0.78 * w;
        }
        let mut l: f32 = 0.0;
        let mut r: f32 = 0.0;
        for k in 0..v {
            let mut q = ph[(k) as usize] + dt[(k) as usize];
            if q >= 1.0 { q -= 1.0 };
            ph[(k) as usize] = q;
            // Keep the centre solid. The two outside voices bloom an octave up.
            let mut y = saw(q, dt[(k) as usize]);
            if k % 7 == 0 || k % 7 == 6 {
                let mut shimmer = 0.36 * w * w;
                y = y * (1.0 - shimmer) + saw(wrap1(q * 2.0), dt[(k) as usize] * 2.0) * shimmer;
            }
            l += y * gl[(k) as usize];
            r += y * gr[(k) as usize];
        }
        a.tick(l * nr, gc, 0.9);
        b.tick(r * nr, gc, 0.9);
        ha.tick(ca.tick(a.lp * 1.3), gh, 1.4);
        hb.tick(cb.tick(b.lp * 1.3), gh, 1.4);
        let mut en = am * (1.0f32).min((x / 0.004f32).min((dur - x) / 0.025f32));
        { let vel = e.vel; show(e, "level", "", i, en * vel) };
        show(e, "cutoff", "Hz", i, (gc).atan() * SR / 3.14159265);
        show(e, "swell", "", i, w);
        e.put(i0 + i, ha.hp * en, hb.hp * en)
    }
}

/// Filtered noise that rises (or falls) between two cutoffs.
pub(crate) fn noise_sweep(e: &mut Eng, t: f32, dur: f32, f0: f32, f1: f32, g: f32, up: bool) {
    let mut i0 = at(t);
    let mut n = at(dur);
    let mut a = Svf { ..Default::default() };
    let mut b = Svf { ..Default::default() };
    let mut c: f32 = 0.1;
    for i in 0..n {
        let mut u = i as f32 / n as f32;
        if i % 32 == 0 { c = svg(f0 * (f1 / f0).powf(u)) };
        a.tick(rnd(&mut e.seed), c, 0.5);
        b.tick(rnd(&mut e.seed), c, 0.5);
        let mut en = if up { u * u } else { (1.0 - u) * (1.0 - u) };
        { let vel = e.vel; show(e, "level", "", i, en * vel) };
        show(e, "cutoff", "Hz", i, (c).atan() * SR / 3.14159265);
        e.put(i0 + i, a.bp * en * g, b.bp * en * g)
    }
}




/// Loudness of the lane: a note at 0 dB plays at this factor.
pub(crate) const VOICE_GAIN: f32 = 1.05;

/// Loudness of breath and friction in the consonants. Higher is clearer and sharper.
pub(crate) const CONSONANT: f32 = 0.7;

// A sound is a word and a style, such as `go` or `go_chop`. The words are: all, we, know, is,
// how, low, can, go. The note starts with the consonant; the vowel comes up to 0.12 s later.

/// A single centred voice leaves space for the consonants in the opening phrase.
pub fn close(t: Trigger) -> Sound {
    let mut e = start(t.clone(), t.gate as f32 + 0.12, VOICE_GAIN);
    sing(&mut e, sung(t.clone()), Take { g: 0.76, breath: 0.045, shift: 1.055, dirt: 0.49, vib: 0.16, from: slide_from(t.clone()), draw: true, ..Default::default() });
    finish(e)
}


/// The singer: one take in the middle, two quieter ones at the sides.
pub fn lead(t: Trigger) -> Sound {
    let mut e = start(t.clone(), t.gate as f32 + 0.15, VOICE_GAIN);
    let mut s = sung(t.clone());
    sing(&mut e, s.clone(), Take { g: 0.55, breath: 0.085, dirt: 0.47, shift: 1.055, from: slide_from(t.clone()), draw: true, ..Default::default() });
    sing(&mut e, s.clone(), Take { g: 0.13, breath: 0.095, shift: 1.11, tune: 0.07, late: 0.014, pan: -0.9, from: slide_from(t.clone()), ..Default::default() });
    sing(&mut e, s.clone(), Take { g: 0.13, breath: 0.095, shift: 1.01, tune: -0.07, late: 0.021, pan: 0.9, from: slide_from(t.clone()), ..Default::default() });
    // The choir enters after the consonant. Match the first vowel of each word.
    let mut vowel = if t.sound == "we" || t.sound == "is" { "i".to_string() } else if t.sound == "how" || t.sound == "can" { "a".to_string() } else { "o".to_string() };
    let mut onset: f32 = 0.0;
    for seg in s {
        if seg.ph == AO || seg.ph == IY || seg.ph == IH || seg.ph == AA || seg.ph == AE || seg.ph == OA {
            onset = seg.t;
            break;
        }
    }
    let mut note = Trigger { vowel, gate: t.gate - onset as f64, ..t.clone() };
    let mut choir = crate::choirx::play(note.clone(), crate::choirx::Patch {
        attack: 0.115, release: 0.080, breath: 0.015, whisper: 0.0, softness: 0.58,
        vibrato_depth: 0.24, vowel_morph: 0.04, ..crate::choirx::cathedral_satb_aah()
    });
    let mut offset = at(onset);
    let mut dry = finish(e);
    for i in 0..(choir.frames()).min(dry.frames() - offset) {
        let mut weight = ss(0.0, 0.04, i as f32 / SR);
        for c in 0..2u64 {
            let mut j = (offset + i) * 2 + c;
            dry.samples[(j) as usize] = dry.samples[(j) as usize] * (1.0 - 0.09 * weight) + choir.samples[(i * 2 + c) as usize] * 0.27;
        }
    }
    dry
}


/// A second voice under or over the lead.
pub fn harm(t: Trigger) -> Sound {
    let mut e = start(t.clone(), t.gate as f32 + 0.15, VOICE_GAIN);
    sing(&mut e, sung(t.clone()), Take { g: 0.20, shift: 1.06, pan: 0.5, late: 0.010, from: slide_from(t.clone()), draw: true, ..Default::default() });
    finish(e)
}


/// Garage chops: hard-tuned, small mouth, sung an instant and cut.
pub fn chop(t: Trigger) -> Sound {
    let mut e = start(t.clone(), t.gate as f32 + 0.12, VOICE_GAIN);
    chops(&mut e, t);
    finish(e)
}

pub(crate) fn chops(e: &mut Eng, t: Trigger) {
    let mut s = sung(t.clone());
    sing(e, s.clone(), Take { g: 0.55, shift: 1.20, robot: 1.0, draw: true, ..Default::default() });
    sing(e, s.clone(), Take { g: 0.165, shift: 1.14, tune: -12.0, robot: 1.0, ..Default::default() });
}


/// A chop that you can understand: hard-tuned, with a natural mouth, less dirt and no octave below.
pub fn clear(t: Trigger) -> Sound {
    let mut e = start(t.clone(), t.gate as f32 + 0.12, VOICE_GAIN);
    sing(&mut e, sung(t.clone()), Take { g: 0.60, shift: 1.08, robot: 1.0, dirt: 0.35, breath: 0.03, draw: true, ..Default::default() });
    finish(e)
}


/// A chop on a tape machine that stops: it slows down to nothing.
pub fn stop(t: Trigger) -> Sound {
    let mut e = start(t.clone(), t.gate as f32 + 0.12, VOICE_GAIN);
    chops(&mut e, t);
    let mut src = e.snd.samples.clone();
    let mut n = e.snd.frames();
    for i in 0..n {
        let mut u = i as f32 / n as f32;
        let mut x = n as f32 * 0.8 * (u - 0.5 * u * u);
        let mut k = x as u64;
        let mut fr = x - k as f32;
        for c in 0..2u64 { e.snd.samples[(i * 2 + c) as usize] = (src[(k * 2 + c) as usize] * (1.0 - fr) + src[(k * 2 + 2 + c) as usize] * fr) * (1.0 - u * u * u) };
    }
    finish(e)
}


/// The low robot.
pub fn monster(t: Trigger) -> Sound {
    let mut e = start(t.clone(), t.gate as f32 + 0.12, VOICE_GAIN);
    let mut s = sung(t.clone());
    sing(&mut e, s.clone(), Take { g: 0.75, growl: 0.34, shift: 0.88, robot: 1.0, dirt: 1.0, breath: 0.08, draw: true, ..Default::default() });
    sing(&mut e, s.clone(), Take { g: 0.30, shift: 0.80, tune: -12.0, robot: 1.0, dirt: 0.8, ..Default::default() });
    finish(e)
}


/// The trap flow: dry and close, with an octave below.
pub fn flow(t: Trigger) -> Sound {
    let mut e = start(t.clone(), t.gate as f32 + 0.12, VOICE_GAIN);
    let mut s = sung(t.clone());
    sing(&mut e, s.clone(), Take { g: 0.62, shift: 1.02, vib: 0.0, breath: 0.09, draw: true, ..Default::default() });
    sing(&mut e, s.clone(), Take { g: 0.24, shift: 0.92, tune: -12.0, vib: 0.0, ..Default::default() });
    finish(e)
}


/// The lead backwards. It grows into the word that follows.
pub fn reverse(t: Trigger) -> Sound {
    let mut e = start(t.clone(), t.gate as f32, VOICE_GAIN);
    sing(&mut e, sung(t.clone()), Take { g: 0.40, shift: 1.12, draw: true, ..Default::default() });
    let mut src = e.snd.samples.clone();
    let mut n = e.snd.frames();
    for i in 0..n {
        let mut u = i as f32 / n as f32;
        for c in 0..2u64 { e.snd.samples[(i * 2 + c) as usize] = src[((n - 1 - i) * 2 + c) as usize] * u * u };
    }
    finish(e)
}


pub(crate) fn slide_from(t: Trigger) -> f32 { if t.from_hz > 0.0 { hz_midi(t.from_hz) } else { 0.0 } }


/// The phonemes of the word in the name of the sound, at the pitch of the note.
pub(crate) fn sung(t: Trigger) -> Vec<Seg> {
    let mut s: Vec<Seg> = Vec::new();
    let mut m = hz_midi(t.frequency(261.63));
    let mut w = t.sound.split('_').next().unwrap_or("").to_string();
    let mut d = t.gate as f32;
    if w == "all" { word(&mut s, d, m, &[], &[AO], &[L]) }
    else if w == "we" { word(&mut s, d, m, &[WW], &[IY], &[]) }
    else if w == "know" { word(&mut s, d, m, &[N], &[OA, OB], &[]) }
    else if w == "is" { word(&mut s, d, m, &[], &[IH], &[Z]) }
    else if w == "how" { word(&mut s, d, m, &[HH], &[AA, UH], &[]) }
    else if w == "low" { word(&mut s, d, m, &[L], &[OA, OB], &[]) }
    else if w == "can" { word(&mut s, d, m, &[KC, KR], &[AE], &[N]) }
    else { word(&mut s, d, m, &[GC, GR], &[OA, OB], &[]) }
    s
}


/// Formants in Hz, then levels of voicing, breath and friction, and the friction's pitch.
#[derive(Clone, Copy, Debug)]
pub struct Phone {
    pub f1: f32,
    pub f2: f32,
    pub f3: f32,
    pub av: f32,
    pub ah: f32,
    pub af: f32,
    pub ff: f32,
    pub len: f32,
    pub b1: f32,
}
impl Default for Phone {
    fn default() -> Self {
        Self {
            f1: 0.0,
            f2: 0.0,
            f3: 0.0,
            av: 1.0,
            ah: 0.0,
            af: 0.0,
            ff: 4000.0,
            len: 0.07,
            b1: 70.0,
        }
    }
}


pub const AO: u64 = 0;
pub const L: u64 = 1;
pub const WW: u64 = 2;
pub const IY: u64 = 3;
pub const N: u64 = 4;
pub const OA: u64 = 5;
pub const OB: u64 = 6;
pub const IH: u64 = 7;
pub const Z: u64 = 8;
pub const HH: u64 = 9;
pub const AA: u64 = 10;
pub const UH: u64 = 11;
pub const KC: u64 = 12;
pub const KR: u64 = 13;
pub const AE: u64 = 14;
pub const GC: u64 = 15;
pub const GR: u64 = 16;
pub const REST: u64 = 17;

pub(crate) const PH: [Phone; 18] = [
    Phone { f1: 590.0, f2: 880.0, f3: 2540.0, av: 1.0, ah: 0.0, af: 0.0, ff: 4000.0, len: 0.07, b1: 70.0 },
    Phone { f1: 375.0, f2: 1280.0, f3: 2690.0, av: 0.40, len: 0.083, ah: 0.0, af: 0.0, ff: 4000.0, b1: 70.0 },
    Phone { f1: 290.0, f2: 640.0, f3: 2250.0, av: 0.52, len: 0.070, ah: 0.0, af: 0.0, ff: 4000.0, b1: 70.0 },
    Phone { f1: 300.0, f2: 2350.0, f3: 3000.0, av: 1.0, ah: 0.0, af: 0.0, ff: 4000.0, len: 0.07, b1: 70.0 },
    Phone { f1: 260.0, f2: 1500.0, f3: 2600.0, av: 0.49, len: 0.078, b1: 160.0, ah: 0.0, af: 0.0, ff: 4000.0 },
    Phone { f1: 585.0, f2: 985.0, f3: 2500.0, av: 1.0, ah: 0.0, af: 0.0, ff: 4000.0, len: 0.07, b1: 70.0 },
    Phone { f1: 325.0, f2: 700.0, f3: 2400.0, av: 0.9, ah: 0.0, af: 0.0, ff: 4000.0, len: 0.07, b1: 70.0 },
    Phone { f1: 410.0, f2: 2050.0, f3: 2650.0, av: 1.0, ah: 0.0, af: 0.0, ff: 4000.0, len: 0.07, b1: 70.0 },
    Phone { f1: 280.0, f2: 1700.0, f3: 2600.0, av: 0.5, af: 0.085, ff: 4950.0, len: 0.070, ah: 0.0, b1: 70.0 },
    Phone { f1: 700.0, f2: 1250.0, f3: 2550.0, av: 0.0, ah: 0.46, len: 0.068, b1: 220.0, af: 0.0, ff: 4000.0 },
    Phone { f1: 790.0, f2: 1300.0, f3: 2550.0, av: 1.0, ah: 0.0, af: 0.0, ff: 4000.0, len: 0.07, b1: 70.0 },
    Phone { f1: 430.0, f2: 880.0, f3: 2400.0, av: 0.9, ah: 0.0, af: 0.0, ff: 4000.0, len: 0.07, b1: 70.0 },
    Phone { f1: 300.0, f2: 1900.0, f3: 2500.0, av: 0.0, len: 0.032, ah: 0.0, af: 0.0, ff: 4000.0, b1: 70.0 },
    Phone { f1: 500.0, f2: 1850.0, f3: 2500.0, av: 0.0, ah: 0.43, af: 0.48, ff: 2100.0, len: 0.041, b1: 70.0 },
    Phone { f1: 740.0, f2: 1680.0, f3: 2550.0, av: 1.0, ah: 0.0, af: 0.0, ff: 4000.0, len: 0.07, b1: 70.0 },
    Phone { f1: 230.0, f2: 1250.0, f3: 2300.0, av: 0.12, len: 0.024, b1: 150.0, ah: 0.0, af: 0.0, ff: 4000.0 },
    Phone { f1: 350.0, f2: 1740.0, f3: 2240.0, av: 0.46, ah: 0.18, af: 0.55, ff: 1610.0, len: 0.022, b1: 70.0 },
    Phone { f1: 400.0, f2: 1100.0, f3: 2500.0, av: 0.0, len: 0.05, ah: 0.0, af: 0.0, ff: 4000.0, b1: 70.0 }
];

#[derive(Clone, Copy, Debug)]
pub struct Seg {
    pub t: f32,
    pub ph: u64,
    pub m: f32,
}
impl Default for Seg {
    fn default() -> Self {
        Self {
            t: 0.0,
            ph: 0,
            m: 0.0,
        }
    }
}


/// Adds one word of `len` seconds, consonants included.
pub(crate) fn word(s: &mut Vec<Seg>, len: f32, m: f32, on: &[u64], v: &[u64], coda: &[u64]) {
    // Reserve at least half the gate for the vowel, even in a rapid chop.
    let mut edges: f32 = 0.0;
    for p in on.iter().copied() { edges += PH[(p) as usize].len };
    for p in coda.iter().copied() { edges += PH[(p) as usize].len };
    let mut scale = (1.0f32).min(len * 0.48 / (edges).max(0.001f32));
    let mut x: f32 = 0.0;
    for p in on.iter().copied() {
        s.push(Seg { t: x, ph: p, m, ..Default::default() });
        x += PH[(p) as usize].len * scale;
    }
    let mut nucleus = len - edges * scale;
    s.push(Seg { t: x, ph: v[(0) as usize], m, ..Default::default() });
    x += nucleus;
    if v.len() as u64 > 1 {
        let mut glide = (0.26f32).min(nucleus * (if v[(0) as usize] == AA { 0.51f32 } else { 0.39f32 }));
        s.push(Seg { t: x - glide, ph: v[(1) as usize], m, ..Default::default() })
    }
    for p in coda.iter().copied() {
        s.push(Seg { t: x, ph: p, m, ..Default::default() });
        x += PH[(p) as usize].len * scale;
    }
    s.push(Seg { t: len, ph: REST, m, ..Default::default() });
}


#[derive(Clone, Copy, Debug)]
pub struct Take {
    pub shift: f32,
    pub tune: f32,
    pub late: f32,
    pub pan: f32,
    pub g: f32,
    pub breath: f32,
    pub from: f32,
    pub draw: bool,
    pub dirt: f32,
    pub vib: f32,
    pub robot: f32,
    pub growl: f32,
}
impl Default for Take {
    fn default() -> Self {
        Self {
            shift: 1.0,
            tune: 0.0,
            late: 0.0,
            pan: 0.0,
            g: 0.5,
            breath: 0.05,
            from: 0.0,
            draw: false,
            dirt: 0.55,
            vib: 0.25,
            robot: 0.0,
            growl: 0.0,
        }
    }
}


// A parallel tract keeps the upper vowels audible when a harmonic lines up with F1.
#[derive(Clone, Copy, Debug)]
pub struct Mode {
    pub filter: Svf,
    pub g: f32,
    pub damping: f32,
    pub gain: f32,
}
impl Default for Mode {
    fn default() -> Self {
        Self {
            filter: Svf::default(),
            g: 0.1,
            damping: 0.2,
            gain: 0.0,
        }
    }
}

impl Mode {
    pub(crate) fn set(&mut self, hz: f32, width: f32, weight: f32) {
        let mut r = self;
    r.g = svg(hz);
    r.damping = width / hz;
    r.gain = weight * r.damping;
}
}

impl Mode {
    #[inline]
    pub(crate) fn tick(&mut self, source: f32) -> f32 {
        let mut r = self;
    r.filter.tick(source, r.g, r.damping);
    r.filter.bp * r.gain
}
}


// Derivative of a smooth opening followed by a much quicker return to closure.
pub(crate) fn pulse_flow(p: f32, open: f32, close: f32) -> f32 {
    if p < open { return 0.42 * (0.5f32 * TAU * p / open).sin() }
    if p < open + close { return -0.42 * open / close * (0.5f32 * TAU * (p - open) / close).sin() }
    0.0
}


pub(crate) fn sing(e: &mut Eng, s: Vec<Seg>, k: Take) {
    if s.len() as u64 == 0 { return }
    let mut i0 = at(k.late);
    let mut n = at(s[(s.len() as u64 - 1) as usize].t + 0.12);
    let mut out: Vec<f32> = vec_filled::<f32>(n, 0.0);
    let mut r: [Mode; 5] = [Mode { ..Default::default() }; 5];
    let mut length = s[(s.len() as u64 - 1) as usize].t;
    let mut phase = rnd(&mut e.seed);
    let mut speed = 5.25 + 0.38 * rnd(&mut e.seed);
    let mut depth = 1.0 - k.robot;
    let mut open: f32 = 0.47;
    let mut close: f32 = 0.17;
    let mut pressure: f32 = 0.8;
    let mut nasal: f32 = if s[(0) as usize].ph == N { 1.0 } else { 0.0 };
    let mut tongue: f32 = if s[(0) as usize].ph == L || s[(0) as usize].ph == WW { 1.0 } else { 0.0 };
    let mut actual_f1: f32 = 400.0;
    // Let the main voice articulate the word once. Doubles carry mostly vowel.
    let mut articulation: f32 = if k.late > 0.0 || k.tune < -6.0 { 0.19 } else { 1.0 };
    let mut fr = Svf { ..Default::default() };
    let mut palate = Svf { ..Default::default() };
    let mut gp = svg(3350.0);
    let mut noise = Svf { ..Default::default() };
    let mut gn = svg(6200.0);
    let mut hp = Svf { ..Default::default() };
    let mut ghp = svg(86.0);
    let mut air = Svf { ..Default::default() };
    let mut throat = Svf { ..Default::default() };
    let mut hiss = Svf { ..Default::default() };
    let mut ghiss = svg(4700.0);
    let mut tilt: f32 = 0.2;
    // Breath follows the ends of words and stays below the voiced harmonics.
    let mut breath_filter = Svf { ..Default::default() };
    let mut breath_cut = svg(2400.0);
    let mut leak: f32 = 0.0;
    let mut gair = svg(3000.0);
    let mut gf: f32 = 0.1;
    let mut f1 = PH[(s[(0) as usize].ph) as usize].f1;
    let mut f2 = PH[(s[(0) as usize].ph) as usize].f2;
    let mut f3 = PH[(s[(0) as usize].ph) as usize].f3;
    let mut b1: f32 = 80.0;
    let mut av: f32 = 0.0;
    let mut ah: f32 = 0.0;
    let mut af: f32 = 0.0;
    // With a glide the note starts on the pitch before it and leans into its own.
    let mut m = if k.from > 0.0 { k.from } else { s[(0) as usize].m };
    let mut p: f32 = 0.0;
    let mut dt: f32 = 0.003;
    let mut j: u64 = 0;
    let mut since: f32 = 0.0;
    let mut wob: f32 = 0.0;
    let mut shim: f32 = 1.0;
    let mut cycle: f32 = 1.0;
    for i in 0..n {
        let mut x = i as f32 / SR;
        while j + 1 < s.len() as u64 && s[(j + 1) as usize].t <= x {
            if s[(j + 1) as usize].m != s[(j) as usize].m || s[(j) as usize].ph == REST { since = 0.0 };
            j += 1;
        }
        let mut ph = s[(j) as usize].ph;
        let mut q = PH[(ph) as usize];
        let mut age = x - s[(j) as usize].t;
        let mut span = if j + 1 < s.len() as u64 { s[(j + 1) as usize].t - s[(j) as usize].t } else { 0.05 };
        let mut u = age / (span).max(0.0001f32);
        let mut next = PH[(if j + 1 < s.len() as u64 { s[(j + 1) as usize].ph } else { REST }) as usize];
        // Open the mouth towards the next vowel before voicing it fully.
        let mut glide = ph == L || ph == WW || ph == N;
        let mut stop = ph == KR || ph == GR;
        let mut blend = if ph == WW { ss(0.15, 1.04, u) } else if glide { ss(0.62, 1.12, u) } else if ph == HH || stop { ss(0.16, 1.02, u) } else { 0.0 };
        if i % 16 == 0 {
            let mut slow = ph == OB || ph == UH;
            let mut tau = (span * 0.28f32).clamp(0.003f32, if slow { 0.066f32 } else { 0.019f32 });
            let mut c = 1.0 - (-16.0f32 / SR / tau).exp();
            f1 += (q.f1 + blend * (next.f1 - q.f1) - f1) * c;
            f2 += (q.f2 + blend * (next.f2 - q.f2) - f2) * c;
            f3 += (q.f3 + blend * (next.f3 - q.f3) - f3) * c;
            b1 += (q.b1 - b1) * c;
            nasal += ((if ph == N { 1.0 } else { 0.0 }) - nasal) * c;
            tongue += ((if ph == L || ph == WW { 1.0 } else { 0.0 }) - tongue) * c;
            // The centre and doubles have independent vibrato, approach and release.
            m += (s[(j) as usize].m - m) * (1.0 - (-16.0f32 / SR / (0.003f32 + depth * 0.029f32)).exp());
            since += 16.0 / SR;
            wob += (rnd(&mut e.seed) * 0.28 - wob) * 0.027;
            let mut wave = (TAU * speed * x + phase + 0.34 * (TAU * 1.7f32 * x).sin()).sin();
            let mut vb = k.vib * ss(0.13, 0.39, since) * wave;
            let mut release = 1.0 - ss(0.0, (0.125f32).min(length * 0.3f32), length - x);
            let mut scoop = (0.48 + 0.22 * phase) * (-x / 0.046f32).exp();
            dt = mtof(m + k.tune + depth * (vb + wob - scoop - 0.31 * release)) / SR;
            pressure = 0.84 + depth * (0.18 * ss(0.0, 0.14, x) + 0.045 * wave - 0.32 * release);
            let mut f0 = dt * SR;
            // Less high-frequency energy at the soft edges of a syllable.
            tilt = svg(1250.0 + 1520.0 * pressure + 850.0 * k.robot);
            leak = 0.10 + depth * (0.20 * release + 0.08 * (-x / 0.055f32).exp());
            actual_f1 = (f1 * k.shift).max(f0 * 1.015f32);
            let mut shade = 1.0 - 0.68 * nasal - 0.42 * tongue;
            r[(0) as usize].set(actual_f1, b1 + 0.32 * f0, 1.0);
            r[(1) as usize].set(f2 * k.shift, 145.0 + 0.35 * f0, 0.59 * shade);
            r[(2) as usize].set(f3 * k.shift, 190.0 + 0.32 * f0, 0.39 * shade);
            r[(3) as usize].set(3510.0 * k.shift, 360.0, 0.32 * shade);
            r[(4) as usize].set(4680.0 * k.shift, 540.0, 0.18 * shade);
            gf = svg(q.ff * (k.shift).sqrt() * (1.0 - 0.14 * blend));
        }
        if k.draw {
            show(e, "pressure", "", i, pressure);
            show(e, "pitch", "Hz", i, dt * SR);
            show(e, "level", "", i, (av).max((ah).max(af)) * k.g * 1.8 * { let vel = e.vel; vel.min(1.0f32) });
            show(e, "formant 1", "Hz", i, actual_f1);
            show(e, "formant 2", "Hz", i, f2 * k.shift)
        }
        // A brief release for stops, a breath into H, and a voiced, tapered Z.
        let mut jet: f32 = if stop {
            ss(0.0, 0.002, age) * (-age / 0.009f32).exp()
        } else if ph == Z {
            ss(0.0, 0.36, u) * (1.0 - ss(0.52, 1.0, u))
        } else { 0.0 };
        let mut puff = ss(0.0, if stop { 0.16 } else { 0.43 }, u) * (1.0 - ss(0.48, 1.0, u));
        let mut voiced = q.av + blend * (next.av - q.av) * (if ph == HH { 0.58 } else { 0.82 });
        av += (voiced - av) * 0.0026;
        ah += (q.ah * CONSONANT * puff * articulation - ah) * 0.006;
        af += (q.af * CONSONANT * jet * articulation - af) * 0.012;
        p += dt;
        if p >= 1.0 {
            p -= 1.0;
            // Alternating strong and weak pulses add a subharmonic to the monster voice.
            cycle = -cycle;
            shim = 1.0 + depth * rnd(&mut e.seed) * 0.014 + cycle * k.growl;
            open = 0.46 + 0.035 * (1.0 - pressure) + 0.002 * depth * rnd(&mut e.seed);
            close = 0.148 + 0.18 * (1.05 - pressure) + k.breath * 0.37;
        }
        let mut nz = rnd(&mut e.seed);
        let mut gl = pulse_flow(p, open, close);
        breath_filter.tick(nz, breath_cut, 1.4);
        let mut aspiration = k.breath * av * leak * (0.65 - 0.35 * (TAU * p).cos());
        if k.draw { show(e, "breath", "", i, (aspiration).max((ah).max(af))) }
        throat.tick(gl, tilt, 1.33);
        let mut src = throat.lp * av * shim * pressure + nz * ah * 0.52 + breath_filter.lp * aspiration;
        let mut body = r[(0) as usize].tick(src) - r[(1) as usize].tick(src) + r[(2) as usize].tick(src);
        let mut edge = r[(3) as usize].tick(src) - r[(4) as usize].tick(src);
        noise.tick(nz, gn, 1.45);
        fr.tick(noise.lp, gf, 0.85);
        palate.tick(noise.lp, gp, 0.98);
        // The nasal murmur keeps a voiced fundamental while the mouth closes.
        let mut hum = (TAU * p).sin() * av * (0.135 + 0.55 * nasal + 0.09 * tongue);
        // Turbulence at the lips bypasses the throat. G releases lower and earlier than K.
        hiss.tick(nz, ghiss, 1.12);
        let mut wind = hiss.bp * ah * 0.035;
        let mut friction = (fr.bp * 0.43 + palate.bp * 0.15) * af;
        hp.tick((body + edge) * (1.0 - 0.62 * nasal) + hum + friction + wind, ghp, 1.4);
        air.tick(hp.hp, gair, 1.0);
        out[(i) as usize] = hp.hp + air.bp * 0.12 + air.hp * 0.04;
    }
    // Set every take to the same level, then squeeze it.
    let mut sum: f32 = 0.0;
    let mut cnt: f32 = 1.0;
    for v in &out { if (v).abs() > 0.001 { sum += v * v; cnt += 1.0 } };
    let mut nrm = 0.30 / (sum / cnt + 0.0000001f32).sqrt();
    let mut gl = ((k.pan + 1.0f32) * 0.785398f32).cos();
    let mut gr = ((k.pan + 1.0f32) * 0.785398f32).sin();
    let mut env: f32 = 0.135;
    for i in 0..n {
        let mut v = out[(i) as usize] * nrm;
        env += ((v).abs() - env) * (if (v).abs() > env { 0.01 } else { 0.0004 });
        v *= 1.0 / (0.46 + 1.22 * env);
        v = sat(v * k.dirt) / (k.dirt).sqrt() * k.g;
        let mut time = i as f32 / SR;
        let mut taper = ss(0.0, 0.004, time) * (1.0 - ss(length * 0.82, length + 0.024, time) * 0.42 * depth);
        e.put(i0 + i, v * gl * taper, v * gr * taper)
    }
}

