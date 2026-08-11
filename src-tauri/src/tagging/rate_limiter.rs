use std::num::NonZeroU32;

use governor::clock::DefaultClock;
use governor::state::{InMemoryState, NotKeyed};
use governor::{Quota, RateLimiter as GovernorLimiter};

/// Limitador de tasa para las APIs de MusicBrainz / Cover Art Archive:
/// su normativa de uso exige no superar 1 petición por segundo, so pena de
/// baneo de IP.
pub struct RateLimiter {
    inner: GovernorLimiter<NotKeyed, InMemoryState, DefaultClock>,
}

impl RateLimiter {
    pub fn one_per_second() -> Self {
        let quota = Quota::per_second(NonZeroU32::new(1).expect("1 no es cero"));
        Self {
            inner: GovernorLimiter::direct(quota),
        }
    }

    /// Espera hasta que haya cupo disponible antes de continuar.
    pub async fn acquire(&self) {
        self.inner.until_ready().await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    #[tokio::test]
    async fn throttles_the_second_call_to_roughly_one_second() {
        let limiter = RateLimiter::one_per_second();
        let start = Instant::now();
        limiter.acquire().await;
        limiter.acquire().await;
        assert!(
            start.elapsed() >= Duration::from_millis(800),
            "la segunda llamada debería esperar ~1s, tardó {:?}",
            start.elapsed()
        );
    }
}
