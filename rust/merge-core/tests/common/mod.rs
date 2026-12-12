#![allow(dead_code)]
use merge_core::http::*;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

pub fn fixture(name: &str) -> Vec<u8> {
    std::fs::read(format!(
        "{}/tests/fixtures/{name}",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap()
}

pub struct Reply {
    pub status: u16,
    pub body: Vec<u8>,
    pub retry_after: Option<f64>,
}
pub fn ok(name: &str) -> Reply {
    Reply {
        status: 200,
        body: fixture(name),
        retry_after: None,
    }
}

/// Replays recorded responses keyed by "path?query" (or path), logging every request.
#[derive(Default)]
pub struct Recorded {
    routes: Mutex<HashMap<String, Vec<Reply>>>,
    pub requests: Mutex<Vec<(String, Vec<CoreHttpHeader>)>>,
}
impl Recorded {
    pub fn on(&self, key: &str, r: Reply) -> &Self {
        self.routes
            .lock()
            .unwrap()
            .entry(key.to_string())
            .or_default()
            .push(r);
        self
    }
    pub fn urls(&self) -> Vec<String> {
        self.requests
            .lock()
            .unwrap()
            .iter()
            .map(|r| r.0.clone())
            .collect()
    }
}
impl CoreHttpTransport for Recorded {
    fn get(
        &self,
        url: String,
        headers: Vec<CoreHttpHeader>,
    ) -> Result<CoreHttpResponse, CoreApiError> {
        let u = url::Url::parse(&url).unwrap();
        let key = format!(
            "{}{}",
            u.path(),
            u.query().map(|q| format!("?{q}")).unwrap_or_default()
        );
        self.requests.lock().unwrap().push((url, headers));
        let mut routes = self.routes.lock().unwrap();
        let q = routes.get_mut(&key).or(None);
        let reply = match q {
            Some(v) if !v.is_empty() => {
                if v.len() > 1 {
                    v.remove(0)
                } else {
                    Reply {
                        status: v[0].status,
                        body: v[0].body.clone(),
                        retry_after: v[0].retry_after,
                    }
                }
            }
            _ => Reply {
                status: 404,
                body: format!("{{\"error\":\"no fixture for {key}\"}}").into_bytes(),
                retry_after: None,
            },
        };
        Ok(CoreHttpResponse {
            status: reply.status,
            retry_after: reply.retry_after,
            body: reply.body,
        })
    }
}

pub struct Tok(pub &'static str);
impl CoreTokenProvider for Tok {
    fn token(&self) -> Result<String, CoreApiError> {
        Ok(self.0.to_string())
    }
}

#[derive(Default)]
pub struct Sleeps(pub Mutex<Vec<f64>>);
impl Sleeper for Sleeps {
    fn sleep(&self, secs: f64) {
        self.0.lock().unwrap().push(secs);
    }
}
pub fn tok(s: &'static str) -> Option<Arc<dyn CoreTokenProvider>> {
    Some(Arc::new(Tok(s)))
}
pub fn nosleep() -> Arc<dyn Sleeper> {
    Arc::new(Sleeps::default())
}
