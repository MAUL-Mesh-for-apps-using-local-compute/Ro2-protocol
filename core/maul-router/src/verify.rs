//! Router v2's verifier (`ARCHITECTURE.md` §6): checks a result against the
//! request's own schema, so that a bad one can be retried one tier up.
//!
//! It judges form only. A well-formed call to the wrong tool passes, and so
//! does answering without any call.

use maul_proto::StepKind;
use serde_json::Value;

/// The score below which a step of this kind is escalated, or `None` if the
/// kind is not verified.
pub fn threshold(kind: StepKind) -> Option<f64> {
    matches!(
        kind,
        StepKind::Extract | StepKind::ToolChoice | StepKind::Plan
    )
    .then_some(1.0)
}

fn has_type(value: &Value, expected: &str) -> bool {
    match expected {
        "object" => value.is_object(),
        "array" => value.is_array(),
        "string" => value.is_string(),
        "integer" => value.is_i64() || value.is_u64(),
        "number" => value.is_number(),
        "boolean" => value.is_boolean(),
        "null" => value.is_null(),
        _ => true,
    }
}

/// The parts of JSON Schema that tool definitions commonly use: `type`,
/// `required`, `properties`, `items` and `enum`.
fn fits(value: &Value, schema: &Value) -> bool {
    if let Some(kind) = schema["type"].as_str() {
        if !has_type(value, kind) {
            return false;
        }
    }
    if let Some(allowed) = schema["enum"].as_array() {
        if !allowed.contains(value) {
            return false;
        }
    }
    if let Some(object) = value.as_object() {
        let required = schema["required"].as_array().into_iter().flatten();
        if !required
            .filter_map(Value::as_str)
            .all(|key| object.contains_key(key))
        {
            return false;
        }
        if let Some(properties) = schema["properties"].as_object() {
            if !object
                .iter()
                .all(|(key, value)| properties.get(key).is_some_and(|s| fits(value, s)))
            {
                return false;
            }
        }
    }
    match value.as_array() {
        Some(items) => items.iter().all(|item| fits(item, &schema["items"])),
        None => true,
    }
}

/// The share of `calls` (name, arguments as JSON text) that name one of
/// `tools` (OpenAI form) with arguments fitting it. 1.0 when there are none.
pub fn tool_call_score(tools: &Value, calls: &[(String, String)]) -> f64 {
    if calls.is_empty() {
        return 1.0;
    }
    let good = calls
        .iter()
        .filter(|(name, arguments)| {
            let function = tools
                .as_array()
                .into_iter()
                .flatten()
                .map(|tool| &tool["function"])
                .find(|function| function["name"] == name.as_str());
            function.is_some_and(|function| {
                serde_json::from_str::<Value>(arguments)
                    .is_ok_and(|args| args.is_object() && fits(&args, &function["parameters"]))
            })
        })
        .count();
    good as f64 / calls.len() as f64
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn score(name: &str, arguments: &str) -> f64 {
        let tools = json!([{"type": "function", "function": {"name": "area", "parameters": {
            "type": "object",
            "required": ["base"],
            "properties": {
                "base": {"type": "integer"},
                "unit": {"type": "string", "enum": ["m", "ft"]},
                "sides": {"type": "array", "items": {"type": "number"}}
            }
        }}}]);
        tool_call_score(&tools, &[(name.into(), arguments.into())])
    }

    #[test]
    fn accepts_a_call_that_fits() {
        assert_eq!(
            score("area", r#"{"base": 3, "unit": "m", "sides": [1.5]}"#),
            1.0
        );
        assert_eq!(tool_call_score(&json!([]), &[]), 1.0);
    }

    #[test]
    fn rejects_calls_that_do_not() {
        for (name, arguments) in [
            ("volume", r#"{"base": 3}"#),
            ("area", "not json"),
            ("area", "[]"),
            ("area", "{}"),
            ("area", r#"{"base": "3"}"#),
            ("area", r#"{"base": 3, "unit": "cm"}"#),
            ("area", r#"{"base": 3, "sides": ["x"]}"#),
            ("area", r#"{"base": 3, "extra": 1}"#),
        ] {
            assert_eq!(score(name, arguments), 0.0, "{name} {arguments}");
        }
    }

    #[test]
    fn only_checkable_kinds_have_a_threshold() {
        assert_eq!(threshold(StepKind::ToolChoice), Some(1.0));
        assert_eq!(threshold(StepKind::Write), None);
    }
}
