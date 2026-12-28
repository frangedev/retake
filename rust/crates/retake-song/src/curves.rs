use serde::de::{self, Deserializer, SeqAccess, Visitor};
use serde::ser::SerializeTuple;
use serde::{Deserialize, Serialize, Serializer};

use crate::error::SongError;
use crate::files::{atomic_write, file_exists, read_json};

/// One point of a curve: [seconds from the start of the note, value]. In JSON it is a pair.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub t: f64,
    pub v: f64,
}

impl Serialize for Point {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut tup = serializer.serialize_tuple(2)?;
        tup.serialize_element(&self.t)?;
        tup.serialize_element(&self.v)?;
        tup.end()
    }
}

impl<'de> Deserialize<'de> for Point {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct PointVisitor;
        impl<'de> Visitor<'de> for PointVisitor {
            type Value = Point;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("a [time, value] pair")
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Point, A::Error> {
                let t = seq
                    .next_element()?
                    .ok_or_else(|| de::Error::invalid_length(0, &self))?;
                let v = seq
                    .next_element()?
                    .ok_or_else(|| de::Error::invalid_length(1, &self))?;
                Ok(Point { t, v })
            }
        }
        deserializer.deserialize_seq(PointVisitor)
    }
}

/// How one parameter of one note moved. Between two points it is a straight line; the note's
/// curve ends at its last point.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Curve {
    pub event: String,
    pub name: String,
    pub unit: String,
    pub source: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chord_note: Option<u64>,
    pub points: Vec<Point>,
}

/// The curves of a note stand together, in the order of importance.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Curves {
    #[serde(default)]
    pub curves: Vec<Curve>,
}

pub fn curves_path(cache: &str) -> String {
    std::path::Path::new(cache)
        .join("curves.json")
        .to_string_lossy()
        .into_owned()
}

/// A render without curves.json has no curves.
pub fn load_curves(cache: &str) -> Result<Curves, SongError> {
    if !file_exists(&curves_path(cache)) {
        return Ok(Curves::default());
    }
    read_json(&curves_path(cache))
}

/// Written compact, one curve per line.
pub fn save_curves(cache: &str, curves: &Curves) -> Result<(), SongError> {
    let mut out = String::from("{\"curves\":[");
    for i in 0..curves.curves.len() {
        out.push_str(if i == 0 { "\n" } else { ",\n" });
        out.push_str(&serde_json::to_string(&curves.curves[i]).unwrap_or_else(|_| "{}".into()));
    }
    out.push_str("\n]}\n");
    atomic_write(&curves_path(cache), out.as_bytes())
}
