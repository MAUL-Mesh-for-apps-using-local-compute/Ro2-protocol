//! Step metadata carried on every `infer`, per `PROTOCOL.md` §4.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StepKind {
    Classify,
    Extract,
    ToolChoice,
    Verify,
    Rewrite,
    Plan,
    Write,
    Summarize,
    Reason,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Need {
    ToolCalling,
    JsonSchema,
    Vision,
    LongContext,
    Reasoning,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DataLocality {
    Phone,
    Any,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Privacy {
    DevicesOnly,
    AppleCloud,
    AnyCloud,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Step {
    pub kind: StepKind,
    pub est_prompt_tokens: u32,
    pub max_output_tokens: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub needs: Option<Vec<Need>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data_locality: Option<DataLocality>,
    pub privacy: Privacy,
    pub latency_budget_ms: u32,
    pub trace_id: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn step_round_trips_from_fixture() {
        let json = include_str!("../../../spec/examples/valid/step.json");
        let step: Step = serde_json::from_str(json).unwrap();
        assert_eq!(step.kind, StepKind::Extract);
        assert_eq!(
            step.needs.as_deref(),
            Some(&[Need::ToolCalling, Need::JsonSchema][..])
        );
        let reserialized = serde_json::to_value(&step).unwrap();
        let original: serde_json::Value = serde_json::from_str(json).unwrap();
        assert_eq!(reserialized, original);
    }

    #[test]
    fn step_rejects_unknown_kind() {
        let json = include_str!("../../../spec/examples/invalid/step_unknown_kind.json");
        assert!(serde_json::from_str::<Step>(json).is_err());
    }
}
