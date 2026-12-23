//! Loading BFCL cases and judging answers. A simplified version of BFCL's
//! checker: numbers compare by value and strings ignore case and
//! punctuation, so scores are not comparable with the public leaderboard.

use std::path::Path;

use anyhow::Context;
use serde_json::{json, Map, Value};

pub const CATEGORIES: [&str; 3] = ["simple", "multiple", "irrelevance"];

pub struct Case {
    pub id: String,
    pub category: &'static str,
    pub messages: Value,
    pub tools: Value,
    /// Acceptable calls; empty means the right answer is to call nothing.
    pub expected: Vec<(String, Map<String, Value>)>,
}

/// OpenAI function names may not contain dots.
fn safe_name(name: &str) -> String {
    name.replace('.', "_")
}

/// BFCL uses Python type names; JSON Schema does not.
fn to_schema(value: &mut Value) {
    match value {
        Value::Object(map) => {
            if let Some(Value::String(kind)) = map.get_mut("type") {
                let new = match kind.as_str() {
                    "dict" => "object",
                    "float" => "number",
                    "tuple" => "array",
                    "any" => "string",
                    other => other,
                };
                *kind = new.to_string();
            }
            map.values_mut().for_each(to_schema);
        }
        Value::Array(items) => items.iter_mut().for_each(to_schema),
        _ => {}
    }
}

fn lines(path: &Path) -> anyhow::Result<Vec<Value>> {
    let text = std::fs::read_to_string(path)
        .with_context(|| format!("{} (run scripts/fetch-bfcl.sh)", path.display()))?;
    text.lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| Ok(serde_json::from_str(line)?))
        .collect()
}

/// Loads up to `limit` cases of each category.
pub fn load(dir: &Path, limit: usize) -> anyhow::Result<Vec<Case>> {
    let mut cases = Vec::new();
    for category in CATEGORIES {
        let file = format!("BFCL_v3_{category}.json");
        let answers = if category == "irrelevance" {
            Vec::new()
        } else {
            lines(&dir.join("possible_answer").join(&file))?
        };
        for row in lines(&dir.join(&file))?.into_iter().take(limit) {
            let id = row["id"].as_str().context("case without id")?.to_string();
            let expected = answers
                .iter()
                .find(|a| a["id"] == row["id"])
                .and_then(|a| a["ground_truth"].as_array())
                .map(|calls| {
                    calls
                        .iter()
                        .filter_map(|call| call.as_object()?.iter().next())
                        .filter_map(|(name, args)| {
                            Some((safe_name(name), args.as_object()?.clone()))
                        })
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            anyhow::ensure!(
                category == "irrelevance" || !expected.is_empty(),
                "no answer for {id}"
            );
            let tools = row["function"]
                .as_array()
                .context("case without functions")?
                .iter()
                .map(|function| {
                    let mut function = function.clone();
                    function["name"] =
                        safe_name(function["name"].as_str().unwrap_or_default()).into();
                    to_schema(&mut function["parameters"]);
                    json!({"type": "function", "function": function})
                })
                .collect::<Vec<_>>();
            cases.push(Case {
                id,
                category,
                messages: row["question"][0].clone(),
                tools: tools.into(),
                expected,
            });
        }
    }
    Ok(cases)
}

fn plain(text: &str) -> String {
    text.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

fn matches(accepted: &Value, got: &Value) -> bool {
    match (accepted, got) {
        (Value::Number(a), Value::Number(b)) => a.as_f64() == b.as_f64(),
        (Value::String(a), Value::String(b)) => plain(a) == plain(b),
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| matches(a, b))
        }
        // Inside nested objects each key again lists its accepted values.
        (Value::Object(a), Value::Object(b)) => arguments_match(a, b),
        (a, b) => a == b,
    }
}

/// `expected` maps each parameter to its accepted values; `""` among them
/// means the parameter may be left out.
fn arguments_match(expected: &Map<String, Value>, got: &Map<String, Value>) -> bool {
    got.keys().all(|key| expected.contains_key(key))
        && expected.iter().all(|(key, accepted)| {
            let one = std::slice::from_ref(accepted);
            let accepted = accepted.as_array().map_or(one, Vec::as_slice);
            match got.get(key) {
                Some(value) => accepted.iter().any(|a| matches(a, value)),
                None => accepted.iter().any(|a| a == ""),
            }
        })
}

/// Whether the calls made (name, arguments as JSON text) answer the case.
pub fn correct(case: &Case, calls: &[(String, String)]) -> bool {
    calls.len() == case.expected.len()
        && case
            .expected
            .iter()
            .zip(calls)
            .all(|((name, expected), (got_name, got))| {
                name == got_name
                    && serde_json::from_str::<Map<String, Value>>(got)
                        .is_ok_and(|got| arguments_match(expected, &got))
            })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn case(expected: Value) -> Case {
        Case {
            id: "t".into(),
            category: "simple",
            messages: json!([]),
            tools: json!([]),
            expected: vec![("area".into(), expected.as_object().unwrap().clone())],
        }
    }

    fn call(args: &str) -> Vec<(String, String)> {
        vec![("area".into(), args.into())]
    }

    #[test]
    fn judges_arguments() {
        let case = case(json!({"base": [10], "unit": ["Metres", ""]}));
        assert!(correct(&case, &call(r#"{"base": 10.0}"#)));
        assert!(correct(&case, &call(r#"{"base": 10, "unit": "metres."}"#)));
        assert!(!correct(&case, &call(r#"{"base": 11}"#)));
        assert!(!correct(&case, &call(r#"{"unit": "metres"}"#)));
        assert!(!correct(&case, &call(r#"{"base": 10, "extra": 1}"#)));
        assert!(!correct(&case, &call("not json")));
        assert!(!correct(&case, &[]));
    }

    #[test]
    fn irrelevance_wants_no_call() {
        let mut case = case(json!({}));
        case.expected.clear();
        assert!(correct(&case, &[]));
        assert!(!correct(&case, &call("{}")));
    }

    #[test]
    fn converts_python_types() {
        let mut schema = json!({"type": "dict", "properties": {"x": {"type": "float"}}});
        to_schema(&mut schema);
        assert_eq!(
            schema,
            json!({"type": "object", "properties": {"x": {"type": "number"}}})
        );
    }
}
