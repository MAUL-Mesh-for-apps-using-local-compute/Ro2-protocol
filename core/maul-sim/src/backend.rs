//! Fake inference backends for devices in a [`crate::SimMesh`].

use maul_proto::{Chunk, Delta, Done, Error as ProtoError, ErrorCode, Message, Usage, V1};
use rand::RngExt;
use rand_chacha::ChaCha8Rng;

/// Something a virtual device can call to answer an `infer`/`embed`
/// request. Given the shared network RNG so a backend's own randomness
/// (error injection, chunk count) stays part of one deterministic seed.
pub trait FakeBackend {
    fn handle(&mut self, rng: &mut ChaCha8Rng, request: &Message) -> Vec<Message>;
}

/// A backend that answers every `infer` with a fixed number of `chunk`s
/// then a `done`, or — with probability `error_rate` — a single `error`
/// instead. Ignores `embed` (returns no response), since no scenario in
/// this gate needs it.
pub struct ScriptedBackend {
    pub model: String,
    pub chunks_per_reply: u32,
    pub error_rate: f64,
}

impl ScriptedBackend {
    pub fn new(model: impl Into<String>) -> Self {
        Self {
            model: model.into(),
            chunks_per_reply: 1,
            error_rate: 0.0,
        }
    }

    pub fn with_error_rate(mut self, error_rate: f64) -> Self {
        self.error_rate = error_rate;
        self
    }
}

impl FakeBackend for ScriptedBackend {
    fn handle(&mut self, rng: &mut ChaCha8Rng, request: &Message) -> Vec<Message> {
        let Message::Infer(infer) = request else {
            return Vec::new();
        };
        if rng.random_bool(self.error_rate) {
            return vec![Message::Error(ProtoError {
                v: V1,
                code: ErrorCode::ModelUnavailable,
                message: "simulated backend failure".to_string(),
                request_id: Some(infer.request_id),
                retry_after_ms: None,
            })];
        }
        let mut messages: Vec<Message> = (0..self.chunks_per_reply)
            .map(|i| {
                Message::Chunk(Chunk {
                    v: V1,
                    request_id: infer.request_id,
                    delta: Delta {
                        content: Some(format!("chunk {i}")),
                        tool_calls: None,
                        reasoning: None,
                    },
                    index: Some(i),
                })
            })
            .collect();
        messages.push(Message::Done(Done {
            v: V1,
            request_id: infer.request_id,
            model: self.model.clone(),
            usage: Usage {
                prompt_tokens: infer.step.est_prompt_tokens as u64,
                completion_tokens: self.chunks_per_reply as u64,
            },
            ttft_ms: 0,
            latency_ms: 0,
            finish_reason: "stop".to_string(),
            cached_tokens: None,
        }));
        messages
    }
}
