use retake_song::{Curve, Point};

use crate::voice::Trace;

/// The stated error of a curve.
pub fn tolerance(name: &str, unit: &str, values: &[f32], i: u64, largest: f64) -> f64 {
    let v = (values[i as usize] as f64).abs();
    if name == "pitch" {
        0.003 * v
    } else if unit == "Hz" {
        0.02 * v
    } else {
        0.01 * largest
    }
}

/// Five significant digits, which is far inside every tolerance.
fn tidy(v: f64) -> f64 {
    let a = v.abs();
    if a < 0.000000001 {
        return 0.0;
    }
    let scale = 10f64.powf(4.0 - a.log10().floor());
    (v * scale).round() / scale
}

fn point(frame: u32, value: f32) -> Point {
    Point {
        t: (frame as f64 / 48000.0 * 100000.0).round() / 100000.0,
        v: tidy(value as f64),
    }
}

/// The fewest points, found in one pass, whose straight lines stay within the tolerance of
/// every sample before frame `end`.
pub fn reduce(name: &str, unit: &str, frames: &[u32], values: &[f32], end: u64) -> Vec<Point> {
    let mut n = 0usize;
    while n < frames.len() && (frames[n] as u64) < end {
        n += 1;
    }
    let mut out = Vec::new();
    if n == 0 {
        return out;
    }
    let mut largest = 0.000001f64;
    for i in 0..n {
        largest = largest.max((values[i] as f64).abs());
    }
    out.push(point(frames[0], values[0]));
    let mut anchor = 0usize;
    let mut low = f64::NEG_INFINITY;
    let mut high = f64::INFINITY;
    let mut i = 1usize;
    while i < n {
        let span = (frames[i] - frames[anchor]) as f64;
        let rise = values[i] as f64 - values[anchor] as f64;
        let room = tolerance(name, unit, values, i as u64, largest) * 0.9;
        let slope = rise / span;
        if slope < low || slope > high {
            anchor = i - 1;
            out.push(point(frames[anchor], values[anchor]));
            low = f64::NEG_INFINITY;
            high = f64::INFINITY;
            continue;
        }
        low = low.max((rise - room) / span);
        high = high.min((rise + room) / span);
        i += 1;
    }
    if n > 1 {
        out.push(point(frames[n - 1], values[n - 1]));
    }
    out
}

/// The curves of one note, up to frame `end`: pitch first, then level, then the others in the
/// order of their first call.
pub fn curves_of(traces: &[Trace], event: &str, end: u64) -> Vec<Curve> {
    let mut out = Vec::new();
    for rank in 0..3 {
        for t in traces {
            let mine = if t.name == "pitch" {
                0
            } else if t.name == "level" {
                1
            } else {
                2
            };
            if mine != rank {
                continue;
            }
            let points = reduce(&t.name, &t.unit, &t.frames, &t.values, end);
            if points.is_empty() {
                continue;
            }
            out.push(Curve {
                event: event.to_string(),
                name: t.name.clone(),
                unit: t.unit.clone(),
                source: String::new(),
                chord_note: t.chord_note,
                points,
            });
        }
    }
    out
}

fn function_line(lines: &[String], symbol: &str) -> u64 {
    let plain = format!("fn {symbol}(");
    let public = format!("pub fn {symbol}(");
    let private = format!("priv fn {symbol}(");
    for i in 0..lines.len() {
        if lines[i].starts_with(&plain) || lines[i].starts_with(&public) || lines[i].starts_with(&private)
        {
            return (i + 1) as u64;
        }
    }
    0
}

/// Bare names followed by "(" in a line.
fn called_names(text: &str, out: &mut Vec<String>) {
    let b = text.as_bytes();
    let mut start = 0usize;
    for i in 0..b.len() {
        let c = b[i];
        let word = (c >= b'a' && c <= b'z')
            || (c >= b'A' && c <= b'Z')
            || (c >= b'0' && c <= b'9')
            || c == b'_';
        if word {
            continue;
        }
        if c == b'(' && i > start && (start == 0 || b[start - 1] != b'.') {
            out.push(text[start..i].to_string());
        }
        start = i + 1;
    }
}

/// The line (from 1) of the trace call for `name`, searched in `symbol` and then in the
/// functions of the same file that it calls. 0 if there is none.
pub fn trace_line(lines: &[String], symbol: &str, name: &str, depth: u64) -> u64 {
    let start = function_line(lines, symbol);
    if start == 0 {
        return 0;
    }
    let mut calls = Vec::new();
    let quoted = format!("\"{name}\"");
    let mut i = (start - 1) as usize;
    while i < lines.len() {
        let text = lines[i].trim();
        if !text.starts_with("//") {
            if (text.contains(".trace(") || text.contains(".trace_note(")) && text.contains(&quoted) {
                return (i + 1) as u64;
            }
            called_names(text, &mut calls);
        }
        if lines[i].starts_with('}') || (i + 1 == start as usize && lines[i].trim().ends_with('}')) {
            break;
        }
        i += 1;
    }
    if depth == 0 {
        return 0;
    }
    for call in calls {
        if call == symbol {
            continue;
        }
        let found = trace_line(lines, &call, name, depth - 1);
        if found != 0 {
            return found;
        }
    }
    0
}

/// The line (from 1) of `fn symbol(` in instrument source text, or 0.
pub fn symbol_line(text: &str, symbol: &str) -> u64 {
    let lines: Vec<String> = text.split('\n').map(|s| s.to_string()).collect();
    function_line(&lines, symbol)
}
