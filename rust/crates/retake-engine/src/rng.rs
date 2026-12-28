/// FNV-1a.
pub fn seed_of(identity: &str) -> u64 {
    let mut h: u64 = 14695981039346656037;
    for c in identity.as_bytes() {
        h = (h ^ (*c as u64)).wrapping_mul(1099511628211);
    }
    h
}

#[derive(Clone, Copy, Debug)]
pub struct Rng {
    pub state: u64,
}

impl Default for Rng {
    fn default() -> Self {
        Rng { state: 1 }
    }
}

impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng { state: seed }
    }

    /// splitmix64.
    pub fn next(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E3779B97F4A7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
        z ^ (z >> 31)
    }

    /// Evenly spread over [0, 1).
    pub fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / 9007199254740992.0
    }

    /// Evenly spread over [-1, 1).
    pub fn noise(&mut self) -> f64 {
        self.unit() * 2.0 - 1.0
    }
}
