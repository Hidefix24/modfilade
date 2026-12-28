//! The full Defilade catalogue (one public GraphQL call, no API key), the
//! files of one mod, and the picture cache.

use std::collections::hash_map::DefaultHasher;
use std::fs;
use std::hash::{Hash, Hasher};
use std::io::Read;
use std::path::PathBuf;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::nexus::NexusError;
use crate::paths::{GAME_DOMAIN, GAME_ID};
use crate::store::data_dir;

const GRAPHQL: &str = "https://api.nexusmods.com/v2/graphql";
/// Nexus returns at most 80 mods per page, whatever is asked.
const PAGE: usize = 80;
const MAX_IMAGE_BYTES: u64 = 16 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Category {
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogMod {
    pub mod_id: u64,
    pub name: String,
    #[serde(default)]
    pub summary: Option<String>,
    #[serde(default)]
    pub version: Option<String>,
    #[serde(default)]
    pub author: Option<String>,
    #[serde(default)]
    pub downloads: u64,
    #[serde(default)]
    pub endorsements: u64,
    /// In kilobytes, as Nexus reports it.
    #[serde(default)]
    pub file_size: Option<u64>,
    pub updated_at: String,
    #[serde(default)]
    pub adult_content: bool,
    #[serde(default)]
    pub thumbnail_url: Option<String>,
    #[serde(default)]
    pub thumbnail_large_url: Option<String>,
    #[serde(default)]
    pub thumbnail_blurred_url: Option<String>,
    #[serde(default)]
    pub mod_category: Option<Category>,
}

impl CatalogMod {
    /// Picture to show; adult mods only ever get Nexus's blurred version.
    pub fn picture(&self, large: bool) -> Option<&str> {
        if self.adult_content {
            return self.thumbnail_blurred_url.as_deref();
        }
        let big = self.thumbnail_large_url.as_deref().filter(|_| large);
        big.or(self.thumbnail_url.as_deref())
            .filter(|u| !u.is_empty())
    }

    pub fn category(&self) -> &str {
        self.mod_category.as_ref().map_or("Other", |c| &c.name)
    }

    pub fn bytes(&self) -> u64 {
        self.file_size.unwrap_or(0) * 1024
    }

    /// Every word of `query` must appear in the name, author, category or summary.
    pub fn matches(&self, query: &str) -> bool {
        let hay = format!(
            "{} {} {} {}",
            self.name,
            self.author.as_deref().unwrap_or(""),
            self.category(),
            self.summary.as_deref().unwrap_or("")
        )
        .to_lowercase();
        query
            .to_lowercase()
            .split_whitespace()
            .all(|word| hay.contains(word))
    }
}

/// One downloadable file. `file_id` is the id the download-link endpoint takes.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogFile {
    pub file_id: u64,
    pub name: String,
    #[serde(default)]
    pub version: Option<String>,
    #[serde(default)]
    pub category: Option<String>,
    #[serde(default)]
    pub size_in_bytes: Option<String>,
    #[serde(default)]
    pub date: u64,
    /// 1 on the file the author marked as the one to download.
    #[serde(default)]
    pub primary: u8,
}

impl CatalogFile {
    pub fn bytes(&self) -> u64 {
        self.size_in_bytes
            .as_deref()
            .and_then(|s| s.parse().ok())
            .unwrap_or(0)
    }

    pub fn is_main(&self) -> bool {
        self.category.as_deref() == Some("MAIN")
    }
}

fn decode_error(err: impl ToString) -> NexusError {
    NexusError::Decode {
        detail: err.to_string(),
    }
}

fn network_error(err: impl ToString) -> NexusError {
    NexusError::Network {
        detail: err.to_string(),
    }
}

fn client() -> Result<reqwest::blocking::Client, NexusError> {
    reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(network_error)
}

fn graphql(query: String) -> Result<String, NexusError> {
    let resp = client()?
        .post(GRAPHQL)
        .header("content-type", "application/json")
        .body(serde_json::json!({ "query": query }).to_string())
        .send()
        .map_err(network_error)?;
    let status = resp.status();
    let body = resp.text().map_err(network_error)?;
    if !status.is_success() {
        return Err(NexusError::Http {
            status: status.as_u16(),
            detail: body.chars().take(300).collect(),
        });
    }
    Ok(body)
}

/// The `data` object, or the server's own message when the query was refused.
fn parse_data(body: &str) -> Result<serde_json::Value, NexusError> {
    let mut root: serde_json::Value = serde_json::from_str(body).map_err(decode_error)?;
    if let Some(message) = root["errors"][0]["message"].as_str() {
        return Err(decode_error(message));
    }
    Ok(root["data"].take())
}

/// One page of mods, and how many exist in total.
fn parse_mods(body: &str) -> Result<(Vec<CatalogMod>, usize), NexusError> {
    let mut data = parse_data(body)?;
    let total = data["mods"]["totalCount"].as_u64().unwrap_or(0) as usize;
    let mods = serde_json::from_value(data["mods"]["nodes"].take()).map_err(decode_error)?;
    Ok((mods, total))
}

fn parse_files(body: &str) -> Result<Vec<CatalogFile>, NexusError> {
    let mut files: Vec<CatalogFile> =
        serde_json::from_value(parse_data(body)?["modFiles"].take()).map_err(decode_error)?;
    files.retain(|f| {
        !matches!(
            f.category.as_deref(),
            Some("ARCHIVED" | "OLD_VERSION" | "REMOVED")
        )
    });
    files.sort_by_key(|f| (f.primary == 0, !f.is_main(), std::cmp::Reverse(f.date)));
    Ok(files)
}

fn cache_dir() -> PathBuf {
    PathBuf::from(data_dir()).join("cache")
}

fn cache_write(name: &str, bytes: &[u8]) {
    let dir = cache_dir();
    if fs::create_dir_all(&dir).is_ok() {
        let _ = fs::write(dir.join(name), bytes);
    }
}

fn load_page(offset: usize) -> Result<(Vec<CatalogMod>, usize), NexusError> {
    parse_mods(&graphql(format!(
        "{{ mods(filter:{{gameDomainName:[{{value:\"{GAME_DOMAIN}\"}}]}}, \
         sort:[{{createdAt:{{direction:ASC}}}}], offset:{offset}, count:{PAGE}){{ totalCount nodes{{ modId name \
         summary version author downloads endorsements fileSize updatedAt adultContent thumbnailUrl \
         thumbnailLargeUrl thumbnailBlurredUrl modCategory{{name}} }} }} }}"
    ))?)
}

fn load_all() -> Result<Vec<CatalogMod>, NexusError> {
    let mut mods = Vec::new();
    loop {
        let (page, total) = load_page(mods.len())?;
        let last = page.is_empty();
        mods.extend(page);
        if last || mods.len() >= total {
            return Ok(mods);
        }
    }
}

/// Every Defilade mod. The bool is true when Nexus was unreachable and the
/// last saved catalogue is returned instead.
pub fn load() -> Result<(Vec<CatalogMod>, bool), NexusError> {
    match load_all() {
        Ok(mods) => {
            if let Ok(json) = serde_json::to_vec(&mods) {
                cache_write("catalog.json", &json);
            }
            Ok((mods, false))
        }
        Err(err) => fs::read(cache_dir().join("catalog.json"))
            .ok()
            .and_then(|json| serde_json::from_slice(&json).ok())
            .map(|mods| (mods, true))
            .ok_or(err),
    }
}

/// Current files of one mod: the primary file, other main files, then the rest, newest first.
pub fn files(mod_id: u64) -> Result<Vec<CatalogFile>, NexusError> {
    parse_files(&graphql(format!(
        "{{ modFiles(modId:{mod_id}, gameId:{GAME_ID}){{ fileId name version category sizeInBytes date primary }} }}"
    ))?)
}

/// Picture bytes, from disk when already seen.
pub fn image_bytes(url: &str) -> Option<Vec<u8>> {
    let mut hasher = DefaultHasher::new();
    url.hash(&mut hasher);
    let name = format!("{:016x}.img", hasher.finish());
    if let Ok(bytes) = fs::read(cache_dir().join(&name)) {
        return Some(bytes);
    }
    let resp = client().ok()?.get(url).send().ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let mut bytes = Vec::new();
    resp.take(MAX_IMAGE_BYTES).read_to_end(&mut bytes).ok()?;
    cache_write(&name, &bytes);
    Some(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MODS: &str = r#"{"data":{"mods":{"totalCount":293,"nodes":[{"modId":203,"name":"The Undead - Zombie Mod","summary":null,"version":"1","author":"Ann","downloads":5,"endorsements":1,"fileSize":86,"createdAt":"2026-12-03T10:48:47Z","updatedAt":"2026-12-25T17:14:21Z","adultContent":true,"thumbnailUrl":"t","thumbnailLargeUrl":"l","thumbnailBlurredUrl":"b","modCategory":{"name":"Gameplay"}}]}}}"#;

    #[test]
    fn mods_decode_and_match_every_word() {
        let m = parse_mods(MODS).unwrap().0.remove(0);
        assert_eq!(parse_mods(MODS).unwrap().1, 293);
        assert_eq!(m.bytes(), 86 * 1024);
        assert!(m.matches("zombie ANN"));
        assert!(!m.matches("zombie tank"));
        assert!(m.matches(""));
    }

    #[test]
    fn adult_mods_only_show_the_blurred_picture() {
        let mut m = parse_mods(MODS).unwrap().0.remove(0);
        assert_eq!(m.picture(true), Some("b"));
        m.adult_content = false;
        assert_eq!(m.picture(true), Some("l"));
        assert_eq!(m.picture(false), Some("t"));
    }

    #[test]
    fn files_drop_old_versions_and_put_primary_first() {
        let body = r#"{"data":{"modFiles":[
            {"fileId":1,"name":"old","category":"ARCHIVED","sizeInBytes":"9","date":9},
            {"fileId":2,"name":"extra","category":"OPTIONAL","sizeInBytes":"9","date":8},
            {"fileId":4,"name":"demo","category":"MAIN","sizeInBytes":"9","date":9},
            {"fileId":3,"name":"main","category":"MAIN","sizeInBytes":"1024","date":7,"primary":1}]}}"#;
        let files = parse_files(body).unwrap();
        let ids: Vec<u64> = files.iter().map(|f| f.file_id).collect();
        assert_eq!(ids, [3, 4, 2]);
        assert_eq!(files[0].bytes(), 1024);
    }

    #[test]
    fn graphql_errors_are_reported_not_empty() {
        let refused = parse_mods(r#"{"errors":[{"message":"too complex"}],"data":null}"#);
        assert_eq!(refused, Err(decode_error("too complex")));
    }
}
