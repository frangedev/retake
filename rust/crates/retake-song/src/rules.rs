use serde::{Deserialize, Serialize};

use crate::error::{problem, SongError};
use crate::files::{file_exists, read_json, write_json};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Rule {
    pub sentence: String,
    pub measurement: Option<String>,
    pub limit: Option<f64>,
    #[serde(default = "default_on")]
    pub on: bool,
}

fn default_on() -> bool {
    true
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Rules {
    pub rules: Vec<Rule>,
}

pub fn rules_path(dir: &str) -> String {
    std::path::Path::new(dir)
        .join("rules.json")
        .to_string_lossy()
        .into_owned()
}

pub fn load_rules(dir: &str) -> Result<Rules, SongError> {
    let path = rules_path(dir);
    if !file_exists(&path) {
        return Ok(Rules { rules: Vec::new() });
    }
    read_json(&path)
}

pub fn save_rules(dir: &str, rules: &Rules) -> Result<(), SongError> {
    for i in 0..rules.rules.len() {
        if rules.rules[i].sentence.trim().is_empty() {
            return Err(problem(
                &rules_path(dir),
                &format!("rules[{i}].sentence"),
                "a rule needs a sentence",
            ));
        }
    }
    write_json(&rules_path(dir), rules)
}
