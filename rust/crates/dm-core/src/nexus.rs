//! Nexus Mods v3 API client for the Defilade Mod Manager.
//! The API key is never included in an error or a log line.

use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;

use reqwest::blocking::{Client, RequestBuilder, Response};
use reqwest::header::HeaderValue;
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

/// `GET /games/{domain}/mod-file-versions/{game_scoped_id}/download-link`.
/// Uses the *version's* game_scoped_id. A 403 here means the account must
/// download from the website; the UI offers manual import instead.
pub fn download_link(game_scoped_id: u64, api_key: &str) -> Result<String, NexusError> {
    let url =
        format!("{NEXUS_BASE}/games/{GAME_DOMAIN}/mod-file-versions/{game_scoped_id}/download-link");
    parse_links(send_json(get(&url, api_key)?)?)
}

/// Other v3 endpoints wrap their payload in `data`: accept both shapes.
fn parse_links(mut body: serde_json::Value) -> Result<String, NexusError> {
    if body.get("data").is_some() {
        body = body["data"].take();
    }
    let parsed = serde_json::from_value(body).map_err(|e| NexusError::Decode {
        detail: e.to_string(),
    })?;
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
    fn download_links_response_decodes_and_picks_first_link() {
        let parsed: DownloadLinksResponse = serde_json::from_str(LINKS_JSON).unwrap();
        assert_eq!(parsed.links.len(), 1);
        assert_eq!(parsed.links[0].domain_name, "cdn");
        assert_eq!(parsed.links[0].file_name, "DefiladeSE.zip");
        assert_eq!(
            link_from(parsed).unwrap(),
            "https://example.invalid/dl/DefiladeSE.zip"
        );
        let bare: serde_json::Value = serde_json::from_str(LINKS_JSON).unwrap();
        let wrapped = serde_json::json!({ "data": bare.clone() });
        assert_eq!(parse_links(wrapped), parse_links(bare));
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
