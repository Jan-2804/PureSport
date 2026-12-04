pub mod espn;
pub mod jolpica_f1;
pub mod openligadb;

use std::sync::OnceLock;
use std::time::Duration;

use chrono::{DateTime, Datelike, Utc};

static HTTP_CLIENT: OnceLock<Result<reqwest::Client, String>> = OnceLock::new();

pub fn current_football_season_year(now: DateTime<Utc>) -> i32 {
    if now.month() >= 7 {
        now.year()
    } else {
        now.year() - 1
    }
}

pub fn http_client() -> Result<&'static reqwest::Client, String> {
    let res = HTTP_CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .user_agent("PureSport/1.0")
            .timeout(Duration::from_secs(15))
            .build()
            .map_err(|e| e.to_string())
    });
    res.as_ref().map_err(|e| e.clone())
}

pub async fn fetch_text(url: &str) -> Result<String, String> {
    let client = http_client()?;
    let resp = client.get(url).send().await.map_err(|e| e.to_string())?;
    let resp = resp.error_for_status().map_err(|e| e.to_string())?;
    resp.text().await.map_err(|e| e.to_string())
}
