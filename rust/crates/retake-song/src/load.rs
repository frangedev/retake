use std::collections::HashMap;

use crate::error::SongError;
use crate::files::{decode_json, read_file_text, song_path, write_json};
use crate::jsontext::json_lines;
use crate::model::Song;
use crate::validate::validate_song;

/// A valid song plus the line of each note in song.json.
#[derive(Clone, Debug)]
pub struct Loaded {
    pub song: Song,
    /// `note_lines[pattern][note]`, 1-based.
    pub note_lines: Vec<Vec<u64>>,
    /// The line of each `arrangement` entry.
    pub placement_lines: Vec<u64>,
}

fn line_for(lines: &HashMap<String, u64>, field: &str) -> u64 {
    let bytes = field.as_bytes();
    let mut end = field.len();
    while end > 0 {
        let prefix = &field[..end];
        if let Some(&n) = lines.get(prefix) {
            return n;
        }
        end -= 1;
        while end > 0 && bytes[end] != b'.' && bytes[end] != b'[' {
            end -= 1;
        }
    }
    0
}

/// Parses and validates song.json text. `file` is used in messages.
pub fn parse_song(file: &str, text: &str) -> Result<Loaded, SongError> {
    let song: Song = decode_json(file, text)?;
    let lines = json_lines(text);
    let mut problems = validate_song(&song);
    if !problems.is_empty() {
        for p in &mut problems {
            p.file = file.to_string();
            p.line = line_for(&lines, &p.field);
        }
        return Err(SongError { problems });
    }
    let mut note_lines = Vec::new();
    for i in 0..song.patterns.len() {
        let mut row = Vec::new();
        for j in 0..song.patterns[i].notes.len() {
            row.push(line_for(&lines, &format!("patterns[{i}].notes[{j}]")));
        }
        note_lines.push(row);
    }
    let placement_lines = (0..song.arrangement.len())
        .map(|i| line_for(&lines, &format!("arrangement[{i}]")))
        .collect();
    Ok(Loaded {
        song,
        note_lines,
        placement_lines,
    })
}

/// Reads `<dir>/song.json`.
pub fn load_song(dir: &str) -> Result<Loaded, SongError> {
    let path = song_path(dir);
    let text = read_file_text(&path)?;
    parse_song(&path, &text)
}

/// Validates, then writes `<dir>/song.json` atomically. Nothing is written if invalid.
pub fn save_song(dir: &str, song: &Song) -> Result<(), SongError> {
    let path = song_path(dir);
    let mut problems = validate_song(song);
    if !problems.is_empty() {
        for p in &mut problems {
            p.file = path.clone();
        }
        return Err(SongError { problems });
    }
    write_json(&path, song)
}
