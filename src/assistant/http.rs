//! The only network client in Sela. Used on the assistant's own thread, for
//! the provider the operator chose and the web tools; nothing else calls it.
use std::{io::Read, sync::Arc, time::Duration};

pub struct Request {
    pub url: String,
    pub headers: Vec<(&'static str, String)>,
    /// `Some` is a POST with this JSON body.
    pub body: Option<Vec<u8>>,
    /// Redirects to follow. Zero whenever a key is sent, so that a key never
    /// reaches a second host.
    pub redirects: u32,
}

pub struct Response {
    pub status: u16,
    pub retry_after: Option<Duration>,
    pub content_type: String,
    pub body: Box<dyn Read + Send>,
}

impl Response {
    /// The body as text, at most `max` bytes.
    pub fn text(self, max: u64) -> Result<String, String> {
        let mut bytes = Vec::new();
        self.body
            .take(max)
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    }
}

pub trait Transport: Send + Sync {
    fn send(&self, request: Request) -> Result<Response, String>;
}

pub struct Network(ureq::Agent);

impl Network {
    pub fn new() -> Self {
        let tls = ureq::tls::TlsConfig::builder()
            .provider(ureq::tls::TlsProvider::Rustls)
            .root_certs(ureq::tls::RootCerts::PlatformVerifier)
            .unversioned_rustls_crypto_provider(Arc::new(
                rustls::crypto::aws_lc_rs::default_provider(),
            ))
            .build();
        Self(
            ureq::Agent::config_builder()
                .tls_config(tls)
                .http_status_as_error(false)
                .user_agent("Sela")
                .timeout_resolve(Some(Duration::from_secs(15)))
                .timeout_connect(Some(Duration::from_secs(15)))
                // A reasoning model can stay silent for minutes.
                .timeout_per_read(Some(Duration::from_secs(300)))
                .build()
                .new_agent(),
        )
    }
}

impl Default for Network {
    fn default() -> Self {
        Self::new()
    }
}

impl Transport for Network {
    fn send(&self, request: Request) -> Result<Response, String> {
        let error = |e: ureq::Error| e.to_string();
        let response = match request.body {
            Some(body) => {
                let mut post = self.0.post(&request.url);
                for (name, value) in &request.headers {
                    post = post.header(*name, value);
                }
                post.config()
                    .max_redirects(request.redirects)
                    .build()
                    .send(&body[..])
                    .map_err(error)?
            }
            None => {
                let mut get = self.0.get(&request.url);
                for (name, value) in &request.headers {
                    get = get.header(*name, value);
                }
                get.config()
                    .max_redirects(request.redirects)
                    .build()
                    .call()
                    .map_err(error)?
            }
        };
        let header = |name: &str| {
            response
                .headers()
                .get(name)
                .and_then(|value| value.to_str().ok())
                .map(str::to_owned)
        };
        Ok(Response {
            status: response.status().as_u16(),
            retry_after: header("retry-after")
                .and_then(|value| value.parse().ok())
                .map(Duration::from_secs),
            content_type: header("content-type").unwrap_or_default(),
            body: Box::new(response.into_body().into_reader()),
        })
    }
}

/// `text` for use inside a URL query.
pub fn escape(text: &str) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}
