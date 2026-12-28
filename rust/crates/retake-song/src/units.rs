use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// Audio format of every render. Lanes are interleaved stereo f32.
pub const SAMPLE_RATE: u64 = 48000;
pub const ENGINE_VERSION: &str = "0.1.0";

/// Beats from the start of the song (0 = first beat of bar 1), or a length in beats.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Beats {
    pub beats: f64,
}

/// Time in seconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seconds {
    pub s: f64,
}

/// A level in decibels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Db {
    pub db: f64,
}

impl Beats {
    pub fn add(self, other: Beats) -> Beats {
        Beats {
            beats: self.beats + other.beats,
        }
    }
}

impl Seconds {
    pub fn add(self, other: Seconds) -> Seconds {
        Seconds {
            s: self.s + other.s,
        }
    }

    pub fn frames(self) -> u64 {
        (self.s.max(0.0) * 48000.0).round() as u64
    }

    pub fn from_frames(n: u64) -> Seconds {
        Seconds {
            s: n as f64 / 48000.0,
        }
    }
}

impl Db {
    pub fn gain(self) -> f64 {
        10f64.powf(self.db / 20.0)
    }

    pub fn from_gain(g: f64) -> Db {
        Db {
            db: 20.0 * g.max(1e-12).log10(),
        }
    }
}

macro_rules! json_number {
    ($ty:ty, $field:ident) => {
        impl Serialize for $ty {
            fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                self.$field.serialize(serializer)
            }
        }
        impl<'de> Deserialize<'de> for $ty {
            fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                Ok(Self {
                    $field: f64::deserialize(deserializer)?,
                })
            }
        }
    };
}

json_number!(Beats, beats);
json_number!(Seconds, s);
json_number!(Db, db);
