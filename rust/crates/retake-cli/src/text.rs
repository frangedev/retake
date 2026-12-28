//! Terminal-safe output and command failures.

use retake_song::SongError;

/// A command that cannot go on: one line that says what is wrong and what to do.
#[derive(Clone, Debug)]
pub struct Stop {
    pub what: String,
}

pub fn stop(what: impl Into<String>) -> Stop {
    Stop { what: what.into() }
}

impl From<SongError> for Stop {
    fn from(e: SongError) -> Self {
        stop(one_line(&e))
    }
}

/// Song content is data from outside. Nothing from it may steer the terminal: control
/// characters (also DEL, C1 and text direction marks) print as "?".
pub fn clean(text: &str) -> String {
    let b = text.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0usize;
    while i < b.len() {
        let c = b[i];
        let mut skip = 0usize;
        if c < 32 && c != b'\n' {
            skip = 1;
        } else if c == 127 {
            skip = 1;
        } else if c == 0xC2 && i + 1 < b.len() && b[i + 1] >= 0x80 && b[i + 1] <= 0x9F {
            skip = 2;
        } else if c == 0xE2
            && i + 2 < b.len()
            && b[i + 1] == 0x80
            && (b[i + 2] == 0x8E || b[i + 2] == 0x8F || (b[i + 2] >= 0xAA && b[i + 2] <= 0xAE))
        {
            skip = 3;
        } else if c == 0xE2 && i + 2 < b.len() && b[i + 1] == 0x81 && b[i + 2] >= 0xA6 && b[i + 2] <= 0xA9
        {
            skip = 3;
        }
        if skip > 0 {
            out.push(b'?');
            i += skip;
        } else {
            out.push(c);
            i += 1;
        }
    }
    String::from_utf8(out).unwrap_or_else(|_| "?".into())
}

/// A cleaned single line.
pub fn line(text: &str) -> String {
    clean(text).replace('\n', " ")
}

pub fn say(text: &str) {
    print!("{}", clean(&format!("{text}\n")));
}

pub fn note(text: &str) {
    eprintln!("{}", line(text));
}

pub fn one_line(e: &SongError) -> String {
    if e.problems.is_empty() {
        return "unknown song error".into();
    }
    let more = if e.problems.len() > 1 {
        format!(" (and {} more)", e.problems.len() - 1)
    } else {
        String::new()
    };
    format!("{}{more}", line(&e.problems[0].message()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn song_text_cannot_steer_the_terminal() {
        assert_eq!(clean("a\u{1b}[31mb\rc\td"), "a?[31mb?c?d");
        assert_eq!(clean("x\u{9b}2J\u{202e}y\u{2066}z\u{7f}"), "x?2J?y?z?");
        assert_eq!(clean("café – ok\n"), "café – ok\n");
        assert_eq!(line("one\ntwo"), "one two");
    }
}
