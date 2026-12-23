//! Rule of Two v1 messages, per `PROTOCOL.md` §2, §3 and §7.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::common::{ErrorCode, NetworkPath, Platform, Sdk, Thermal, V1};
use crate::step::Step;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClientInfo {
    pub sdk: Sdk,
    pub sdk_version: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app_id: Option<String>,
    pub os: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Hello {
    pub v: V1,
    pub versions: Vec<u32>,
    pub device_cert: String,
    pub pass: String,
    pub client: ClientInfo,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HubInfo {
    pub name: String,
    pub platform: Platform,
    pub hub_version: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelInfo {
    pub id: String,
    pub context: u32,
    pub tools: bool,
    pub json_schema: bool,
    pub vision: bool,
    pub reasoning: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Capabilities {
    pub models: Vec<ModelInfo>,
    pub max_concurrent: u32,
    pub features: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Quota {
    pub requests_per_min: u32,
    pub seconds_left_today: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HelloOk {
    pub v: V1,
    pub version: u32,
    pub device_cert: String,
    pub hub: HubInfo,
    pub capabilities: Capabilities,
    pub quota: Quota,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PresenceSub {
    pub v: V1,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interval_ms: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Presence {
    pub v: V1,
    pub models_loaded: Vec<String>,
    pub free_memory_mb: u32,
    pub queue_depth: u32,
    pub on_power: bool,
    pub thermal: Thermal,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub p50_latency_ms: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub network: Option<NetworkPath>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Infer {
    pub v: V1,
    pub request_id: Uuid,
    pub step: Step,
    /// A model `id`, or the literal string `"auto"`.
    pub model: String,
    /// An OpenAI chat completions request body (`stream: true`); fields
    /// beyond `stream` are passed through opaquely to the backend.
    pub body: serde_json::Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deadline_ms: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Delta {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_calls: Option<Vec<serde_json::Value>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reasoning: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Chunk {
    pub v: V1,
    pub request_id: Uuid,
    pub delta: Delta,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub index: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Usage {
    pub prompt_tokens: u64,
    pub completion_tokens: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Done {
    pub v: V1,
    pub request_id: Uuid,
    pub model: String,
    pub usage: Usage,
    pub ttft_ms: u64,
    pub latency_ms: u64,
    pub finish_reason: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cached_tokens: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Embed {
    pub v: V1,
    pub request_id: Uuid,
    pub model: String,
    pub input: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EmbedResult {
    pub v: V1,
    pub request_id: Uuid,
    pub vectors: Vec<Vec<f64>>,
    pub model: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cancel {
    pub v: V1,
    pub request_id: Uuid,
}

/// A pass revocation object, per `PROTOCOL.md` §5.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Revocation {
    pub pass_id: String,
    /// ISO 8601 timestamp; kept as an opaque string in this crate — callers
    /// that need to compare times parse it themselves.
    pub revoked_at: String,
    pub issuer: String,
    pub sig: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Revoke {
    pub v: V1,
    pub revocation: Revocation,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ping {
    pub v: V1,
    pub nonce: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pong {
    pub v: V1,
    pub nonce: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Error {
    pub v: V1,
    pub code: ErrorCode,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub request_id: Option<Uuid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retry_after_ms: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PairRequest {
    pub v: V1,
    pub device_cert: String,
    pub proof: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PairOk {
    pub v: V1,
    pub device_cert: String,
    pub pass: String,
    pub owner_root_public_key: String,
}

/// Every Rule of Two v1 frame payload, tagged on `"type"` per `PROTOCOL.md` §1.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum Message {
    #[serde(rename = "hello")]
    Hello(Hello),
    #[serde(rename = "hello_ok")]
    HelloOk(HelloOk),
    #[serde(rename = "presence_sub")]
    PresenceSub(PresenceSub),
    #[serde(rename = "presence")]
    Presence(Presence),
    #[serde(rename = "infer")]
    Infer(Infer),
    #[serde(rename = "chunk")]
    Chunk(Chunk),
    #[serde(rename = "done")]
    Done(Done),
    #[serde(rename = "embed")]
    Embed(Embed),
    #[serde(rename = "embed_result")]
    EmbedResult(EmbedResult),
    #[serde(rename = "cancel")]
    Cancel(Cancel),
    #[serde(rename = "revoke")]
    Revoke(Revoke),
    #[serde(rename = "ping")]
    Ping(Ping),
    #[serde(rename = "pong")]
    Pong(Pong),
    #[serde(rename = "error")]
    Error(Error),
    #[serde(rename = "pair_request")]
    PairRequest(PairRequest),
    #[serde(rename = "pair_ok")]
    PairOk(PairOk),
}

#[cfg(test)]
mod tests {
    use super::*;

    macro_rules! round_trip_fixture_test {
        ($name:ident, $file:literal) => {
            #[test]
            fn $name() {
                let json = include_str!(concat!("../../../spec/examples/valid/", $file));
                let msg: Message = serde_json::from_str(json).unwrap();
                let reserialized = serde_json::to_value(&msg).unwrap();
                let original: serde_json::Value = serde_json::from_str(json).unwrap();
                assert_eq!(reserialized, original, "round-trip mismatch for {}", $file);
            }
        };
    }

    round_trip_fixture_test!(hello_round_trips, "hello.json");
    round_trip_fixture_test!(hello_ok_round_trips, "hello_ok.json");
    round_trip_fixture_test!(presence_sub_round_trips, "presence_sub.json");
    round_trip_fixture_test!(presence_round_trips, "presence.json");
    round_trip_fixture_test!(infer_round_trips, "infer.json");
    round_trip_fixture_test!(chunk_round_trips, "chunk.json");
    round_trip_fixture_test!(done_round_trips, "done.json");
    round_trip_fixture_test!(embed_round_trips, "embed.json");
    round_trip_fixture_test!(embed_result_round_trips, "embed_result.json");
    round_trip_fixture_test!(cancel_round_trips, "cancel.json");
    round_trip_fixture_test!(revoke_round_trips, "revoke.json");
    round_trip_fixture_test!(ping_round_trips, "ping.json");
    round_trip_fixture_test!(pong_round_trips, "pong.json");
    round_trip_fixture_test!(error_round_trips, "error.json");
    round_trip_fixture_test!(pair_request_round_trips, "pair_request.json");
    round_trip_fixture_test!(pair_ok_round_trips, "pair_ok.json");

    macro_rules! rejects_invalid_fixture_test {
        ($name:ident, $file:literal) => {
            #[test]
            fn $name() {
                let json = include_str!(concat!("../../../spec/examples/invalid/", $file));
                assert!(
                    serde_json::from_str::<Message>(json).is_err(),
                    "expected {} to fail to deserialize",
                    $file
                );
            }
        };
    }

    rejects_invalid_fixture_test!(
        chunk_missing_request_id_rejected,
        "chunk_missing_request_id.json"
    );
    rejects_invalid_fixture_test!(error_unknown_code_rejected, "error_unknown_code.json");
    rejects_invalid_fixture_test!(hello_missing_pass_rejected, "hello_missing_pass.json");
    rejects_invalid_fixture_test!(
        hello_unknown_property_rejected,
        "hello_unknown_property.json"
    );
    rejects_invalid_fixture_test!(hello_wrong_v_type_rejected, "hello_wrong_v_type.json");
    rejects_invalid_fixture_test!(infer_bad_model_type_rejected, "infer_bad_model_type.json");
    rejects_invalid_fixture_test!(infer_bad_request_id_rejected, "infer_bad_request_id.json");
    rejects_invalid_fixture_test!(
        presence_negative_queue_depth_rejected,
        "presence_negative_queue_depth.json"
    );
    rejects_invalid_fixture_test!(revoke_missing_sig_rejected, "revoke_missing_sig.json");
}
