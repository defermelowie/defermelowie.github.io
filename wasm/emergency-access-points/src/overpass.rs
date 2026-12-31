//! Minimal Overpass API client.
use anyhow::{ensure, Context, Result};
use serde_json::Value;
use std::{thread, time::Duration};

const DEFAULT_URL: &str = "https://overpass-api.de/api/interpreter";
const USER_AGENT: &str = concat!(env!("CARGO_PKG_NAME"), "/", env!("CARGO_PKG_VERSION"));
const ATTEMPTS: u32 = 3;

/// Run a query and return the parsed JSON.
/// Set OVERPASS_URL to use another server.
pub fn run(query: &str) -> Result<Value> {
    let url = std::env::var("OVERPASS_URL").unwrap_or_else(|_| DEFAULT_URL.into());
    let client = reqwest::blocking::Client::builder()
        .user_agent(USER_AGENT)
        // a little longer than the [timeout:60] in the query
        .timeout(Duration::from_secs(90))
        .build()?;

    for attempt in 1..=ATTEMPTS {
        let res = client.post(&url).form(&[("data", query)]).send()
            .with_context(|| format!("contacting {url}"))?;
        let status = res.status();
        // 429 = too many requests, 504 = server busy: wait and try again
        if matches!(status.as_u16(), 429 | 504) && attempt < ATTEMPTS {
            let wait = 15 * u64::from(attempt);
            eprintln!("Overpass is busy ({status}), retrying in {wait} s");
            thread::sleep(Duration::from_secs(wait));
            continue;
        }
        let body = res.text()?;
        ensure!(status.is_success(), "Overpass returned {status}: {}",
            body.chars().take(500).collect::<String>());
        return serde_json::from_str(&body).context("Overpass did not return JSON");
    }
    unreachable!("the last attempt always returns")
}
