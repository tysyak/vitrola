use serde::{Deserialize, Serialize};

use crate::error::TaggingError;

use super::rate_limiter::RateLimiter;
use super::USER_AGENT;

const BASE_URL: &str = "https://musicbrainz.org/ws/2";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArtistCredit {
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MusicBrainzRecording {
    pub id: String,
    pub title: String,
    #[serde(default, rename = "artist-credit")]
    pub artist_credit: Vec<ArtistCredit>,
}

#[derive(Debug, Default, Deserialize)]
struct SearchResponse {
    #[serde(default)]
    recordings: Vec<MusicBrainzRecording>,
}

/// Cliente de MusicBrainz con rate limiting incorporado (module 6): nunca
/// hace más de 1 petición/segundo, sin importar cuántas llamadas
/// concurrentes se disparen desde el frontend.
pub struct MusicBrainzClient {
    http: reqwest::Client,
    limiter: RateLimiter,
}

impl MusicBrainzClient {
    pub fn new() -> Result<Self, TaggingError> {
        let http = reqwest::Client::builder().user_agent(USER_AGENT).build()?;
        Ok(Self {
            http,
            limiter: RateLimiter::one_per_second(),
        })
    }

    pub async fn search_recordings(
        &self,
        query: &str,
    ) -> Result<Vec<MusicBrainzRecording>, TaggingError> {
        self.limiter.acquire().await;
        let response = self
            .http
            .get(format!("{BASE_URL}/recording/"))
            .query(&[("query", query), ("fmt", "json")])
            .send()
            .await?
            .error_for_status()?;
        let parsed: SearchResponse = response.json().await?;
        Ok(parsed.recordings)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn client_builds_without_network_access() {
        assert!(MusicBrainzClient::new().is_ok());
    }

    // Prueba de integración real contra la API pública; se excluye del
    // `cargo test` normal (requiere red) y se corre a propósito con
    // `cargo test -- --ignored`.
    #[tokio::test]
    #[ignore]
    async fn search_recordings_hits_the_real_api() {
        let client = MusicBrainzClient::new().unwrap();
        let results = client.search_recordings("Another Brick in the Wall").await.unwrap();
        assert!(!results.is_empty());
    }
}
