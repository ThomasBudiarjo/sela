//! AI providers and the assistant's settings. Two protocols reach them all:
//! Anthropic's Messages and the OpenAI-style Chat Completions that the other
//! hosted services and the local servers offer. Keys are never stored here:
//! the operator keeps them in the system's credential store.
use super::http::{Request, Transport};
use serde_json::{Value, json};
use std::{collections::BTreeMap, path::Path};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Protocol {
    Anthropic,
    OpenAi,
}

pub struct Preset {
    pub id: &'static str,
    pub name: &'static str,
    pub protocol: Protocol,
    /// Empty: the operator types the address.
    pub base_url: &'static str,
    /// Empty: the operator picks one from the provider's list.
    pub model: &'static str,
    pub needs_key: bool,
}

const fn preset(
    id: &'static str,
    name: &'static str,
    base_url: &'static str,
    needs_key: bool,
) -> Preset {
    Preset {
        id,
        name,
        protocol: Protocol::OpenAi,
        base_url,
        model: "",
        needs_key,
    }
}

pub const PRESETS: &[Preset] = &[
    Preset {
        id: "anthropic",
        name: "Anthropic (Claude)",
        protocol: Protocol::Anthropic,
        base_url: "https://api.anthropic.com",
        model: "claude-opus-5-6",
        needs_key: true,
    },
    preset("openai", "OpenAI", "https://api.openai.com/v1", true),
    preset(
        "gemini",
        "Google Gemini",
        "https://generativelanguage.googleapis.com/v1beta/openai",
        true,
    ),
    preset(
        "openrouter",
        "OpenRouter",
        "https://openrouter.ai/api/v1",
        true,
    ),
    preset("groq", "Groq", "https://api.groq.com/openai/v1", true),
    preset("mistral", "Mistral", "https://api.mistral.ai/v1", true),
    preset("deepseek", "DeepSeek", "https://api.deepseek.com/v1", true),
    preset("xai", "xAI", "https://api.x.ai/v1", true),
    preset("ollama", "Ollama", "http://localhost:11434/v1", false),
    preset("lmstudio", "LM Studio", "http://localhost:1234/v1", false),
    preset("openai-compatible", "OpenAI-compatible", "", false),
    Preset {
        id: "anthropic-compatible",
        name: "Anthropic-compatible",
        protocol: Protocol::Anthropic,
        base_url: "",
        model: "",
        needs_key: false,
    },
];

pub fn find(id: &str) -> &'static Preset {
    PRESETS.iter().find(|p| p.id == id).unwrap_or(&PRESETS[0])
}

/// What a request needs besides the conversation. No `Debug`: it holds the key.
#[derive(Clone)]
pub struct Endpoint {
    pub protocol: Protocol,
    pub base_url: String,
    pub model: String,
    pub key: Option<String>,
    /// Anthropic's own service, which also searches the web.
    pub first_party: bool,
}

impl Endpoint {
    /// Names whoever wrote a reply, for `Reply::origin`.
    pub fn origin(&self) -> String {
        format!("{:?} {}", self.protocol, self.base_url)
    }

    /// Why a request must not be sent, if so.
    pub fn problem(&self) -> Option<&'static str> {
        let host = host(&self.base_url);
        if host.is_empty() {
            Some("the address of the provider is missing or is not http(s)")
        } else if self.model.trim().is_empty() {
            Some("no model is chosen")
        } else if self.base_url.starts_with("http://") && self.key.is_some() && !is_local(host) {
            Some("a key is only sent over https, or to this computer or network")
        } else {
            None
        }
    }

    pub fn headers(&self) -> Vec<(&'static str, String)> {
        let mut headers = vec![("content-type", "application/json".to_owned())];
        match self.protocol {
            Protocol::Anthropic => {
                headers.push(("anthropic-version", "2023-06-01".into()));
                headers.extend(self.key.clone().map(|key| ("x-api-key", key)));
            }
            Protocol::OpenAi => headers.extend(
                self.key
                    .as_ref()
                    .map(|key| ("authorization", format!("Bearer {key}"))),
            ),
        }
        headers
    }

    fn url(&self, path: &str) -> String {
        format!("{}{path}", self.base_url.trim_end_matches('/'))
    }

    pub fn chat_url(&self) -> String {
        self.url(match self.protocol {
            Protocol::Anthropic => "/v1/messages",
            Protocol::OpenAi => "/chat/completions",
        })
    }

    /// The provider's models, sorted; also the cheapest test of a key.
    pub fn models(&self, transport: &dyn Transport) -> Result<Vec<String>, String> {
        let probe = Self {
            model: "list".into(),
            ..self.clone()
        };
        if let Some(problem) = probe.problem() {
            return Err(problem.into());
        }
        let response = transport.send(Request {
            url: self.url(match self.protocol {
                Protocol::Anthropic => "/v1/models?limit=1000",
                Protocol::OpenAi => "/models",
            }),
            headers: self.headers(),
            body: None,
            redirects: 0,
        })?;
        let status = response.status;
        let body = response.text(8 << 20)?;
        if status != 200 {
            return Err(error_text(status, &body));
        }
        let list: Value = serde_json::from_str(&body).map_err(|e| e.to_string())?;
        let mut models: Vec<String> = list["data"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|model| model["id"].as_str().map(str::to_owned))
            .collect();
        models.sort();
        models.dedup();
        Ok(models)
    }
}

/// The host part of an http(s) address, or nothing.
pub fn host(url: &str) -> &str {
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
        .unwrap_or("");
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let authority = authority.rsplit('@').next().unwrap_or("");
    match authority.strip_prefix('[') {
        Some(v6) => v6.split(']').next().unwrap_or(""),
        None => authority.split(':').next().unwrap_or(""),
    }
}

/// This computer or a private network address.
pub fn is_local(host: &str) -> bool {
    use std::net::IpAddr;
    let name = host.trim_end_matches('.').to_ascii_lowercase();
    match name.parse::<IpAddr>() {
        Ok(IpAddr::V4(ip)) => {
            ip.is_loopback() || ip.is_private() || ip.is_link_local() || ip.is_unspecified()
        }
        Ok(IpAddr::V6(ip)) => {
            ip.is_loopback()
                || ip.is_unspecified()
                || (ip.segments()[0] & 0xfe00) == 0xfc00
                || (ip.segments()[0] & 0xffc0) == 0xfe80
                || ip
                    .to_ipv4_mapped()
                    .is_some_and(|v4| is_local(&v4.to_string()))
        }
        Err(_) => name == "localhost" || name.ends_with(".localhost") || name.ends_with(".local"),
    }
}

/// One line for a refused request: the provider's own message if it has one.
pub fn error_text(status: u16, body: &str) -> String {
    let parsed: Value = serde_json::from_str(body).unwrap_or(Value::Null);
    // Gemini wraps its error object in a list.
    let parsed = parsed.get(0).unwrap_or(&parsed);
    let message = parsed["error"]["message"]
        .as_str()
        .or_else(|| parsed["error"].as_str())
        .or_else(|| parsed["message"].as_str())
        .map(str::to_owned)
        .unwrap_or_else(|| body.trim().chars().take(300).collect());
    format!("{status}: {}", super::clip(message, 600))
}

/// Provider, address and model choices, kept in `<profile>/assistant.json`.
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub provider: String,
    /// The panel was open when Sela last closed.
    pub open: bool,
    /// Per provider id: a changed address and the chosen model.
    pub choices: BTreeMap<String, Choice>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Choice {
    pub base_url: String,
    pub model: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            provider: PRESETS[0].id.into(),
            open: false,
            choices: BTreeMap::new(),
        }
    }
}

const FILE: &str = "assistant.json";

impl Settings {
    pub fn preset(&self) -> &'static Preset {
        find(&self.provider)
    }

    pub fn base_url(&self) -> String {
        self.choices
            .get(self.preset().id)
            .map(|c| c.base_url.clone())
            .filter(|url| !url.is_empty())
            .unwrap_or_else(|| self.preset().base_url.into())
    }

    pub fn model(&self) -> String {
        self.choices
            .get(self.preset().id)
            .map(|c| c.model.clone())
            .filter(|model| !model.is_empty())
            .unwrap_or_else(|| self.preset().model.into())
    }

    pub fn choice(&mut self) -> &mut Choice {
        self.choices.entry(self.preset().id.into()).or_default()
    }

    pub fn endpoint(&self, key: Option<String>) -> Endpoint {
        let preset = self.preset();
        let base_url = self.base_url();
        Endpoint {
            protocol: preset.protocol,
            first_party: host(&base_url) == "api.anthropic.com",
            base_url,
            model: self.model(),
            key,
        }
    }

    /// Settings of a profile; a missing or damaged file gives the defaults.
    pub fn load(profile: &Path) -> Self {
        let read = || -> Option<Self> {
            let bytes = std::fs::read(profile.join(FILE)).ok()?;
            let value: Value =
                serde_json::from_slice(bytes.get(..bytes.len().min(1 << 20))?).ok()?;
            let choices = value["choices"].as_object()?;
            Some(Self {
                provider: find(value["provider"].as_str()?).id.into(),
                open: value["open"].as_bool().unwrap_or(false),
                choices: choices
                    .iter()
                    .map(|(id, c)| {
                        let field = |name: &str| c[name].as_str().unwrap_or_default().to_owned();
                        let choice = Choice {
                            base_url: field("base_url"),
                            model: field("model"),
                        };
                        (id.clone(), choice)
                    })
                    .collect(),
            })
        };
        read().unwrap_or_default()
    }

    pub fn save(&self, profile: &Path) -> std::io::Result<()> {
        let choices: serde_json::Map<String, Value> = self
            .choices
            .iter()
            .map(|(id, c)| {
                let value = json!({ "base_url": c.base_url, "model": c.model });
                (id.clone(), value)
            })
            .collect();
        let value = json!({ "provider": self.provider, "open": self.open, "choices": choices });
        let temporary = profile.join(format!("{FILE}.tmp"));
        std::fs::write(&temporary, serde_json::to_vec_pretty(&value)?)?;
        std::fs::rename(temporary, profile.join(FILE))
    }
}

/// Where a provider's key lives in the system's credential store. The address
/// is part of it: a key saved for one server is never sent to another.
pub fn credential(provider: &str, base_url: &str) -> String {
    format!("sela-assistant:{provider}:{}", host(base_url))
}
pub const SEARCH_CREDENTIAL: &str = "sela-assistant:brave-search";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_never_leaves_over_plain_http_to_a_public_host() {
        let mut settings = Settings {
            provider: "openai-compatible".into(),
            ..Default::default()
        };
        settings.choice().model = "m".into();
        let mut problem = |url: &str, key: Option<&str>| {
            settings.choice().base_url = url.into();
            settings.endpoint(key.map(str::to_owned)).problem()
        };
        assert!(problem("http://example.org/v1", Some("k")).is_some());
        assert!(problem("http://user@192.168.1.4.example.org/v1", Some("k")).is_some());
        assert_eq!(problem("http://192.168.1.4:8000/v1", Some("k")), None);
        assert_eq!(problem("http://[::1]:8000/v1", Some("k")), None);
        assert_eq!(problem("https://example.org/v1", Some("k")), None);
        assert!(problem("", None).is_some());
        assert!(problem("file:///c:/x", None).is_some());
    }

    #[test]
    fn settings_round_trip_and_survive_damage() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(Settings::load(dir.path()), Settings::default());
        let mut settings = Settings::default();
        assert_eq!(settings.model(), "claude-opus-5-6");
        settings.provider = "ollama".into();
        settings.choice().model = "local".into();
        settings.save(dir.path()).unwrap();
        let loaded = Settings::load(dir.path());
        assert_eq!(loaded, settings);
        assert_eq!(loaded.base_url(), "http://localhost:11434/v1");
        std::fs::write(dir.path().join(FILE), "{").unwrap();
        assert_eq!(Settings::load(dir.path()), Settings::default());
    }

    #[test]
    fn a_key_belongs_to_one_server() {
        assert_ne!(
            credential("openai-compatible", "https://a.example/v1"),
            credential("openai-compatible", "https://b.example/v1")
        );
    }

    #[test]
    fn provider_errors_become_one_line() {
        let body = r#"{"error":{"message":"invalid x-api-key"}}"#;
        assert_eq!(error_text(401, body), "401: invalid x-api-key");
        let gemini = r#"[{"error":{"message":"bad key"}}]"#;
        assert_eq!(error_text(400, gemini), "400: bad key");
        assert_eq!(error_text(502, "Bad gateway"), "502: Bad gateway");
    }
}
