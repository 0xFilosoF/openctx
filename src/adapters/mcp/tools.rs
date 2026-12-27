//! An allowlist shared by tool discovery and argument decoding.
//!
//! Do not deserialize arbitrary request.v1 values from a client. Only the host
//! controls workspace, clock, eligibility, audit views and Git comparisons.

use {
    crate::domain::*,
    rmcp::model::{JsonObject, Tool, ToolAnnotations},
};

pub(super) const MAX_RESULT: usize = 256 << 10;
const MAX_INPUTS: usize = 128;
const MAX_HITS: usize = 50;

pub(super) const INSTRUCTIONS: &str = "Before your first implementation, review or delegation in a new scope, call `openctx_pack` with the task and known paths. Reuse the result while the scope and snapshot stay current. Fetch the complete rule when a relevant excerpt is incomplete. If required evidence is unavailable, pause the affected action and report the missing rule.";

/// Each tool has one strict, bounded input schema. The CLI resolver checks the
/// remaining semantics (e.g. paths, qualified names and incompatible budgets).
pub(super) fn list() -> Vec<Tool> {
    let paths = json!({"type":"array","maxItems":MAX_INPUTS,"items":{"type":"string"}});
    let snapshot = json!({"type":"string","pattern":"^[a-f0-9]{64}$"});
    let task = json!({"type":"string","maxLength":TASK_LIMIT});
    let role = json!({"type":"string","pattern":"^[a-z][a-z0-9-]{0,31}$"});
    let mut pack = json!({
        "task":task,"paths":paths,"role":role,
        "required":{"type":"array","maxItems":64,"items":{"type":"string"}},
        "max_bytes":{"type":"integer","minimum":512,"maximum":MAX_RESULT},
        "max_items":{"type":"integer","minimum":1,"maximum":64},
        "expect_snapshot":snapshot
    });
    if cfg!(feature = "tokenizer") {
        pack["budget"] = json!({"type":"integer","minimum":128,"maximum":65536,"description":"cl100k_base tokens. Omit max_bytes."});
    }
    let definitions = [
        (
            "openctx_pack",
            "Select complete required rules and optional cited evidence for a task or changed paths.",
            pack,
            vec![],
        ),
        (
            "openctx_search",
            "Find eligible rule IDs without following the graph.",
            json!({"query":task,"paths":paths,"role":role,"limit":{"type":"integer","minimum":1,"maximum":MAX_HITS}}),
            vec!["query"],
        ),
        (
            "openctx_get",
            "Read a complete eligible rule by qualified ID at the expected snapshot.",
            json!({"id":{"type":"string"},"expect_snapshot":snapshot}),
            vec!["id"],
        ),
        (
            "openctx_impact",
            "List rules and owners affected by explicit workspace-relative paths.",
            json!({"paths":paths}),
            vec!["paths"],
        ),
    ];
    definitions.into_iter().map(|(name,description,properties,required)| {
        let mut schema=json!({"type":"object","properties":properties,"required":required,"additionalProperties":false});
        if name == "openctx_pack" {
            schema["anyOf"]=json!([{"required":["task"]},{"required":["paths"]},{"required":["required"]}]);
        }
        if name == "openctx_impact" {
            schema["properties"]["paths"]["minItems"]=json!(1);
        }
        Tool::new(name,description,schema.as_object().unwrap().clone())
            .with_annotations(ToolAnnotations::new().read_only(true).destructive(false).idempotent(true).open_world(false))
    }).collect()
}

pub(super) enum Operation {
    Pack,
    Search(usize),
    Get(String),
    Impact,
}

/// Check the advertised keys before projecting them into the common request.
pub(super) fn decode(tool: &Tool, mut args: JsonObject) -> Result<(Operation, Request)> {
    let invalid = || Error::usage("Use the documented tool arguments and bounds.");
    if args
        .iter()
        .any(|(key, value)| tool.input_schema["properties"].get(key).is_none() || value.is_null())
    {
        return Err(invalid());
    }
    let string = |v: Option<Value>| match v {
        Some(Value::String(s)) if !s.trim().is_empty() => Ok(s),
        _ => Err(invalid()),
    };
    let operation = match tool.name.as_ref() {
        "openctx_pack" => Operation::Pack,
        "openctx_get" => {
            let id = string(args.remove("id"))?;
            args.insert("required".into(), json!([id]));
            Operation::Get(id)
        }
        "openctx_search" => {
            let query = string(args.remove("query"))?;
            args.insert("task".into(), json!(query));
            args.insert("link_depth".into(), json!(0));
            let limit = args.remove("limit").map_or(Ok(10), |n| {
                n.as_u64()
                    .filter(|n| (1..=MAX_HITS as u64).contains(n))
                    .ok_or_else(invalid)
            })?;
            Operation::Search(limit as usize)
        }
        "openctx_impact" => Operation::Impact,
        _ => return Err(invalid()),
    };
    args.insert("schema".into(), json!("request.v1"));
    let mut request: Request =
        serde_json::from_value(Value::Object(args)).map_err(|_| invalid())?;
    if request.paths.len() > MAX_INPUTS
        || request.required.len() > 64
        || request.max_bytes.is_some_and(|n| n > MAX_RESULT)
        || request.budget.is_some_and(|n| n > 65536)
    {
        return Err(invalid());
    }
    if request.budget.is_some() {
        request.tokenizer = Some("cl100k_base".into());
    }
    request.format = Some(Format::Json);
    Ok((operation, request))
}
