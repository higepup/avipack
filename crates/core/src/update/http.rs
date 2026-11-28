//! The HTTP layer of the updater, behind a trait so tests can run against a local mock server.

use std::io::Read;
use std::time::Duration;

use super::UpdateError;
use crate::identity;

/// A blocking HTTP GET. The only network access the app has goes through this trait.
pub trait HttpClient {
    /// Fetches `url` and returns the body. A non-2xx status is [`UpdateError::Http`]; a body larger than
    /// `max_bytes` is [`UpdateError::TooLarge`] (the rest is not read).
    fn get(&self, url: &str, accept: &str, max_bytes: u64) -> Result<Vec<u8>, UpdateError>;
}

/// The real client ([`ureq`], rustls with the bundled web PKI roots).
pub struct UreqClient {
    agent: ureq::Agent,
    https_only: bool,
}

impl UreqClient {
    /// Client for real update checks: HTTPS only, also for redirects.
    pub fn new() -> Self {
        Self::build(true)
    }

    /// Client that also allows plain HTTP, for tests against a local server only.
    pub fn allowing_http() -> Self {
        Self::build(false)
    }

    fn build(https_only: bool) -> Self {
        let agent = ureq::AgentBuilder::new()
            .user_agent(&format!(
                "{}-updater/{}",
                identity::IDENTIFIER,
                env!("CARGO_PKG_VERSION")
            ))
            .timeout_connect(Duration::from_secs(15))
            .timeout_read(Duration::from_secs(60))
            .https_only(https_only)
            .build();
        Self { agent, https_only }
    }
}

impl Default for UreqClient {
    fn default() -> Self {
        Self::new()
    }
}

impl HttpClient for UreqClient {
    fn get(&self, url: &str, accept: &str, max_bytes: u64) -> Result<Vec<u8>, UpdateError> {
        if self.https_only && !url.starts_with("https://") {
            return Err(UpdateError::Network {
                url: url.to_owned(),
                message: "only https URLs are allowed".to_owned(),
            });
        }
        let response = match self.agent.get(url).set("Accept", accept).call() {
            Ok(r) => r,
            Err(ureq::Error::Status(status, _)) => {
                return Err(UpdateError::Http {
                    url: url.to_owned(),
                    status,
                });
            }
            Err(e) => {
                return Err(UpdateError::Network {
                    url: url.to_owned(),
                    message: e.to_string(),
                });
            }
        };
        let mut body = Vec::new();
        response
            .into_reader()
            .take(max_bytes.saturating_add(1))
            .read_to_end(&mut body)
            .map_err(|e| UpdateError::Network {
                url: url.to_owned(),
                message: e.to_string(),
            })?;
        if body.len() as u64 > max_bytes {
            return Err(UpdateError::TooLarge {
                url: url.to_owned(),
                limit: max_bytes,
            });
        }
        Ok(body)
    }
}
