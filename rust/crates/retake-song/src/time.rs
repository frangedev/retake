use crate::error::{problem, SongError};
use crate::units::{Beats, Seconds};

/// Tempo and meter: everything needed to convert between positions, beats, seconds, frames.
#[derive(Clone, Copy, Debug)]
pub struct Timing {
    pub tempo: f64,
    pub beats_per_bar: u64,
}

impl Timing {
    pub fn seconds(self, b: Beats) -> Seconds {
        Seconds {
            s: b.beats * 60.0 / self.tempo,
        }
    }

    pub fn beats(self, s: Seconds) -> Beats {
        Beats {
            beats: s.s * self.tempo / 60.0,
        }
    }

    pub fn frame(self, b: Beats) -> u64 {
        self.seconds(b).frames()
    }

    /// "bar.beat.sixteenth", all counted from 1. The sixteenth may be left out ("3.2") and so
    /// may the beat ("3"). The result is beats from the start (bar 1 beat 1 = 0).
    pub fn parse_position(self, text: &str) -> Result<Beats, SongError> {
        let parts: Vec<&str> = text.split('.').collect();
        let what = format!(
            "a position is \"bar.beat.sixteenth\" counted from 1, not \"{text}\""
        );
        if parts.len() > 3 || parts.is_empty() {
            return Err(problem("position", "", &what));
        }
        let mut n = [1u64, 1, 1];
        for (i, part) in parts.iter().enumerate() {
            n[i] = part.parse::<u64>().map_err(|_| problem("position", "", &what))?;
        }
        if n[0] < 1 || n[1] < 1 || n[2] < 1 {
            return Err(problem("position", "", &what));
        }
        if n[1] > self.beats_per_bar {
            return Err(problem(
                "position",
                "",
                &format!(
                    "there is no beat {} in a bar of {} beats (\"{text}\")",
                    n[1], self.beats_per_bar
                ),
            ));
        }
        if n[2] > 4 {
            return Err(problem(
                "position",
                "",
                &format!("a beat has 4 sixteenths, not {} (\"{text}\")", n[2]),
            ));
        }
        if n[0] - 1 > (u64::MAX - (n[1] - 1)) / self.beats_per_bar {
            return Err(problem(
                "position",
                "",
                &format!("position is too large (\"{text}\")"),
            ));
        }
        Ok(Beats {
            beats: ((n[0] - 1) * self.beats_per_bar + n[1] - 1) as f64 + (n[2] - 1) as f64 / 4.0,
        })
    }

    /// The sixteenth that contains `b`, as "bar.beat.sixteenth".
    pub fn format_position(self, b: Beats) -> String {
        let six = (b.beats.max(0.0) * 4.0 + 0.000001).floor() as u64;
        let per_bar = self.beats_per_bar * 4;
        format!(
            "{}.{}.{}",
            six / per_bar + 1,
            six % per_bar / 4 + 1,
            six % 4 + 1
        )
    }
}
