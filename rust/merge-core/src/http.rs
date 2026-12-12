//! HTTP seam + retry policy shared by the API clients. The transport and token suppliers are
//! foreign (Swift) callback interfaces, so tests inject recorded fixtures and never touch the network.
use std::sync::Arc;
use std::time::Duration;

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct CoreHttpHeader {
    pub name: String,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct CoreHttpResponse {
    pub status: u16,
    /// Parsed `Retry-After` header (seconds), if any
    pub retry_after: Option<f64>,
    pub body: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, thiserror::Error, uniffi::Error)]
pub enum CoreApiError {
    #[error("HTTP {status}: {message:?}")]
    Http {
        status: u16,
        message: Option<String>,
        retry_after: Option<f64>,
    },
    /// Network-level failure; `retryable` is true for timeouts / lost connections (URLError set in Swift).
    #[error("transport error: {message}")]
    Transport { message: String, retryable: bool },
    #[error("decode error: {message}")]
    Decode { message: String },
    #[error("authentication required")]
    AuthRequired,
    #[error("token error: {message}")]
    Token { message: String },
}

impl From<uniffi::UnexpectedUniFFICallbackError> for CoreApiError {
    fn from(e: uniffi::UnexpectedUniFFICallbackError) -> Self {
        CoreApiError::Transport {
            message: e.reason,
            retryable: false,
        }
    }
}

#[uniffi::export(with_foreign)]
pub trait CoreHttpTransport: Send + Sync {
    fn get(
        &self,
        url: String,
        headers: Vec<CoreHttpHeader>,
    ) -> Result<CoreHttpResponse, CoreApiError>;
}

#[uniffi::export(with_foreign)]
pub trait CoreTokenProvider: Send + Sync {
    fn token(&self) -> Result<String, CoreApiError>;
}

/// Sleep seam (real sleep in production, recorded in tests).
pub trait Sleeper: Send + Sync {
    fn sleep(&self, secs: f64);
}
pub struct ThreadSleeper;
impl Sleeper for ThreadSleeper {
    fn sleep(&self, secs: f64) {
        std::thread::sleep(Duration::from_secs_f64(secs.max(0.0)));
    }
}

#[derive(Debug, Clone, Copy)]
pub struct RetryPolicy {
    pub max_attempts: u32,
    pub base_delay: f64,
    pub max_delay: f64,
    pub jitter: f64,
}

impl RetryPolicy {
    pub fn new(max_attempts: u32, base_delay: f64) -> Self {
        Self {
            max_attempts,
            base_delay,
            max_delay: 32.0,
            jitter: 0.1,
        }
    }

    pub fn is_retryable(e: &CoreApiError) -> bool {
        match e {
            CoreApiError::Transport { retryable, .. } => *retryable,
            CoreApiError::Http { status, .. } => {
                matches!(status, 408 | 429 | 500 | 502 | 503 | 504)
            }
            _ => false,
        }
    }

    fn delay(&self, attempt: u32) -> f64 {
        let capped = (self.base_delay * 2f64.powi(attempt as i32)).min(self.max_delay);
        // cheap jitter in [-1, 1) from the clock; determinism is not needed here
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.subsec_nanos())
            .unwrap_or(0);
        let r = (nanos % 2000) as f64 / 1000.0 - 1.0;
        (capped + capped * self.jitter * r).max(0.0)
    }

    /// Server `Retry-After` wins over a shorter backoff (capped at 5 minutes).
    pub fn honoring_retry_after(e: &CoreApiError, backoff: f64) -> f64 {
        match e {
            CoreApiError::Http {
                retry_after: Some(ra),
                ..
            } if *ra > 0.0 => backoff.max(ra.min(300.0)),
            _ => backoff,
        }
    }

    pub fn execute<T>(
        &self,
        sleeper: &dyn Sleeper,
        mut op: impl FnMut() -> Result<T, CoreApiError>,
    ) -> Result<T, CoreApiError> {
        let mut last: Option<CoreApiError> = None;
        for attempt in 0..self.max_attempts {
            match op() {
                Ok(v) => return Ok(v),
                Err(e) => {
                    if !Self::is_retryable(&e) {
                        return Err(e);
                    }
                    if attempt + 1 < self.max_attempts {
                        sleeper.sleep(Self::honoring_retry_after(&e, self.delay(attempt)));
                    }
                    last = Some(e);
                }
            }
        }
        Err(last.unwrap_or(CoreApiError::Transport {
            message: "max attempts exceeded".into(),
            retryable: false,
        }))
    }
}

/// GET + status handling: non-2xx becomes `Http` (message = first 200 body bytes if valid UTF-8).
pub fn get_checked(
    transport: &Arc<dyn CoreHttpTransport>,
    url: &str,
    headers: Vec<CoreHttpHeader>,
) -> Result<Vec<u8>, CoreApiError> {
    let resp = transport.get(url.to_string(), headers)?;
    if (200..300).contains(&resp.status) {
        Ok(resp.body)
    } else {
        let n = resp.body.len().min(200);
        Err(CoreApiError::Http {
            status: resp.status,
            message: String::from_utf8(resp.body[..n].to_vec()).ok(),
            retry_after: resp.retry_after,
        })
    }
}

pub fn header(name: &str, value: String) -> CoreHttpHeader {
    CoreHttpHeader {
        name: name.into(),
        value,
    }
}

/// RFC 3986 percent-encoding of a query component (everything but unreserved characters).
pub fn encode_component(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

pub fn build_url(base: &str, path: &str, query: &[(&str, String)]) -> String {
    let mut url = format!(
        "{}/{}",
        base.trim_end_matches('/'),
        path.trim_start_matches('/')
    );
    for (i, (k, v)) in query.iter().enumerate() {
        url.push(if i == 0 { '?' } else { '&' });
        url.push_str(&format!("{}={}", encode_component(k), encode_component(v)));
    }
    url
}

pub fn decode_err(e: serde_json::Error) -> CoreApiError {
    CoreApiError::Decode {
        message: e.to_string(),
    }
}
