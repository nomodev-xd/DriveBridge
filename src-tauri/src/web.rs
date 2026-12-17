use serde::{Deserialize, Serialize};
use std::time::Duration;
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

pub const REPOSITORY: &str = env!("CARGO_PKG_REPOSITORY");

#[derive(Serialize, Deserialize)]
pub struct Contributor {
    login: String,
    avatar_url: String,
    html_url: String,
    contributions: u32,
    #[serde(rename = "type", skip_serializing)]
    kind: String,
}

pub fn get(url: &str, token: Option<&str>) -> Option<String> {
    let mut request = ureq::get(url).header("User-Agent", "DriveBridge");
    if let Some(token) = token {
        request = request.header("Authorization", &format!("Bearer {token}"));
    }
    request
        .config()
        .tls_config(
            TlsConfig::builder()
                .provider(TlsProvider::NativeTls)
                .root_certs(RootCerts::PlatformVerifier)
                .build(),
        )
        .timeout_global(Some(Duration::from_secs(15)))
        .build()
        .call()
        .ok()?
        .body_mut()
        .read_to_string()
        .ok()
}

pub fn contributors() -> Option<Vec<Contributor>> {
    let repository = REPOSITORY.strip_prefix("https://github.com/")?;
    let url = format!("https://api.github.com/repos/{repository}/contributors?per_page=100");
    let list: Vec<Contributor> = serde_json::from_str(&get(&url, None)?).ok()?;
    Some(
        list.into_iter()
            .filter(|contributor| contributor.kind != "Bot")
            .collect(),
    )
}
