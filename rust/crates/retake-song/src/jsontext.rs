use std::collections::HashMap;

fn skip_space(b: &[u8], i: &mut usize) {
    while *i < b.len()
        && (b[*i] == b' ' || b[*i] == b'\n' || b[*i] == b'\t' || b[*i] == b'\r' || b[*i] == b',' || b[*i] == b':')
    {
        *i += 1;
    }
}

fn string_end(b: &[u8], i: usize) -> usize {
    let mut j = i + 1;
    while j < b.len() && b[j] != b'"' {
        if b[j] == b'\\' {
            j += 2;
        } else {
            j += 1;
        }
    }
    (j + 1).min(b.len())
}

fn scalar_end(b: &[u8], i: usize) -> usize {
    if b[i] == b'"' {
        return string_end(b, i);
    }
    let mut j = i;
    while j < b.len()
        && b[j] != b','
        && b[j] != b'}'
        && b[j] != b']'
        && b[j] != b' '
        && b[j] != b'\n'
        && b[j] != b'\r'
        && b[j] != b'\t'
    {
        j += 1;
    }
    j
}

fn count_to(b: &[u8], to: usize, line: &mut u64, seen: &mut usize) {
    while *seen < to {
        if b[*seen] == b'\n' {
            *line += 1;
        }
        *seen += 1;
    }
}

fn walk_lines(
    text: &str,
    i: &mut usize,
    line: &mut u64,
    seen: &mut usize,
    path: &str,
    out: &mut HashMap<String, u64>,
) {
    let b = text.as_bytes();
    skip_space(b, i);
    if *i >= b.len() {
        return;
    }
    count_to(b, *i, line, seen);
    out.insert(path.to_string(), *line);
    if b[*i] == b'{' || b[*i] == b'[' {
        let object = b[*i] == b'{';
        *i += 1;
        let mut index = 0u64;
        loop {
            skip_space(b, i);
            if *i >= b.len() {
                return;
            }
            if b[*i] == b'}' || b[*i] == b']' {
                *i += 1;
                return;
            }
            let mut child = path.to_string();
            if object {
                let end = string_end(b, *i);
                if !child.is_empty() {
                    child.push('.');
                }
                child.push_str(&text[*i + 1..end.saturating_sub(1)]);
                *i = end;
            } else {
                child.push_str(&format!("[{index}]"));
            }
            walk_lines(text, i, line, seen, &child, out);
            index += 1;
        }
    } else {
        *i = scalar_end(b, *i);
    }
}

/// Maps "patterns[0].notes[3]" style paths to the 1-based line where that value starts.
pub fn json_lines(text: &str) -> HashMap<String, u64> {
    let mut out = HashMap::new();
    let mut i = 0usize;
    let mut line = 1u64;
    let mut seen = 0usize;
    walk_lines(text, &mut i, &mut line, &mut seen, "", &mut out);
    out
}

fn measure(b: &[u8], i: usize) -> (usize, bool) {
    if b[i] != b'{' && b[i] != b'[' {
        return (scalar_end(b, i), false);
    }
    let mut j = i + 1;
    let mut depth = 1u64;
    let mut nested = false;
    while j < b.len() && depth > 0 {
        let c = b[j];
        if c == b'"' {
            j = string_end(b, j);
        } else {
            if c == b'{' || c == b'[' {
                depth += 1;
                if c == b'{' {
                    nested = true;
                }
                if depth > 2 {
                    nested = true;
                }
            }
            if c == b'}' || c == b']' {
                depth -= 1;
            }
            j += 1;
        }
    }
    (j, nested)
}

fn pretty_value(text: &str, i: &mut usize, indent: usize, out: &mut String) {
    let b = text.as_bytes();
    skip_space(b, i);
    if *i >= b.len() {
        return;
    }
    if b[*i] != b'{' && b[*i] != b'[' {
        let end = scalar_end(b, *i);
        out.push_str(&text[*i..end]);
        *i = end;
        return;
    }
    let (end, nested) = measure(b, *i);
    let object = b[*i] == b'{';
    let multi = indent == 0 || nested;
    let close = if object { '}' } else { ']' };
    out.push(b[*i] as char);
    *i += 1;
    let mut first = true;
    loop {
        skip_space(b, i);
        if *i >= end || b[*i] == close as u8 {
            break;
        }
        if !first {
            out.push(',');
        }
        if multi {
            out.push('\n');
            for _ in 0..indent + 1 {
                out.push_str("  ");
            }
        } else if !first || object {
            out.push(' ');
        }
        first = false;
        if object {
            let k = string_end(b, *i);
            out.push_str(&text[*i..k]);
            out.push_str(": ");
            *i = k;
        }
        pretty_value(text, i, indent + 1, out);
    }
    if !first {
        if multi {
            out.push('\n');
            for _ in 0..indent {
                out.push_str("  ");
            }
        } else if object {
            out.push(' ');
        }
    }
    out.push(close);
    *i = end;
}

pub(crate) fn cut(text: &str, from: usize, to: usize) -> String {
    let b = text.as_bytes();
    let from = from.min(b.len());
    let to = to.min(b.len()).max(from);
    String::from_utf8_lossy(&b[from..to]).into_owned()
}

pub(crate) fn skip_blank(b: &[u8], from: usize) -> usize {
    let mut i = from;
    while i < b.len()
        && (b[i] == b' ' || b[i] == b'\n' || b[i] == b'\t' || b[i] == b'\r' || b[i] == b',' || b[i] == b':')
    {
        i += 1;
    }
    i
}

pub(crate) fn value_end(b: &[u8], from: usize) -> usize {
    let mut i = from;
    let mut depth = 0u64;
    while i < b.len() {
        let c = b[i];
        if c == b'"' {
            i += 1;
            while i < b.len() && b[i] != b'"' {
                if b[i] == b'\\' {
                    i += 2;
                } else {
                    i += 1;
                }
            }
            i += 1;
            if depth == 0 {
                return i.min(b.len());
            }
        } else if c == b'{' || c == b'[' {
            depth += 1;
            i += 1;
        } else if c == b'}' || c == b']' {
            if depth == 0 {
                return i;
            }
            depth -= 1;
            i += 1;
            if depth == 0 {
                return i;
            }
        } else if depth == 0 && (c == b',' || c == b' ' || c == b'\n' || c == b'\r' || c == b'\t') {
            return i;
        } else {
            i += 1;
        }
    }
    b.len()
}

pub(crate) struct Member {
    pub key: String,
    pub key_at: usize,
    pub from: usize,
    pub to: usize,
}

pub(crate) fn members(text: &str, open: usize) -> Vec<Member> {
    let b = text.as_bytes();
    let mut out = Vec::new();
    let mut i = open + 1;
    loop {
        i = skip_blank(b, i);
        if i >= b.len() || b[i] != b'"' {
            break;
        }
        let key_end = value_end(b, i);
        let from = skip_blank(b, key_end);
        let to = value_end(b, from);
        out.push(Member {
            key: cut(text, i + 1, key_end.saturating_sub(1)),
            key_at: i,
            from,
            to,
        });
        i = to;
    }
    out
}

pub(crate) fn items(b: &[u8], open: usize) -> Vec<usize> {
    let mut out = Vec::new();
    let mut i = open + 1;
    loop {
        i = skip_blank(b, i);
        if i >= b.len() || b[i] == b']' {
            break;
        }
        out.push(i);
        i = value_end(b, i);
    }
    out
}

pub(crate) fn member(text: &str, open: usize, key: &str) -> Option<usize> {
    members(text, open)
        .into_iter()
        .find(|m| m.key == key)
        .map(|m| m.from)
}

pub(crate) fn splice(text: &str, span: (usize, usize), object: &str) -> String {
    format!("{}{}{}", cut(text, 0, span.0), object, cut(text, span.1, text.len()))
}

pub(crate) fn num_text(x: f64) -> String {
    let out = serde_json::to_string(&x).unwrap_or_else(|_| x.to_string());
    if out.ends_with(".0") {
        out[..out.len() - 2].to_string()
    } else {
        out
    }
}

/// Reformats compact JSON. A container is split over lines only if it holds an object, or
/// an array of containers, so one note is one line.
pub fn pretty_json(compact: &str) -> String {
    let mut out = String::new();
    let mut i = 0usize;
    pretty_value(compact, &mut i, 0, &mut out);
    out.push('\n');
    out
}
