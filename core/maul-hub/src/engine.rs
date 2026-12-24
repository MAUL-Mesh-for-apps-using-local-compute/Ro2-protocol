//! A model server someone else runs on this machine (Ollama, LM Studio, exo
//! and others), reached over its OpenAI-compatible API. The hub neither
//! starts it nor stops it.

use std::sync::atomic::AtomicBool;
use std::time::Duration;

use maul_proto::{Delta, Infer};

use crate::backend::{Backend, BackendOutcome};
use crate::openai::{chat, client};

/// Why an engine cannot be used.
#[derive(Debug, thiserror::Error)]
pub enum EngineError {
    #[error("the engine URL must look like http://127.0.0.1:11434/v1")]
    InvalidUrl,
    #[error("the engine must be on this machine (127.0.0.1, [::1] or localhost)")]
    NotLoopback,
    #[error("could not list the engine's models at {url}: {reason}")]
    Unreachable { url: String, reason: String },
    #[error("the engine has no model {wanted:?}; it has: {available}")]
    UnknownModel { wanted: String, available: String },
    #[error("the engine has several models; choose one: {available}")]
    SeveralModels { available: String },
    #[error("{0:?} runs in Ollama's cloud, so prompts would leave this machine")]
    CloudModel(String),
    #[error("the engine has no models yet")]
    NoModels,
}

/// One model of an already running engine.
///
/// Uses a blocking HTTP client: create and use it off async workers.
pub struct EngineBackend {
    client: reqwest::blocking::Client,
    base_url: String,
    key: Option<String>,
    model: String,
}

impl EngineBackend {
    /// Connects to the engine at `url` and checks that it has `model`.
    /// Without `model`, the engine must have exactly one.
    pub fn connect(
        url: &str,
        model: Option<&str>,
        key: Option<String>,
    ) -> Result<Self, EngineError> {
        let base_url = loopback_url(url)?;
        let client = client();
        let models = list_models(&client, &base_url, key.as_deref())?;
        let model = choose(&models, model)?;
        if is_ollama_cloud(&model) {
            return Err(EngineError::CloudModel(model));
        }
        Ok(Self {
            client,
            base_url,
            key,
            model,
        })
    }

    /// The model's name for other devices. Some engines use the file's path,
    /// which would tell them about this machine; only its name is kept.
    pub fn display_name(&self) -> &str {
        display_name(&self.model)
    }
}

fn display_name(model: &str) -> &str {
    let is_path = model.starts_with(['/', '.']) || model.contains('\\');
    let name = if is_path {
        model.rsplit(['/', '\\']).next().unwrap_or_default()
    } else {
        model
    };
    match name.strip_suffix(".gguf").unwrap_or(name) {
        "" => "local-model",
        name => name,
    }
}

/// Ollama names the models it runs remotely `name:cloud` or `name:size-cloud`.
fn is_ollama_cloud(model: &str) -> bool {
    model.ends_with(":cloud") || model.ends_with("-cloud")
}

impl Backend for EngineBackend {
    fn run(
        &self,
        request: &Infer,
        emit: &mut dyn FnMut(Delta),
        cancelled: &AtomicBool,
    ) -> BackendOutcome {
        let mut body = request.body.clone();
        if let Some(object) = body.as_object_mut() {
            // Always the model the hub serves, whatever the body asks for.
            object.insert("model".to_string(), self.model.clone().into());
        }
        chat(
            &self.client,
            &self.base_url,
            self.key.as_deref(),
            body,
            emit,
            cancelled,
        )
    }
}

/// Checks that `url` is plain HTTP to this machine, and returns it without a
/// trailing slash. `localhost` becomes `127.0.0.1`, so no name is looked up.
fn loopback_url(url: &str) -> Result<String, EngineError> {
    let mut url = reqwest::Url::parse(url).map_err(|_| EngineError::InvalidUrl)?;
    if url.scheme() != "http"
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return Err(EngineError::InvalidUrl);
    }
    let host = url.host_str().ok_or(EngineError::InvalidUrl)?;
    if host == "localhost" {
        url.set_host(Some("127.0.0.1"))
            .map_err(|_| EngineError::InvalidUrl)?;
    } else {
        let address: std::net::IpAddr = host
            .trim_matches(['[', ']'])
            .parse()
            .map_err(|_| EngineError::NotLoopback)?;
        if !address.is_loopback() {
            return Err(EngineError::NotLoopback);
        }
    }
    Ok(url.as_str().trim_end_matches('/').to_string())
}

fn list_models(
    client: &reqwest::blocking::Client,
    base_url: &str,
    key: Option<&str>,
) -> Result<Vec<String>, EngineError> {
    let url = format!("{base_url}/models");
    let unreachable = |reason: String| EngineError::Unreachable {
        url: url.clone(),
        reason,
    };
    let mut request = client.get(&url).timeout(Duration::from_secs(10));
    if let Some(key) = key {
        request = request.bearer_auth(key);
    }
    let response = request
        .send()
        .map_err(|_| unreachable("is it running?".to_string()))?;
    if !response.status().is_success() {
        return Err(unreachable(format!("it returned {}", response.status())));
    }
    let list: serde_json::Value = response
        .json()
        .map_err(|_| unreachable("the reply was not a model list".to_string()))?;
    Ok(list["data"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|model| model["id"].as_str())
        .map(str::to_string)
        .collect())
}

fn choose(models: &[String], wanted: Option<&str>) -> Result<String, EngineError> {
    let available = || models.join(", ");
    match (wanted, models) {
        (_, []) => Err(EngineError::NoModels),
        (Some(wanted), _) if models.iter().any(|model| model == wanted) => Ok(wanted.to_string()),
        (Some(wanted), _) => Err(EngineError::UnknownModel {
            wanted: wanted.to_string(),
            available: available(),
        }),
        (None, [only]) => Ok(only.clone()),
        (None, _) => Err(EngineError::SeveralModels {
            available: available(),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_plain_http_on_this_machine_is_accepted() {
        for (given, used) in [
            ("http://127.0.0.1:11434/v1", "http://127.0.0.1:11434/v1"),
            ("http://localhost:1234/v1/", "http://127.0.0.1:1234/v1"),
            ("http://[::1]:8080/v1", "http://[::1]:8080/v1"),
        ] {
            assert_eq!(loopback_url(given).unwrap(), used);
        }
        for elsewhere in [
            "http://192.168.1.5:11434/v1",
            "http://0.0.0.0:11434/v1",
            "http://localhost.example.com/v1",
            "http://example.com/v1",
        ] {
            assert!(
                matches!(loopback_url(elsewhere), Err(EngineError::NotLoopback)),
                "{elsewhere}"
            );
        }
        for invalid in [
            "127.0.0.1:11434",
            "https://127.0.0.1/v1",
            "http://127.0.0.1@example.com/v1",
            "file:///v1",
            "",
        ] {
            assert!(loopback_url(invalid).is_err(), "{invalid}");
        }
    }

    #[test]
    fn a_file_path_is_not_shown_to_other_devices() {
        for (model, shown) in [
            ("/Users/someone/models/tiny-Q4.gguf", "tiny-Q4"),
            (r"C:\Users\someone\tiny.gguf", "tiny"),
            ("./tiny.gguf", "tiny"),
            ("/", "local-model"),
            ("llama3.2:3b", "llama3.2:3b"),
            ("org/model", "org/model"),
        ] {
            assert_eq!(display_name(model), shown);
        }
    }

    #[test]
    fn cloud_models_are_recognised() {
        assert!(is_ollama_cloud("gemma4:cloud"));
        assert!(is_ollama_cloud("gpt-oss:20b-cloud"));
        assert!(!is_ollama_cloud("gemma4:4b"));
    }

    #[test]
    fn a_model_is_never_guessed() {
        let models = |names: &[&str]| names.iter().map(|n| n.to_string()).collect::<Vec<_>>();
        assert_eq!(choose(&models(&["a"]), None).unwrap(), "a");
        assert_eq!(choose(&models(&["a", "b"]), Some("b")).unwrap(), "b");
        assert!(matches!(
            choose(&models(&["a", "b"]), None),
            Err(EngineError::SeveralModels { .. })
        ));
        assert!(matches!(
            choose(&models(&["a"]), Some("c")),
            Err(EngineError::UnknownModel { .. })
        ));
        assert!(matches!(choose(&[], None), Err(EngineError::NoModels)));
    }
}
