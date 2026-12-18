//! Shared HTTP plumbing for the engines.

use std::sync::OnceLock;
use std::time::Duration;

use super::EngineError;

const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) Transtato/0.1";

static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();

/// A clone of the shared client (cloning is cheap), so connections are reused.
pub fn client() -> reqwest::Client {
    CLIENT
        .get_or_init(|| {
            reqwest::Client::builder()
                .timeout(Duration::from_secs(60))
                .connect_timeout(Duration::from_secs(15))
                .user_agent(USER_AGENT)
                .build()
                .expect("http client builds")
        })
        .clone()
}

/// The error for a reply that parsed but didn't have the expected fields.
pub fn bad_shape() -> EngineError {
    EngineError::BadResponse("unexpected reply shape".into())
}

/// `base` + `path` as a URL with `?key=` appended (the key is URL-encoded).
pub fn url_with_key(base: &str, path: &str, key: &str) -> Result<reqwest::Url, EngineError> {
    let mut url = reqwest::Url::parse(&join(base, path))
        .map_err(|_| EngineError::BadResponse("bad address".into()))?;
    url.query_pairs_mut().append_pair("key", key.trim());
    Ok(url)
}

/// Joins a base URL and a path without doubling the slash.
pub fn join(base: &str, path: &str) -> String {
    format!("{}/{}", base.trim_end_matches('/'), path.trim_start_matches('/'))
}

/// Encodes pairs as `application/x-www-form-urlencoded` (no extra reqwest feature needed).
pub fn form_body(pairs: &[(&str, &str)]) -> String {
    let mut u = reqwest::Url::parse("http://x/").expect("static url");
    {
        let mut q = u.query_pairs_mut();
        for (k, v) in pairs {
            q.append_pair(k, v);
        }
    }
    u.query().unwrap_or("").to_string()
}

/// Maps a failed HTTP status to an engine error. Returns `None` for success.
/// The body is only inspected, never copied into the error (it could echo a key).
pub fn status_error(status: u16, body: &str) -> Option<EngineError> {
    match status {
        200..=299 => None,
        401 | 403 => Some(EngineError::BadKey),
        400 if body.contains("API key not valid") || body.contains("API_KEY_INVALID") => {
            Some(EngineError::BadKey)
        }
        402 | 456 => Some(EngineError::QuotaExceeded),
        429 => Some(EngineError::RateLimited),
        other => Some(EngineError::BadResponse(format!("HTTP {other}"))),
    }
}

/// Sends a request and returns `(status, body)`. Transport errors become `Network`
/// (or `Timeout`) with the URL stripped (URLs can carry keys).
pub async fn send_raw(rb: reqwest::RequestBuilder) -> Result<(u16, String), EngineError> {
    let resp = rb.send().await.map_err(net_err)?;
    let status = resp.status().as_u16();
    let body = resp.text().await.map_err(net_err)?;
    Ok((status, body))
}

/// Sends a request, maps failures, and returns the successful body text.
pub async fn send_text(rb: reqwest::RequestBuilder) -> Result<String, EngineError> {
    let (status, body) = send_raw(rb).await?;
    match status_error(status, &body) {
        Some(e) => Err(e),
        None => Ok(body),
    }
}

/// Sends a request and parses the successful body as JSON.
pub async fn send_json(rb: reqwest::RequestBuilder) -> Result<serde_json::Value, EngineError> {
    let body = send_text(rb).await?;
    serde_json::from_str(&body).map_err(|_| EngineError::BadResponse("reply was not JSON".into()))
}

pub fn net_err(e: reqwest::Error) -> EngineError {
    // A connect timeout means the server was never reached, so it stays `Network`.
    if e.is_timeout() && !e.is_connect() {
        return EngineError::Timeout;
    }
    EngineError::Network(e.without_url().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn statuses_map_to_errors() {
        assert_eq!(status_error(200, ""), None);
        assert_eq!(status_error(401, ""), Some(EngineError::BadKey));
        assert_eq!(status_error(403, ""), Some(EngineError::BadKey));
        assert_eq!(status_error(429, ""), Some(EngineError::RateLimited));
        assert_eq!(status_error(456, ""), Some(EngineError::QuotaExceeded));
        assert_eq!(status_error(400, "API key not valid. Please pass"), Some(EngineError::BadKey));
        assert!(matches!(status_error(500, ""), Some(EngineError::BadResponse(_))));
        assert!(matches!(status_error(400, "other"), Some(EngineError::BadResponse(_))));
    }

    #[tokio::test]
    async fn timeout_is_not_reported_as_a_connection_failure() {
        let server = wiremock::MockServer::start().await;
        wiremock::Mock::given(wiremock::matchers::any())
            .respond_with(wiremock::ResponseTemplate::new(200).set_delay(Duration::from_secs(5)))
            .mount(&server)
            .await;
        let rb = client().get(server.uri()).timeout(Duration::from_millis(100));
        let e = send_text(rb).await.unwrap_err();
        assert_eq!(e, EngineError::Timeout);
        assert_eq!(e.kind(), "timeout");
        assert_ne!(e.message(), EngineError::Network(String::new()).message());

        // Nothing listens on port 1: that stays a network error.
        let e = send_text(client().get("http://127.0.0.1:1/")).await.unwrap_err();
        assert!(matches!(e, EngineError::Network(_)), "{e:?}");
    }

    #[test]
    fn join_handles_slashes() {
        assert_eq!(join("http://a/", "/b"), "http://a/b");
        assert_eq!(join("http://a", "b"), "http://a/b");
    }
}
