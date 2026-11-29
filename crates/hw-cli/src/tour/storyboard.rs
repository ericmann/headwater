// SPDX-License-Identifier: Apache-2.0

//! The storyboard file: `[placeholders]` and an ordered list of `[[scene]]` tables.

use std::collections::BTreeMap;

/// Where the value behind a `{name}` in narration comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Placeholder {
    /// The value column of a claim in `docs/CLAIMS.md`.
    Claim(String),
    /// A named measurement a scenario prints.
    Measured { scenario: String, measured: String },
}

/// One thing a scene puts on screen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Show {
    /// A numbered assertion of a scenario transcript.
    Transcript(String),
    /// A benchmark key.
    Bench(String),
    /// A numbered section of a file.
    File { file: String, section: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Scene {
    pub id: String,
    pub title: String,
    pub narration: String,
    pub claims: Vec<String>,
    pub shows: Vec<Show>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Storyboard {
    pub placeholders: BTreeMap<String, Placeholder>,
    pub scenes: Vec<Scene>,
}

fn string_of(t: &toml::Table, key: &str) -> Option<String> {
    t.get(key).and_then(toml::Value::as_str).map(str::to_string)
}

fn parse_placeholder(name: &str, v: &toml::Value) -> Result<Placeholder, String> {
    let t = v
        .as_table()
        .ok_or_else(|| format!("placeholder {name} is not a table"))?;
    match (
        string_of(t, "claim"),
        string_of(t, "scenario"),
        string_of(t, "measured"),
    ) {
        (Some(claim), None, None) => Ok(Placeholder::Claim(claim)),
        (None, Some(scenario), Some(measured)) => Ok(Placeholder::Measured { scenario, measured }),
        _ => Err(format!(
            "placeholder {name} is neither {{ claim }} nor {{ scenario, measured }}"
        )),
    }
}

fn parse_show(scene: &str, v: &toml::Value) -> Result<Show, String> {
    let t = v
        .as_table()
        .ok_or_else(|| format!("scene {scene}: a shows entry is not a table"))?;
    match (
        string_of(t, "transcript"),
        string_of(t, "bench"),
        string_of(t, "file"),
        string_of(t, "section"),
    ) {
        (Some(a), None, None, None) => Ok(Show::Transcript(a)),
        (None, Some(k), None, None) => Ok(Show::Bench(k)),
        (None, None, Some(file), Some(section)) => Ok(Show::File { file, section }),
        _ => Err(format!(
            "scene {scene}: a shows entry must be one of transcript, bench, or file with section"
        )),
    }
}

fn parse_scene(index: usize, v: &toml::Value) -> Result<Scene, String> {
    let t = v
        .as_table()
        .ok_or_else(|| format!("scene number {} is not a table", index + 1))?;
    let id = string_of(t, "id").ok_or_else(|| format!("scene number {} has no id", index + 1))?;
    let need = |key: &str| string_of(t, key).ok_or_else(|| format!("scene {id}: no {key}"));
    let list = |key: &str| -> Result<Vec<toml::Value>, String> {
        match t.get(key) {
            None => Ok(Vec::new()),
            Some(toml::Value::Array(a)) => Ok(a.clone()),
            Some(_) => Err(format!("scene {id}: {key} is not a list")),
        }
    };
    let claims = list("claims")?
        .iter()
        .map(|c| {
            c.as_str()
                .map(str::to_string)
                .ok_or_else(|| format!("scene {id}: a claim id is not a string"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let shows = list("shows")?
        .iter()
        .map(|s| parse_show(&id, s))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Scene {
        title: need("title")?,
        narration: need("narration")?,
        claims,
        shows,
        id,
    })
}

/// Parse a storyboard. The error names what is wrong and, where there is one, the scene.
pub fn parse(text: &str) -> Result<Storyboard, String> {
    let table: toml::Table = text.parse().map_err(|e| format!("not valid TOML: {e}"))?;
    let mut board = Storyboard::default();
    if let Some(p) = table.get("placeholders") {
        let p = p
            .as_table()
            .ok_or_else(|| "placeholders is not a table".to_string())?;
        for (name, v) in p {
            board
                .placeholders
                .insert(name.clone(), parse_placeholder(name, v)?);
        }
    }
    match table.get("scene") {
        Some(toml::Value::Array(scenes)) => {
            for (i, s) in scenes.iter().enumerate() {
                board.scenes.push(parse_scene(i, s)?);
            }
        }
        _ => return Err("no [[scene]] tables".to_string()),
    }
    Ok(board)
}
