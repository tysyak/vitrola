use crate::error::TaggingError;

use super::rate_limiter::RateLimiter;
use super::USER_AGENT;

const BASE_URL: &str = "https://coverartarchive.org";

/// Cliente de Cover Art Archive (module 6): portadas en alta resolución
/// asociadas a un release de MusicBrainz, con el mismo rate limiting de
/// 1 req/seg que su normativa de uso comparte con MusicBrainz.
pub struct CoverArtArchiveClient {
    http: reqwest::Client,
    limiter: RateLimiter,
}

impl CoverArtArchiveClient {
    pub fn new() -> Result<Self, TaggingError> {
        let http = reqwest::Client::builder().user_agent(USER_AGENT).build()?;
        Ok(Self {
            http,
            limiter: RateLimiter::one_per_second(),
        })
    }

    pub async fn fetch_front_cover(&self, release_mbid: &str) -> Result<Vec<u8>, TaggingError> {
        self.limiter.acquire().await;
        let bytes = self
            .http
            .get(format!("{BASE_URL}/release/{release_mbid}/front"))
            .send()
            .await?
            .error_for_status()?
            .bytes()
            .await?;
        Ok(bytes.to_vec())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn client_builds_without_network_access() {
        assert!(CoverArtArchiveClient::new().is_ok());
    }

    #[tokio::test]
    #[ignore]
    async fn fetch_front_cover_hits_the_real_api() {
        // MBID conocido y estable del release "The Wall" de Pink Floyd.
        let client = CoverArtArchiveClient::new().unwrap();
        let cover = client
            .fetch_front_cover("53e7bb59-1a19-4f0a-8b30-0d84c6f2f88d")
            .await
            .unwrap();
        assert!(!cover.is_empty());
    }
}
