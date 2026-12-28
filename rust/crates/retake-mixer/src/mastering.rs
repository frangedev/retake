//! Stereo finishing stage after the master inserts, before the safety limiter.

use crate::controls::Control;
use crate::dsp::{HalfbandDown, HalfbandUp, HighPass, Ramp, Tilt, SMOOTH_FRAMES};
use crate::live::Controls;
use crate::measure::db_to_gain;

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Clip8x {
    lu1: HalfbandUp,
    lu2: HalfbandUp,
    lu3: HalfbandUp,
    ru1: HalfbandUp,
    ru2: HalfbandUp,
    ru3: HalfbandUp,
    ld3: HalfbandDown,
    ld2: HalfbandDown,
    ld1: HalfbandDown,
    rd3: HalfbandDown,
    rd2: HalfbandDown,
    rd1: HalfbandDown,
    w: f64,
}

#[inline]
fn clip_gain64(peak: f64, amount: f64) -> f64 {
    let span = 0.5 * amount;
    let knee = 1.0 - span;
    if span == 0.0 || peak <= knee {
        return 1.0;
    }
    let arg: f64 = (peak - knee) / span;
    (knee + span * arg.tanh()) / peak
}

impl Clip8x {
    pub(crate) fn snap(&mut self, active: bool) {
        self.w = if active { 1.0 } else { 0.0 };
    }

    fn step(&mut self, xl_in: f32, xr_in: f32, amount_in: f32) -> (f32, f32, f32) {
        let amount = amount_in as f64;
        if amount <= 0.0 && self.w <= 0.0 {
            return (xl_in, xr_in, 1.0f32);
        }
        let step_w: f64 = 1.0 / SMOOTH_FRAMES as f64;
        if amount > 0.0 {
            self.w = (self.w + step_w).min(1.0);
        } else {
            self.w = (self.w - step_w).max(0.0);
            if self.w <= 0.0 {
                return (xl_in, xr_in, 1.0f32);
            }
        }
        let xl = xl_in as f64;
        let xr = xr_in as f64;

        let (lu0, lu1) = self.lu1.step(xl);
        let (lv0, lv1) = self.lu2.step(lu0);
        let (lv2, lv3) = self.lu2.step(lu1);
        let (la0, la1) = self.lu3.step(lv0);
        let (la2, la3) = self.lu3.step(lv1);
        let (la4, la5) = self.lu3.step(lv2);
        let (la6, la7) = self.lu3.step(lv3);

        let (ru0, ru1) = self.ru1.step(xr);
        let (rv0, rv1) = self.ru2.step(ru0);
        let (rv2, rv3) = self.ru2.step(ru1);
        let (ra0, ra1) = self.ru3.step(rv0);
        let (ra2, ra3) = self.ru3.step(rv1);
        let (ra4, ra5) = self.ru3.step(rv2);
        let (ra6, ra7) = self.ru3.step(rv3);

        let g0 = clip_gain64(la0.abs().max(ra0.abs()), amount);
        let g1 = clip_gain64(la1.abs().max(ra1.abs()), amount);
        let g2 = clip_gain64(la2.abs().max(ra2.abs()), amount);
        let g3 = clip_gain64(la3.abs().max(ra3.abs()), amount);
        let g4 = clip_gain64(la4.abs().max(ra4.abs()), amount);
        let g5 = clip_gain64(la5.abs().max(ra5.abs()), amount);
        let g6 = clip_gain64(la6.abs().max(ra6.abs()), amount);
        let g7 = clip_gain64(la7.abs().max(ra7.abs()), amount);

        let min_g = g0.min(g1).min(g2.min(g3)).min(g4.min(g5).min(g6.min(g7)));

        let ld0 = self.ld3.step(la0 * g0, la1 * g1);
        let ld1 = self.ld3.step(la2 * g2, la3 * g3);
        let ld2 = self.ld3.step(la4 * g4, la5 * g5);
        let ld3 = self.ld3.step(la6 * g6, la7 * g7);
        let le0 = self.ld2.step(ld0, ld1);
        let le1 = self.ld2.step(ld2, ld3);
        let yl = self.ld1.step(le0, le1);

        let rd0 = self.rd3.step(ra0 * g0, ra1 * g1);
        let rd1 = self.rd3.step(ra2 * g2, ra3 * g3);
        let rd2 = self.rd3.step(ra4 * g4, ra5 * g5);
        let rd3 = self.rd3.step(ra6 * g6, ra7 * g7);
        let re0 = self.rd2.step(rd0, rd1);
        let re1 = self.rd2.step(rd2, rd3);
        let yr = self.rd1.step(re0, re1);

        let ol = (xl + self.w * (yl - xl)) as f32;
        let or_s = (xr + self.w * (yr - xr)) as f32;
        let gr = (1.0 + self.w * (min_g - 1.0)) as f32;
        (ol, or_s, gr)
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Finishing {
    pub gr: f32,
    wet: Ramp,
    cut: HighPass,
    bass: HighPass,
    tilt: Tilt,
    cut_mix: Ramp,
    cut_hz: Ramp,
    bass_mix: Ramp,
    bass_hz: Ramp,
    width: Ramp,
    tone: Ramp,
    push: Ramp,
    clip: Ramp,
    trim: Ramp,
    clipper: Clip8x,
    tick: u64,
}

impl Default for Finishing {
    fn default() -> Self {
        Self {
            gr: 1.0,
            wet: Ramp::at(0.0),
            cut: HighPass::new(),
            bass: HighPass::new(),
            tilt: Tilt::new(),
            cut_mix: Ramp::at(0.0),
            cut_hz: Ramp::at(20.0),
            bass_mix: Ramp::at(0.0),
            bass_hz: Ramp::at(100.0),
            width: Ramp::at(1.0),
            tone: Ramp::at(0.0),
            push: Ramp::at(1.0),
            clip: Ramp::at(0.0),
            trim: Ramp::at(1.0),
            clipper: Clip8x::default(),
            tick: 0,
        }
    }
}

impl Ramp {
    fn finish_target(&mut self, value: f32, first: bool) {
        self.aim(value, SMOOTH_FRAMES);
        if first {
            self.snap();
        }
    }
}

impl Finishing {
    pub(crate) fn tune(&mut self, c: &Controls, first: bool) {
        let cut = c.get(0, Control::Rumble);
        let bass = c.get(0, Control::MonoBass);
        let soft = c.get(0, Control::SoftClip) * 0.01;
        self.wet.finish_target(c.get(0, Control::FinishOn), first);
        self.cut_mix
            .finish_target(if cut > 0.0 { 1.0 } else { 0.0 }, first);
        self.bass_mix
            .finish_target(if bass > 0.0 { 1.0 } else { 0.0 }, first);
        if cut > 0.0 {
            self.cut_hz.finish_target(cut, first);
        }
        if bass > 0.0 {
            self.bass_hz.finish_target(bass, first);
        }
        self.width
            .finish_target(c.get(0, Control::Width) * 0.01, first);
        self.tone
            .finish_target(c.get(0, Control::BalanceTilt), first);
        self.push
            .finish_target(db_to_gain(c.get(0, Control::Push)), first);
        self.clip.finish_target(soft, first);
        self.trim
            .finish_target(db_to_gain(c.get(0, Control::Trim)), first);
        if first {
            self.clipper.snap(soft > 0.0);
        }
    }

    pub(crate) fn step(&mut self, l: f32, r: f32) -> (f32, f32) {
        let wet = self.wet.next();
        let cut = self.cut_hz.next();
        let bass = self.bass_hz.next();
        let tone = self.tone.next();
        if self.tick == 0 {
            self.cut.tune(cut);
            self.bass.tune(bass);
            self.tilt.tune(tone);
        }
        self.tick = (self.tick + 1) % 8;
        let mix = self.cut_mix.next();
        let a = self.tilt.left(l + mix * (self.cut.left(l) - l));
        let b = self.tilt.right(r + mix * (self.cut.right(r) - r));
        // Only the difference signal loses bass. Preserve the mono sum and
        // avoid a mid/side round trip at unity width.
        let side = (a - b) * 0.5;
        let filtered = self.bass.left(side);
        let delta = (side + self.bass_mix.next() * (filtered - side)) * self.width.next() - side;
        let drive = self.push.next();
        let x = (a + delta) * drive;
        let y = (b - delta) * drive;
        let amount = self.clip.next();
        let trim = self.trim.next();
        self.gr = 1.0;
        if wet == 0.0 {
            return (l, r);
        }
        let (cl, cr, clip_gr) = self.clipper.step(x, y, amount);
        self.gr = 1.0 + wet * (clip_gr - 1.0);
        if wet == 1.0 {
            return (cl * trim, cr * trim);
        }
        (l + wet * (cl * trim - l), r + wet * (cr * trim - r))
    }
}

/// Unity slope through the knee. At full strength the knee starts at -6 dBFS.
/// Link channels so rounding a peak doesn't shift its stereo position.
#[allow(dead_code)]
pub(crate) fn clip_gain(peak: f32, amount: f32) -> f32 {
    let span = 0.5 * amount;
    let knee = 1.0 - span;
    if span == 0.0 || peak <= knee {
        return 1.0;
    }
    (knee + span * ((peak - knee) / span).tanh()) / peak
}
