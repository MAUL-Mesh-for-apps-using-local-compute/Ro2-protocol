//! UniFFI bindings for Swift, Kotlin and Python: a thin object over
//! `maul_client::remote`.

use std::sync::{Arc, Mutex};

use maul_client::remote::{self, Identity, KnownHub, RemoteError, Session};
use maul_proto::{Infer, Platform, Privacy, Step, StepKind, V1};
use serde::{Deserialize, Serialize};

uniffi::setup_scaffolding!();

mod route;
pub use route::route_scenario;

/// Why a call failed.
#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum MaulError {
    /// The saved state could not be read.
    #[error("saved state is unreadable: {reason}")]
    BadState { reason: String },
    /// An argument was not usable.
    #[error("invalid argument: {reason}")]
    BadArgument { reason: String },
    /// No hub has been paired yet.
    #[error("not paired with a hub")]
    NotPaired,
    /// The hub could not be reached.
    #[error("could not reach the hub: {reason}")]
    Unreachable { reason: String },
    /// The hub answered with an error. `code` is the protocol's error code,
    /// such as `quota_exceeded`.
    #[error("hub refused: {code} ({reason})")]
    Refused { code: String, reason: String },
    /// Anything else that went wrong while talking to the hub.
    #[error("{reason}")]
    Failed { reason: String },
}

impl From<RemoteError> for MaulError {
    fn from(error: RemoteError) -> Self {
        match error {
            RemoteError::Refused(refusal) => Self::Refused {
                code: serde_json::to_value(refusal.code)
                    .ok()
                    .and_then(|code| code.as_str().map(str::to_string))
                    .unwrap_or_default(),
                reason: refusal.message,
            },
            RemoteError::Unreachable | RemoteError::Net(_) => Self::Unreachable {
                reason: error.to_string(),
            },
            RemoteError::Link(_) => Self::BadArgument {
                reason: error.to_string(),
            },
            other => Self::Failed {
                reason: other.to_string(),
            },
        }
    }
}

/// The kind of device this is.
#[derive(Debug, Clone, Copy, uniffi::Enum)]
pub enum DeviceKind {
    Ios,
    Macos,
    Android,
    Linux,
    Windows,
}

/// One piece of a streamed answer.
#[derive(Debug, Clone, uniffi::Record)]
pub struct ReplyDelta {
    pub content: Option<String>,
    pub reasoning: Option<String>,
    /// The OpenAI `tool_calls` fragments, as a JSON array.
    pub tool_calls_json: Option<String>,
}

#[derive(Serialize, Deserialize)]
struct State {
    identity: Identity,
    hub: Option<KnownHub>,
}

/// This device's identity and the hub it has paired with.
#[derive(uniffi::Object)]
pub struct Client {
    state: Mutex<State>,
    dialer: remote::Dialer,
}

#[uniffi::export]
impl Client {
    /// A client with a new identity, not yet paired.
    #[uniffi::constructor]
    pub fn create(display_name: String, kind: DeviceKind) -> Arc<Self> {
        let platform = match kind {
            DeviceKind::Ios => Platform::Ios,
            DeviceKind::Macos => Platform::Macos,
            DeviceKind::Android => Platform::Android,
            DeviceKind::Linux => Platform::Linux,
            DeviceKind::Windows => Platform::Windows,
        };
        Arc::new(Self {
            dialer: Default::default(),
            state: Mutex::new(State {
                identity: Identity::generate(&display_name, platform),
                hub: None,
            }),
        })
    }

    /// A client restored from [`Client::export_state`].
    #[uniffi::constructor]
    pub fn restore(state: Vec<u8>) -> Result<Arc<Self>, MaulError> {
        let state = serde_json::from_slice(&state).map_err(|error| MaulError::BadState {
            reason: error.to_string(),
        })?;
        Ok(Arc::new(Self {
            dialer: Default::default(),
            state: Mutex::new(state),
        }))
    }

    /// Everything needed to restore this client. It holds private keys:
    /// keep it in the Keychain, never in logs or plain files.
    pub fn export_state(&self) -> Vec<u8> {
        serde_json::to_vec(&*self.state.lock().unwrap()).expect("state serialization cannot fail")
    }

    /// The paired hub's name, if any.
    pub fn hub_name(&self) -> Option<String> {
        let state = self.state.lock().unwrap();
        state.hub.as_ref().map(|hub| hub.name.clone())
    }
}

#[uniffi::export(async_runtime = "tokio")]
impl Client {
    /// Pairs with the hub that showed `link`, waiting for its approval.
    /// Save [`Client::export_state`] afterwards.
    pub async fn pair(&self, link: String) -> Result<(), MaulError> {
        // Pairing works on a copy, so a failure leaves the state untouched.
        let mut identity = self.copy_state().identity;
        let hub = remote::pair(&mut identity, &link).await?;
        *self.state.lock().unwrap() = State {
            identity,
            hub: Some(hub),
        };
        Ok(())
    }

    /// Sends an OpenAI chat request to the paired hub. `body_json` is the
    /// request body: `messages`, and optionally `tools` and the rest.
    pub async fn respond(
        &self,
        body_json: String,
        max_output_tokens: u32,
    ) -> Result<Arc<ReplyStream>, MaulError> {
        let body: serde_json::Value =
            serde_json::from_str(&body_json).map_err(|error| MaulError::BadArgument {
                reason: error.to_string(),
            })?;
        let State { identity, hub } = self.copy_state();
        let hub = hub.ok_or(MaulError::NotPaired)?;
        let session = self.dialer.connect(&identity, &hub).await?;
        let request_id = uuid::Uuid::now_v7();
        let kind = if body.get("tools").is_some() {
            StepKind::ToolChoice
        } else {
            StepKind::Other
        };
        let reply = session
            .infer(Infer {
                v: V1,
                request_id,
                step: Step {
                    kind,
                    // A rough four bytes per token.
                    est_prompt_tokens: u32::try_from(body_json.len() / 4).unwrap_or(u32::MAX),
                    max_output_tokens,
                    needs: None,
                    data_locality: None,
                    privacy: Privacy::DevicesOnly,
                    latency_budget_ms: 30_000,
                    trace_id: request_id.to_string(),
                },
                model: "auto".to_string(),
                body,
                deadline_ms: None,
            })
            .await?;
        Ok(Arc::new(ReplyStream {
            inner: tokio::sync::Mutex::new((session, reply)),
        }))
    }
}

impl Client {
    fn copy_state(&self) -> State {
        serde_json::from_slice(&self.export_state()).expect("state round-trips")
    }
}

/// A streamed answer. Dropping it closes the connection.
#[derive(uniffi::Object)]
pub struct ReplyStream {
    // The session is held so its connection outlives the reply.
    inner: tokio::sync::Mutex<(Session, remote::Reply)>,
}

#[uniffi::export(async_runtime = "tokio")]
impl ReplyStream {
    /// The next piece of the answer, or `None` when it is complete.
    pub async fn next(&self) -> Result<Option<ReplyDelta>, MaulError> {
        let delta = self.inner.lock().await.1.next().await?;
        Ok(delta.map(|delta| ReplyDelta {
            content: delta.content,
            reasoning: delta.reasoning,
            tool_calls_json: delta
                .tool_calls
                .map(|calls| serde_json::Value::Array(calls).to_string()),
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn state_survives_export_and_restore() {
        let client = Client::create("Phone".to_string(), DeviceKind::Ios);
        let restored = Client::restore(client.export_state()).unwrap();
        assert_eq!(restored.export_state(), client.export_state());
        assert_eq!(restored.hub_name(), None);
    }

    #[test]
    fn unreadable_state_is_an_error() {
        assert!(matches!(
            Client::restore(b"nonsense".to_vec()),
            Err(MaulError::BadState { .. })
        ));
    }
}
