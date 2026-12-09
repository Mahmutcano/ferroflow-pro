//! Workspace-wide AI settings: the model every AI step uses unless it picks its own credential.
//! Stored encrypted in the `settings` table; the API key is never returned to the browser.

use crate::{db::Db, vault::Vault};
use anyhow::{anyhow, bail, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

const KEY: &str = "ai";

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiSettings {
    /// openai | anthropic | ollama | openai_compatible
    pub provider: String,
    #[serde(default)]
    pub api_key: String,
    #[serde(default)]
    pub base_url: String,
    #[serde(default)]
    pub model: String,
}

pub fn default_base(provider: &str) -> &'static str {
    match provider {
        "anthropic" => "https://api.anthropic.com/v1",
        "ollama" => "http://localhost:11434/v1",
        _ => "https://api.openai.com/v1",
    }
}

pub fn default_model(provider: &str) -> &'static str {
    match provider {
        "anthropic" => "claude-haiku-5-5",
        "ollama" => "llama3.2",
        _ => "gpt-4o-mini",
    }
}

pub fn needs_key(provider: &str) -> bool {
    matches!(provider, "openai" | "anthropic")
}

impl AiSettings {
    pub fn base(&self) -> String {
        let b = if self.base_url.trim().is_empty() { default_base(&self.provider).to_string() } else { self.base_url.trim().to_string() };
        b.trim_end_matches('/').to_string()
    }
    pub fn model_or_default(&self) -> String {
        if self.model.trim().is_empty() { default_model(&self.provider).to_string() } else { self.model.trim().to_string() }
    }
}

pub fn load(db: &Db, vault: &Vault) -> Result<Option<AiSettings>> {
    match db.get_setting(KEY)? {
        None => Ok(None),
        Some(enc) => Ok(Some(serde_json::from_value(vault.decrypt(&enc)?)?)),
    }
}

pub fn save(db: &Db, vault: &Vault, mut s: AiSettings) -> Result<AiSettings> {
    if !matches!(s.provider.as_str(), "openai" | "anthropic" | "ollama" | "openai_compatible") {
        bail!("unknown provider '{}'", s.provider);
    }
    if s.api_key.trim().is_empty() {
        // A blank key keeps the saved one (the browser never sees it).
        if let Some(old) = load(db, vault)? {
            if old.provider == s.provider { s.api_key = old.api_key; }
        }
    }
    if needs_key(&s.provider) && s.api_key.trim().is_empty() {
        bail!("an API key is required for {}", s.provider);
    }
    if s.provider == "openai_compatible" && s.base_url.trim().is_empty() {
        bail!("a base URL is required for an OpenAI-compatible server");
    }
    s.api_key = s.api_key.trim().to_string();
    db.set_setting(KEY, &vault.encrypt(&serde_json::to_value(&s)?)?)?;
    Ok(s)
}

pub fn clear(db: &Db) -> Result<()> {
    db.delete_setting(KEY)
}

/// What the editor shows: where the model comes from, never the key itself.
pub fn status(db: &Db, vault: &Vault) -> Result<Value> {
    if let Some(s) = load(db, vault)? {
        return Ok(json!({
            "configured": true, "source": "settings", "provider": s.provider, "baseUrl": s.base_url,
            "model": s.model_or_default(), "hasKey": !s.api_key.is_empty(),
            "keyHint": hint(&s.api_key),
        }));
    }
    if let Some(s) = from_env() {
        return Ok(json!({ "configured": true, "source": "env", "provider": s.provider, "baseUrl": "", "model": s.model_or_default(), "hasKey": true, "keyHint": hint(&s.api_key) }));
    }
    Ok(json!({ "configured": false, "source": "none" }))
}

fn hint(key: &str) -> String {
    let n = key.chars().count();
    if n < 8 { return String::new(); }
    format!("…{}", key.chars().skip(n - 4).collect::<String>())
}

/// Server environment fallback: OPENAI_API_KEY, then ANTHROPIC_API_KEY.
pub fn from_env() -> Option<AiSettings> {
    let get = |k: &str| std::env::var(k).ok().filter(|v| !v.trim().is_empty());
    if let Some(k) = get("OPENAI_API_KEY") {
        return Some(AiSettings { provider: "openai".into(), api_key: k, ..Default::default() });
    }
    get("ANTHROPIC_API_KEY").map(|k| AiSettings { provider: "anthropic".into(), api_key: k, ..Default::default() })
}

/// Check the connection by listing the models. Free on every provider and proves the key works.
pub async fn test(http: &reqwest::Client, s: &AiSettings) -> Result<Vec<String>> {
    let base = s.base();
    let url = format!("{base}/models");
    let mut req = http.get(&url).timeout(std::time::Duration::from_secs(12));
    if s.provider == "anthropic" {
        req = req.header("x-api-key", &s.api_key).header("anthropic-version", "2023-06-01");
    } else if !s.api_key.is_empty() {
        req = req.bearer_auth(&s.api_key);
    }
    let res = req.send().await.map_err(|e| {
        if s.provider == "ollama" {
            anyhow!("cannot reach Ollama at {base}. Is it installed and running on the same machine as Ferroflow? ({e})")
        } else {
            anyhow!("cannot reach {base}: {e}")
        }
    })?;
    let status = res.status();
    let body: Value = res.json().await.unwrap_or(Value::Null);
    if status.as_u16() == 401 || status.as_u16() == 403 {
        bail!("the API key was rejected ({status})");
    }
    if !status.is_success() {
        let msg = body.pointer("/error/message").and_then(|v| v.as_str()).unwrap_or("");
        bail!("{status} {msg}");
    }
    let mut models: Vec<String> = body
        .get("data")
        .or_else(|| body.get("models"))
        .and_then(|v| v.as_array())
        .map(|a| a.iter().filter_map(|m| m.get("id").or_else(|| m.get("name")).and_then(|x| x.as_str()).map(String::from)).collect())
        .unwrap_or_default();
    models.sort();
    if s.provider == "ollama" && models.is_empty() {
        bail!("Ollama is running but has no models yet. Run: ollama pull llama3.2");
    }
    Ok(models)
}
