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

pub(super) const INSTRUCTIONS: &str = r#"Before implementation, review or delegation call openctx_pack, for example {"task":"change retries","paths":["src/send.rs"]}. If files are unknown, send task alone. Repeat with exact workspace-relative file paths before editing, including shell writes. Directories do not cover their children. Reuse only within the same scope and snapshot. Read excerpts in full. On empty check paths, omissions and tests. Drafts are excluded by default. Turn each required rule into a behavior check and report the result. Resolve errors before proceeding. Pause the affected action if required evidence is unavailable."#;

pub(super) const EMPTY_HINT: &str = "Drafts are excluded. Follow the project glossary, linked decisions and tests. For draft review only, authorized local authors can use openctx search TERM --all-statuses.";
pub(super) const DRAFT_HINT: &str = "Draft excluded. Authorized local authors can run openctx check --strict and try openctx pack --allow-drafts --require ID for review. Recheck ordinary delivery after approval.";
pub(super) const OWNER_HINT: &str = "Drafts are excluded. Consult linked decisions and tests. If a rule is needed, ask the owner to check sources, trust and expiry.";

/// Each tool has one strict, bounded input schema. The CLI resolver checks the
/// remaining semantics (e.g. paths, qualified names and incompatible budgets).
pub(super) fn list() -> Vec<Tool> {
    let paths = json!({"type":"array","maxItems":MAX_INPUTS,
        "description":"Exact files relative to the workspace, e.g. src/send.rs. Omit unknown files. Directories and globs do not expand.",
        "items":{"type":"string","minLength":1}});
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
            r#"Select required rules and cited evidence. Use {"task":"change retries","paths":["src/send.rs"]}. Recheck with actual file paths before editing."#,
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
    let invalid = || {
        Error::usage(if tool.name == "openctx_pack" {
            r#"Use {"task":"change retries","paths":["src/send.rs"]}. Omit unknown paths and check the tool bounds."#
        } else {
            "Use the documented tool arguments and bounds."
        })
    };
    if tool.name == "openctx_pack"
        && (args.contains_key("known_paths") || args.contains_key("query"))
    {
        return Err(Error::usage(
            r#"Use task instead of query and paths instead of known_paths. Example {"task":"change retries","paths":["src/send.rs"]}."#,
        ));
    }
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
    if request.paths.iter().any(|p| code_path(p).is_err()) {
        return Err(Error::usage(
            "Supply a workspace-relative file such as src/send.rs. Omit paths if unknown and retry with files before editing.",
        ));
    }
    if request.budget.is_some() {
        request.tokenizer = Some("cl100k_base".into());
    }
    request.format = Some(Format::Json);
    Ok((operation, request))
}
