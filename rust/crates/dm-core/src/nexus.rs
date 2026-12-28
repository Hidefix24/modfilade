//! Nexus Mods v3 API client for the Defilade Mod Manager.
//! The API key is never included in an error or a log line.

use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;

use reqwest::blocking::{Client, RequestBuilder, Response};
use reqwest::header::{HeaderValue, CONTENT_TYPE};
use serde::de::DeserializeOwned;
use serde::Deserialize;

use crate::paths::GAME_DOMAIN;

pub const NEXUS_BASE: &str = "https://api.nexusmods.com/v3";

/// A Nexus failure, in plain language for the UI. The API key is never included.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NexusError {
    Http {
        status: u16,
        detail: String,
    },
    Network {
        detail: String,
    },
    Decode {
        detail: String,
    },
    NoLink,
}

pub fn describe_nexus(err: &NexusError) -> String {
    match err {
        // A 403 on download-link means the account needs a website-generated
        // download key; the UI offers the Nexus page and manual import instead.
        NexusError::Http { status: 403, .. } => {
            "Nexus refused the download (403): this account must download from the website and needs a website-generated download key. Open the Nexus page, download the file, then import it.".to_string()
        }
        NexusError::Http { status, detail } => format!("Nexus error {status}: {detail}"),
        NexusError::Network { detail } => format!("Network problem: {detail}"),
        NexusError::Decode { detail } => {
            format!("Nexus answered something unexpected: {detail}")
        }
        NexusError::NoLink => "Nexus did not return a download link.".to_string(),
    }
}

// Shapes match the live API (verified 2026-12-28): every response wraps
// payloads in `data`, ids are strings, nested `author`/`category` objects.
// Unknown fields are ignored by the decoder.

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct SearchAuthor {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct SearchCategory {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct SearchMod {
    pub id: String,
    pub game_scoped_id: String,
    pub name: String,
    pub summary: String,
    pub version: String,
    pub author: SearchAuthor,
    pub category: SearchCategory,
    pub endorsements: u64,
    pub downloads: u64,
    #[serde(default)]
    pub game_scoped_id_int: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct SearchData {
    pub mods: Vec<SearchMod>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct SearchResponse {
    pub data: SearchData,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct ModMainFileVersion {
    pub id: String,
    pub game_scoped_id: String,
    pub is_primary: bool,
    pub supports_mod_managers: bool,
    pub count: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct ModStats {
    pub downloads: u64,
    pub endorsements: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct ModDetailData {
    pub id: String,
    pub game_scoped_id: String,
    pub name: String,
    pub version: String,
    pub author: String,
    pub stats: ModStats,
    pub main_file_version: ModMainFileVersion,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct ModDetailResponse {
    pub data: ModDetailData,
}

/// One downloadable version of a mod file. `game_scoped_id` is the id used
/// by the download-link endpoint; it is the version's id, not the mod's or file's.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct ModFileVersion {
    pub id: u64,
    pub game_scoped_id: u64,
    pub version: String,
    pub file_name: String,
    pub file_size: u64,
    pub is_primary: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct ModFileVersionsResponse {
    pub versions: Vec<ModFileVersion>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct DownloadLink {
    pub url: String,
    pub domain_name: String,
    pub file_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct DownloadLinksResponse {
    pub links: Vec<DownloadLink>,
}

fn client() -> Result<Client, NexusError> {
    Client::builder().build().map_err(network_error)
}

fn network_error(err: reqwest::Error) -> NexusError {
    NexusError::Network {
        detail: err.to_string(),
    }
}

fn with_key(req: RequestBuilder, api_key: &str) -> Result<RequestBuilder, NexusError> {
    // Keys pasted from the Nexus site sometimes carry a trailing \r/\n.
    // HeaderValue rejects those bytes, so trim and drop CR/LF first.
    let cleaned: String = api_key.trim().chars().filter(|c| *c != '\r' && *c != '\n').collect();
    if cleaned.is_empty() {
        return Ok(req);
    }
    let value = HeaderValue::from_str(&cleaned).map_err(|_| NexusError::Network {
        detail: "the API key contains characters Nexus rejects".to_string(),
    })?;
    Ok(req.header("apikey", value))
}

fn get(url: &str, api_key: &str) -> Result<RequestBuilder, NexusError> {
    with_key(client()?.get(url), api_key)
}

fn status_error(resp: Response) -> NexusError {
    let status = resp.status().as_u16();
    let body = resp.text().unwrap_or_default();
    let detail: String = body.trim().chars().take(300).collect();
    NexusError::Http {
        status,
        detail: if detail.is_empty() {
            "request refused".to_string()
        } else {
            detail
        },
    }
}

fn send_json<T: DeserializeOwned>(req: RequestBuilder) -> Result<T, NexusError> {
    let resp = req.send().map_err(network_error)?;
    if !resp.status().is_success() {
        return Err(status_error(resp));
    }
    let body = resp.text().map_err(network_error)?;
    serde_json::from_str(&body).map_err(|e| NexusError::Decode {
        detail: e.to_string(),
    })
}

/// `POST /mods/search` with only a query. The live API rejects extra
/// fields (422); the game filter is applied client-side on `game_id`.
/// Works without an API key; the key is attached when one is known.
pub fn search(query: &str, api_key: &str) -> Result<Vec<SearchMod>, NexusError> {
    let body = serde_json::json!({ "query": query }).to_string();
    let req = client()?
        .post(format!("{NEXUS_BASE}/mods/search"))
        .header(CONTENT_TYPE, "application/json")
        .body(body);
    let parsed: SearchResponse = send_json(with_key(req, api_key)?)?;
    Ok(parsed.data.mods)
}

/// `GET /games/{domain}/mods/{game_scoped_id}` — mod details, including
/// the primary file version (the download target).
pub fn mod_detail(game_scoped_id: u64, api_key: &str) -> Result<ModDetailData, NexusError> {
    let url = format!("{NEXUS_BASE}/games/{GAME_DOMAIN}/mods/{game_scoped_id}");
    let parsed: ModDetailResponse = send_json(get(&url, api_key)?)?;
    Ok(parsed.data)
}

/// `GET /mod-files/{file_id}/versions` — downloadable versions of one file.
pub fn file_versions(file_id: u64, api_key: &str) -> Result<Vec<ModFileVersion>, NexusError> {
    let url = format!("{NEXUS_BASE}/mod-files/{file_id}/versions");
    let parsed: ModFileVersionsResponse = send_json(get(&url, api_key)?)?;
    Ok(parsed.versions)
}

/// `GET /games/{domain}/mod-file-versions/{game_scoped_id}/download-link`.
/// Uses the *version's* game_scoped_id. A 403 here means the account must
/// download from the website; the UI offers manual import instead.
pub fn download_link(game_scoped_id: u64, api_key: &str) -> Result<String, NexusError> {
    let url =
        format!("{NEXUS_BASE}/games/{GAME_DOMAIN}/mod-file-versions/{game_scoped_id}/download-link");
    let parsed: DownloadLinksResponse = send_json(get(&url, api_key)?)?;
    link_from(parsed)
}

fn link_from(resp: DownloadLinksResponse) -> Result<String, NexusError> {
    resp.links
        .into_iter()
        .next()
        .map(|link| link.url)
        .ok_or(NexusError::NoLink)
}

/// Download `url` into `dest`, streaming chunks to disk. On any failure the
/// partial file is removed; the caller decides what to show.
pub fn download_to_file(url: &str, dest: impl AsRef<Path>) -> Result<u64, NexusError> {
    let dest = dest.as_ref();
    // No total timeout: a mod download may take longer than a request.
    let client = Client::builder()
        .timeout(None)
        .build()
        .map_err(network_error)?;
    let resp = client.get(url).send().map_err(network_error)?;
    let status = resp.status();
    if !status.is_success() {
        return Err(NexusError::Http {
            status: status.as_u16(),
            detail: "download refused".to_string(),
        });
    }
    let result = stream_to_file(resp, dest);
    if result.is_err() {
        let _ = std::fs::remove_file(dest);
    }
    result
}

fn stream_to_file(mut resp: Response, dest: &Path) -> Result<u64, NexusError> {
    let mut file = File::create(dest).map_err(|e| NexusError::Network {
        detail: format!("could not write {}: {e}", dest.display()),
    })?;
    let mut buf = [0u8; 65536];
    let mut total: u64 = 0;
    loop {
        let n = resp.read(&mut buf).map_err(|e| NexusError::Network {
            detail: e.to_string(),
        })?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n]).map_err(|e| NexusError::Network {
            detail: format!("could not write {}: {e}", dest.display()),
        })?;
        total += n as u64;
    }
    Ok(total)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SEARCH_JSON: &str = r##"{
      "data": {
        "mods": [
          {
            "id": "12345",
            "game_scoped_id": "67890",
            "name": "DefiladeSE",
            "summary": "Script extender for Defilade.",
            "version": "1.2.3",
            "author": { "id": "77", "name": "someone", "avatar": "https://example.invalid/a.png" },
            "category": { "id": "9", "name": "Utilities", "color": "#ffffff" },
            "endorsements": 42,
            "downloads": 1000,
            "extra_field": { "nested": true }
          }
        ],
        "total_count": 1,
        "facets": []
      },
      "meta": { "version": "v3" }
    }"##;

    const DETAIL_JSON: &str = r#"{
      "data": {
        "id": "12345",
        "game_scoped_id": "67890",
        "name": "DefiladeSE",
        "version": "1.2.3",
        "author": "someone",
        "status": "published",
        "stats": { "downloads": 1000, "endorsements": 42, "views": 5 },
        "main_file_version": {
          "id": "111",
          "game_scoped_id": "222",
          "is_primary": true,
          "supports_mod_managers": true,
          "count": 0,
          "file_name": "DefiladeSE.zip"
        },
        "unknown": null
      },
      "meta": {}
    }"#;

    const VERSIONS_JSON: &str = r#"{
      "versions": [
        {
          "id": 111,
          "game_scoped_id": 222,
          "version": "1.2.3",
          "file_name": "DefiladeSE.zip",
          "file_size": 1048576,
          "is_primary": true,
          "extra": 1
        },
        {
          "id": 112,
          "game_scoped_id": 223,
          "version": "1.2.2",
          "file_name": "DefiladeSE-old.zip",
          "file_size": 900000,
          "is_primary": false
        }
      ],
      "file_id": 333
    }"#;

    const LINKS_JSON: &str = r#"{
      "links": [
        {
          "url": "https://example.invalid/dl/DefiladeSE.zip",
          "domain_name": "cdn",
          "file_name": "DefiladeSE.zip",
          "extra": true
        }
      ]
    }"#;

    #[test]
    fn search_response_decodes() {
        let parsed: SearchResponse = serde_json::from_str(SEARCH_JSON).unwrap();
        assert_eq!(parsed.data.mods.len(), 1);
        let m = &parsed.data.mods[0];
        assert_eq!(m.id, "12345");
        assert_eq!(m.game_scoped_id, "67890");
        assert_eq!(m.name, "DefiladeSE");
        assert_eq!(m.summary, "Script extender for Defilade.");
        assert_eq!(m.version, "1.2.3");
        assert_eq!(
            m.author,
            SearchAuthor {
                id: "77".to_string(),
                name: "someone".to_string()
            }
        );
        assert_eq!(
            m.category,
            SearchCategory {
                id: "9".to_string(),
                name: "Utilities".to_string()
            }
        );
        assert_eq!(m.endorsements, 42);
        assert_eq!(m.downloads, 1000);
        assert_eq!(m.game_scoped_id_int, 0);
    }

    #[test]
    fn mod_detail_response_decodes() {
        let parsed: ModDetailResponse = serde_json::from_str(DETAIL_JSON).unwrap();
        let d = parsed.data;
        assert_eq!(d.id, "12345");
        assert_eq!(d.game_scoped_id, "67890");
        assert_eq!(d.name, "DefiladeSE");
        assert_eq!(d.version, "1.2.3");
        assert_eq!(d.author, "someone");
        assert_eq!(
            d.stats,
            ModStats {
                downloads: 1000,
                endorsements: 42
            }
        );
        assert_eq!(
            d.main_file_version,
            ModMainFileVersion {
                id: "111".to_string(),
                game_scoped_id: "222".to_string(),
                is_primary: true,
                supports_mod_managers: true,
                count: 0,
            }
        );
    }

    #[test]
    fn file_versions_response_decodes() {
        let parsed: ModFileVersionsResponse = serde_json::from_str(VERSIONS_JSON).unwrap();
        assert_eq!(parsed.versions.len(), 2);
        assert_eq!(
            parsed.versions[0],
            ModFileVersion {
                id: 111,
                game_scoped_id: 222,
                version: "1.2.3".to_string(),
                file_name: "DefiladeSE.zip".to_string(),
                file_size: 1048576,
                is_primary: true,
            }
        );
        assert_eq!(
            parsed.versions[1],
            ModFileVersion {
                id: 112,
                game_scoped_id: 223,
                version: "1.2.2".to_string(),
                file_name: "DefiladeSE-old.zip".to_string(),
                file_size: 900000,
                is_primary: false,
            }
        );
    }

    #[test]
    fn download_links_response_decodes_and_picks_first_link() {
        let parsed: DownloadLinksResponse = serde_json::from_str(LINKS_JSON).unwrap();
        assert_eq!(parsed.links.len(), 1);
        assert_eq!(parsed.links[0].domain_name, "cdn");
        assert_eq!(parsed.links[0].file_name, "DefiladeSE.zip");
        assert_eq!(
            link_from(parsed).unwrap(),
            "https://example.invalid/dl/DefiladeSE.zip"
        );
        assert_eq!(
            link_from(DownloadLinksResponse { links: vec![] }),
            Err(NexusError::NoLink)
        );
    }

    #[test]
    fn describe_nexus_403_mentions_website_download_key() {
        let msg = describe_nexus(&NexusError::Http {
            status: 403,
            detail: "Forbidden".to_string(),
        });
        let lower = msg.to_lowercase();
        assert!(lower.contains("403"), "{msg}");
        assert!(lower.contains("website"), "{msg}");
        assert!(lower.contains("download key"), "{msg}");
    }
}
