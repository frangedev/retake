pub const RATE: f64 = 48000.0;

/// A phase in [0, 1) that advances by `hz` each sample.
#[derive(Clone, Copy, Debug, Default)]
pub struct Osc {
    pub phase: f64,
}

impl Osc {
    /// Returns the phase before the step.
    pub fn step(&mut self, hz: f64) -> f64 {
        let p = self.phase;
        let next = p + hz / 48000.0;
        self.phase = next - next.floor();
        p
    }

    /// A saw wave from a free-running oscillator.
    pub fn saw(&mut self, hz: f64) -> f64 {
        let p = self.step(hz);
        2.0 * p - 1.0 - blep(p, hz / 48000.0)
    }

    /// A pulse wave with the given duty cycle.
    pub fn pulse(&mut self, hz: f64, width: f64) -> f64 {
        let p = self.step(hz);
        let dt = hz / 48000.0;
        let q = p + 1.0 - width;
        let naive = if p < width { 1.0 } else { -1.0 };
        naive + blep(p, dt) - blep(q - q.floor(), dt)
    }
}

pub fn sine(phase: f64) -> f64 {
    (phase * std::f64::consts::TAU).sin()
}

/// Removes the aliasing of a jump at phase 0 (polynomial band-limited step).
fn blep(phase: f64, dt: f64) -> f64 {
    if phase < dt {
        let t = phase / dt;
        t + t - t * t - 1.0
    } else if phase > 1.0 - dt {
        let t = (phase - 1.0) / dt;
        t * t + t + t + 1.0
    } else {
        0.0
    }
}

/// Precomputed zero-delay SVF coefficients, shareable across stereo channels.
#[derive(Clone, Copy, Debug)]
pub struct SvfCoeff {
    pub a1: f64,
    pub a2: f64,
    pub a3: f64,
    pub k: f64,
}

impl Default for SvfCoeff {
    fn default() -> Self {
        Self {
            a1: 0.0,
            a2: 0.0,
            a3: 0.0,
            k: 1.0,
        }
    }
}

impl SvfCoeff {
    pub fn new(cutoff: f64, q: f64) -> SvfCoeff {
        let hz = cutoff.clamp(10.0, 21000.0);
        let g = (std::f64::consts::PI * hz / 48000.0).tan();
        let k = 1.0 / q.max(0.05);
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let a3 = g * a2;
        SvfCoeff { a1, a2, a3, k }
    }
}

/// Per-channel integrator state for a zero-delay SVF driven by shared `SvfCoeff`.
#[derive(Clone, Copy, Debug, Default)]
pub struct SvfState {
    pub ic1: f64,
    pub ic2: f64,
}

impl SvfState {
    pub fn run(&mut self, c: SvfCoeff, x: f64) -> Bands {
        let v3 = x - self.ic2;
        let v1 = c.a1 * self.ic1 + c.a2 * v3;
        let v2 = self.ic2 + c.a2 * self.ic1 + c.a3 * v3;
        self.ic1 = 2.0 * v1 - self.ic1;
        self.ic2 = 2.0 * v2 - self.ic2;
        Bands {
            low: v2,
            band: v1,
            high: x - c.k * v1 - v2,
        }
    }
}

/// A state variable filter (zero-delay form). Stable under fast cutoff moves.
#[derive(Clone, Copy, Debug)]
pub struct Svf {
    pub a1: f64,
    pub a2: f64,
    pub a3: f64,
    pub k: f64,
    pub ic1: f64,
    pub ic2: f64,
}

impl Default for Svf {
    fn default() -> Self {
        Self {
            a1: 0.0,
            a2: 0.0,
            a3: 0.0,
            k: 1.0,
            ic1: 0.0,
            ic2: 0.0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Bands {
    pub low: f64,
    pub band: f64,
    pub high: f64,
}

impl Svf {
    pub fn set(&mut self, cutoff: f64, q: f64) {
        let c = SvfCoeff::new(cutoff, q);
        self.k = c.k;
        self.a1 = c.a1;
        self.a2 = c.a2;
        self.a3 = c.a3;
    }

    pub fn new(cutoff: f64, q: f64) -> Svf {
        let mut f = Svf::default();
        f.set(cutoff, q);
        f
    }

    pub fn run(&mut self, x: f64) -> Bands {
        let v3 = x - self.ic2;
        let v1 = self.a1 * self.ic1 + self.a2 * v3;
        let v2 = self.ic2 + self.a2 * self.ic1 + self.a3 * v3;
        self.ic1 = 2.0 * v1 - self.ic1;
        self.ic2 = 2.0 * v2 - self.ic2;
        Bands {
            low: v2,
            band: v1,
            high: x - self.k * v1 - v2,
        }
    }
}

/// Attack, decay, sustain level and release, in seconds.
#[derive(Clone, Copy, Debug)]
pub struct Adsr {
    pub attack: f64,
    pub decay: f64,
    pub sustain: f64,
    pub release: f64,
}

impl Default for Adsr {
    fn default() -> Self {
        Self {
            attack: 0.01,
            decay: 0.1,
            sustain: 0.7,
            release: 0.1,
        }
    }
}

impl Adsr {
    fn held(self, t: f64) -> f64 {
        if self.attack > 0.0 && t < self.attack {
            (t / self.attack).max(0.0)
        } else {
            let dt = (t - self.attack.max(0.0)).max(0.0);
            self.sustain + (1.0 - self.sustain) * (-dt * 4.0 / self.decay.max(0.001)).exp()
        }
    }

    /// The envelope `t` seconds after the start of a note released after `gate` seconds.
    pub fn at(self, t: f64, gate: f64) -> f64 {
        if t < gate {
            self.held(t)
        } else if self.release <= 0.0 {
            0.0
        } else {
            let left = 1.0 - (t - gate) / self.release;
            if left <= 0.0 {
                0.0
            } else {
                self.held(gate) * left * left
            }
        }
    }
}

/// Falls to 37% after `tau` seconds.
pub fn fall(t: f64, tau: f64) -> f64 {
    if tau <= 0.0 {
        if t <= 0.0 {
            1.0
        } else {
            0.0
        }
    } else {
        (-t / tau).exp()
    }
}

/// Soft saturation that keeps the level of small signals.
pub fn soft(x: f64, drive: f64) -> f64 {
    if drive.abs() < 1.0e-9 {
        x
    } else {
        (x * drive).tanh() / drive.tanh()
    }
}
