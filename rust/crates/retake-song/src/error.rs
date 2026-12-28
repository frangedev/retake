/// One thing that is wrong, in plain words. `line` is 0 when unknown.
#[derive(Clone, Debug)]
pub struct Problem {
    pub file: String,
    pub line: u64,
    pub field: String,
    pub what: String,
}

impl Problem {
    /// "song.json:12: patterns[0].notes[3].at: there is no beat 5 in a bar of 4 beats"
    pub fn message(&self) -> String {
        let mut out = self.file.clone();
        if self.line > 0 {
            out.push_str(&format!(":{}", self.line));
        }
        out.push_str(": ");
        if !self.field.is_empty() {
            out.push_str(&format!("{}: ", self.field));
        }
        out.push_str(&self.what);
        out
    }
}

/// Every failure of this package: bad data, or a file that could not be read or written.
#[derive(Clone, Debug)]
pub struct SongError {
    pub problems: Vec<Problem>,
}

impl SongError {
    /// All problems, one per line.
    pub fn message(&self) -> String {
        self.problems
            .iter()
            .map(Problem::message)
            .collect::<Vec<_>>()
            .join("\n")
    }
}

impl std::fmt::Display for SongError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message())
    }
}

impl std::error::Error for SongError {}

pub fn problem(file: &str, field: &str, what: &str) -> SongError {
    SongError {
        problems: vec![Problem {
            file: file.to_string(),
            line: 0,
            field: field.to_string(),
            what: what.to_string(),
        }],
    }
}
