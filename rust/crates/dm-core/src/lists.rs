//! Named mod lists, shared as plain text with Nexus links.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::paths::GAME_DOMAIN;

const TITLE: &str = "Modfilade list: ";
/// A pasted text can be anything: stay readable.
const MAX_MODS: usize = 300;
const MAX_NAME: usize = 80;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ListMod {
    /// 0 when the mod does not come from Nexus.
    pub mod_id: u64,
    pub folder: String,
    pub name: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ModList {
    pub name: String,
    pub mods: Vec<ListMod>,
}

pub fn load(file: &Path) -> Vec<ModList> {
    std::fs::read_to_string(file)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

pub fn save(file: &Path, lists: &[ModList]) -> bool {
    file.parent().is_some_and(|dir| std::fs::create_dir_all(dir).is_ok())
        && serde_json::to_string(lists).is_ok_and(|json| std::fs::write(file, json).is_ok())
}

pub fn to_text(list: &ModList) -> String {
    let mut out = format!("{TITLE}{}\n", list.name);
    for m in &list.mods {
        out += &match m.mod_id {
            0 => format!("- {} (not from Nexus)\n", m.name),
            id => format!(
                "- {}: https://www.nexusmods.com/{GAME_DOMAIN}/mods/{id}\n",
                m.name
            ),
        };
    }
    out
}

fn tidy(text: &str) -> String {
    let marks = |c: char| c.is_whitespace() || "-*•:<>[]()".contains(c);
    text.trim_matches(marks).chars().take(MAX_NAME).collect()
}

/// Read a list from any text with Nexus links. None when it has no Defilade link.
pub fn from_text(text: &str) -> Option<ModList> {
    let link = format!("{GAME_DOMAIN}/mods/");
    let mut list = ModList::default();
    for line in text.lines() {
        let Some(at) = line.find(&link) else {
            if list.name.is_empty() && list.mods.is_empty() {
                list.name = tidy(line.trim().trim_start_matches(TITLE.trim_end()));
            }
            continue;
        };
        let digits = line[at + link.len()..].split(|c: char| !c.is_ascii_digit()).next();
        let Some(mod_id) = digits.and_then(|d| d.parse().ok()).filter(|id| *id != 0) else {
            continue;
        };
        if list.mods.len() == MAX_MODS || list.mods.iter().any(|m| m.mod_id == mod_id) {
            continue;
        }
        let name = tidy(line[..at].split("http").next().unwrap_or_default());
        list.mods.push(ListMod {
            mod_id,
            name: if name.is_empty() { format!("Mod {mod_id}") } else { name },
            folder: String::new(),
        });
    }
    if list.name.is_empty() {
        list.name = "Shared list".into();
    }
    (!list.mods.is_empty()).then_some(list)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_survives_being_shared() {
        let make = |mod_id, name: &str| ListMod { mod_id, name: name.into(), folder: String::new() };
        let list = ModList {
            name: "Friday war".into(),
            mods: vec![make(3, "DefiladeSE"), make(0, "My own"), make(5, "Brutal Gore")],
        };
        let back = from_text(&to_text(&list)).unwrap();
        assert_eq!(back.name, "Friday war");
        assert_eq!(back.mods, [make(3, "DefiladeSE"), make(5, "Brutal Gore")]);

        let post = "https://www.nexusmods.com/defilade/mods/203?tab=files\n* é https://nexusmods.com/defilade/mods/203\nskyrim/mods/9";
        let back = from_text(post).unwrap();
        assert_eq!((back.name.as_str(), back.mods), ("Shared list", vec![make(203, "Mod 203")]));
        assert_eq!(from_text("hello"), None);
        assert_eq!(from_text(""), None);
    }
}
