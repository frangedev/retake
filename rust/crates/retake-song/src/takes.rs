use serde::{Deserialize, Serialize};

use crate::error::{problem, SongError};
use crate::files::{
    atomic_write_text, file_exists, list_dir, read_file_text, read_json, remove_file, remove_tree,
    rename_path, song_path, write_json,
};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TakeInfo {
    pub number: u64,
    pub note: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mark: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hand: Option<bool>,
}

pub fn pad3(n: u64) -> String {
    if n < 10 {
        format!("00{n}")
    } else if n < 100 {
        format!("0{n}")
    } else {
        n.to_string()
    }
}

pub fn takes_dir(dir: &str) -> String {
    std::path::Path::new(dir).join("takes").to_string_lossy().into_owned()
}
pub fn take_dir(dir: &str, n: u64) -> String {
    std::path::Path::new(&takes_dir(dir))
        .join(pad3(n))
        .to_string_lossy()
        .into_owned()
}
pub fn cache_dir(dir: &str, take: u64) -> String {
    std::path::Path::new(dir)
        .join("cache")
        .join(pad3(take))
        .to_string_lossy()
        .into_owned()
}

pub fn current_take(dir: &str) -> Result<u64, SongError> {
    let path = std::path::Path::new(&takes_dir(dir))
        .join("current")
        .to_string_lossy()
        .into_owned();
    if !file_exists(&path) {
        return Ok(0);
    }
    let text = read_file_text(&path)?;
    text.trim()
        .parse::<u64>()
        .map_err(|_| problem(&path, "", "it should hold a take number"))
}

pub fn set_current_take(dir: &str, n: u64) -> Result<(), SongError> {
    let info = std::path::Path::new(&take_dir(dir, n))
        .join("take.json")
        .to_string_lossy()
        .into_owned();
    if !file_exists(&info) {
        return Err(problem(&take_dir(dir, n), "", &format!("there is no take {n}")));
    }
    atomic_write_text(
        &std::path::Path::new(&takes_dir(dir))
            .join("current")
            .to_string_lossy(),
        &format!("{n}\n"),
    )
}

fn entries(path: &str) -> Result<Vec<String>, SongError> {
    list_dir(path)
}

pub fn list_takes(dir: &str) -> Result<Vec<TakeInfo>, SongError> {
    let mut out: Vec<TakeInfo> = Vec::new();
    for name in entries(&takes_dir(dir))? {
        let Ok(number) = name.parse::<u64>() else {
            continue;
        };
        if number == 0 {
            continue;
        }
        let path = std::path::Path::new(&takes_dir(dir))
            .join(&name)
            .join("take.json")
            .to_string_lossy()
            .into_owned();
        if file_exists(&path) {
            out.push(read_json(&path)?);
        }
    }
    out.sort_by_key(|t| t.number);
    Ok(out)
}

fn instrument_working_name(name: &str) -> bool {
    name.ends_with(".blood") || name.ends_with(".rs")
}

pub(crate) fn working_files(dir: &str) -> Result<Vec<(String, String)>, SongError> {
    let mut out = vec![("song.json".into(), read_file_text(&song_path(dir))?)];
    let folder = std::path::Path::new(dir)
        .join("instruments")
        .to_string_lossy()
        .into_owned();
    for name in entries(&folder)? {
        if !instrument_working_name(&name) {
            continue;
        }
        let path = std::path::Path::new(&folder)
            .join(&name)
            .to_string_lossy()
            .into_owned();
        out.push((format!("instruments/{name}"), read_file_text(&path)?));
    }
    Ok(out)
}

pub(crate) fn take_files(dir: &str, n: u64) -> Result<Vec<(String, String)>, SongError> {
    let base = take_dir(dir, n);
    if !file_exists(
        &std::path::Path::new(&base)
            .join("take.json")
            .to_string_lossy(),
    ) {
        return Err(problem(&base, "", &format!("there is no take {n}")));
    }
    let mut out = vec![(
        "song.json".into(),
        read_file_text(
            &std::path::Path::new(&base)
                .join("song.json")
                .to_string_lossy(),
        )?,
    )];
    let folder = std::path::Path::new(&base)
        .join("instruments")
        .to_string_lossy()
        .into_owned();
    for name in entries(&folder)? {
        if !name.ends_with(".snapshot") {
            continue;
        }
        let plain = name[..name.len() - 9].to_string();
        let path = std::path::Path::new(&folder)
            .join(&name)
            .to_string_lossy()
            .into_owned();
        out.push((format!("instruments/{plain}"), read_file_text(&path)?));
    }
    Ok(out)
}

fn same_files(a: &[(String, String)], b: &[(String, String)]) -> bool {
    a == b
}

pub fn differs_from_take(dir: &str, n: u64) -> Result<bool, SongError> {
    Ok(!same_files(&working_files(dir)?, &take_files(dir, n)?))
}

pub fn snapshot_take(dir: &str, note: &str, mark: Option<u64>) -> Result<TakeInfo, SongError> {
    write_take(dir, working_files(dir)?, note, mark, None)
}

pub(crate) fn write_take(
    dir: &str,
    files: Vec<(String, String)>,
    note: &str,
    mark: Option<u64>,
    hand: Option<bool>,
) -> Result<TakeInfo, SongError> {
    let current = current_take(dir)?;
    let mut number = 1u64;
    for name in entries(&takes_dir(dir))? {
        if let Ok(n) = name.parse::<u64>() {
            if n >= number {
                number = n + 1;
            }
        }
    }
    let info = TakeInfo {
        number,
        note: note.to_string(),
        parent: if current == 0 { None } else { Some(current) },
        mark,
        hand,
    };
    let tmp = std::path::Path::new(&takes_dir(dir))
        .join(format!(".tmp-{}", pad3(number)))
        .to_string_lossy()
        .into_owned();
    remove_tree(&tmp)?;
    for (name, text) in &files {
        let mut stored = name.clone();
        if stored.starts_with("instruments/") {
            stored.push_str(".snapshot");
        }
        atomic_write_text(
            &std::path::Path::new(&tmp).join(&stored).to_string_lossy(),
            text,
        )?;
    }
    write_json(
        &std::path::Path::new(&tmp).join("take.json").to_string_lossy(),
        &info,
    )?;
    rename_path(&tmp, &take_dir(dir, number))?;
    Ok(info)
}

pub fn take_of_working_files(dir: &str) -> Result<Option<u64>, SongError> {
    let working = working_files(dir)?;
    let mut found = None;
    for t in list_takes(dir)? {
        if same_files(&working, &take_files(dir, t.number)?) {
            found = Some(t.number);
        }
    }
    Ok(found)
}

pub fn ensure_first_take(dir: &str) -> Result<u64, SongError> {
    let n = current_take(dir)?;
    if n != 0 {
        return Ok(n);
    }
    let first = match take_of_working_files(dir)? {
        Some(n) => n,
        None => snapshot_take(dir, "first version", None)?.number,
    };
    set_current_take(dir, first)?;
    Ok(first)
}

pub fn restore_take(dir: &str, n: u64) -> Result<(), SongError> {
    let wanted = take_files(dir, n)?;
    if take_of_working_files(dir)?.is_none() {
        let _ = snapshot_take(dir, &format!("before restoring take {n}"), None)?;
    }
    let keep: std::collections::HashSet<String> = wanted.iter().map(|f| f.0.clone()).collect();
    let present = working_files(dir)?;
    for i in 0..wanted.len() {
        let j = wanted.len() - 1 - i;
        atomic_write_text(
            &std::path::Path::new(dir).join(&wanted[j].0).to_string_lossy(),
            &wanted[j].1,
        )?;
    }
    for f in present {
        if !keep.contains(&f.0) {
            let extra = std::path::Path::new(dir).join(&f.0).to_string_lossy().into_owned();
            remove_file(&extra)?;
        }
    }
    set_current_take(dir, n)
}
