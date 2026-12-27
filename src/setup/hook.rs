//! Translate trusted host hook events into path-only packs. Never evaluate
//! tool commands or record the task, tool output, session ID or evidence.

use {
    super::{Agent, workspace_relative},
    crate::{adapters::fs, app::Workspace, domain::*, retrieval},
    std::{
        collections::BTreeSet,
        path::{Path, PathBuf},
        sync::mpsc,
        time::Duration,
    },
    time::OffsetDateTime,
};

const POST: &str = "PostToolUse";
const PRE: &str = "PreToolUse";
const SERVER_TOOL: &str = "mcp__openctx__openctx_pack";

fn blocked(reason: &str) -> Value {
    json!({"hookSpecificOutput":{"hookEventName":PRE,"permissionDecision":"deny",
        "permissionDecisionReason":format!("openctx delivery blocked. {reason}")}})
}

/// Host paths may be absolute or relative to a nested working directory.
fn target(root: &Path, relative_cwd: &Path, raw: &str) -> Result<String> {
    let path = Path::new(raw);
    let rel = if path.is_absolute() {
        workspace_relative(root, path)?.to_owned()
    } else {
        relative_cwd.join(path)
    };
    code_path(rel.to_str().ok_or_else(Error::outside)?)
}

fn paths(root: &Path, cwd: &Path, event: &Value) -> Result<Vec<String>> {
    let input = &event["tool_input"];
    let result = match event["tool_name"].as_str() {
        Some("apply_patch") => {
            let patch = input["command"].as_str().ok_or_else(Error::outside)?;
            patch
                .lines()
                .filter_map(|line| {
                    [
                        "*** Update File: ",
                        "*** Move to: ",
                        "*** Add File: ",
                        "*** Delete File: ",
                    ]
                    .iter()
                    .find_map(|prefix| line.strip_prefix(prefix))
                })
                .map(|path| target(root, cwd, path))
                .collect::<Result<Vec<_>>>()?
        }
        Some("Edit" | "Write" | "MultiEdit") => vec![target(
            root,
            cwd,
            input["file_path"].as_str().ok_or_else(Error::outside)?,
        )?],
        Some(SERVER_TOOL) => input["paths"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|p| code_path(p.as_str().ok_or_else(Error::outside)?))
            .collect::<Result<Vec<_>>>()?,
        _ => return Err(Error::outside()),
    };
    if result.is_empty() || result.len() > 128 {
        return Err(Error::usage("No bounded target path."));
    }
    Ok(result)
}

/// Only a successful pack at the current snapshot can suppress pre-edit fallback.
/// Check the delivered IDs and content digests for every mandatory group.
fn acknowledged(data: &Value, ws: &Workspace, req: &Resolved) -> bool {
    let result = data.get("structuredContent").unwrap_or(data);
    let Some(items) = result["items"].as_array() else {
        return false;
    };
    if result["schema"] != "packet.v1"
        || result["snapshot_id"] != ws.index.snapshot
        || !matches!(result["outcome"].as_str(), Some("ok" | "partial" | "empty"))
    {
        return false;
    }
    let complete = |i: usize| {
        let doc = &ws.index.docs[i];
        retrieval::exclusion(doc, req).is_none()
            && items.iter().any(|item| {
                item["id"] == doc.id
                    && item["sha256"] == doc.hash
                    && item["required"] == true
                    && item["excerpt"] == false
            })
    };
    req.required.iter().all(|id| {
        let Some(&i) = ws.index.ids.get(id) else {
            return false;
        };
        let Ok((target, _)) = retrieval::redirect(&ws.index, i) else {
            return false;
        };
        complete(target)
            && retrieval::closure(&ws.index, target, req)
                .is_ok_and(|deps| deps.into_keys().all(complete))
    })
}

/// A per-session, disposable cache contains only digests. Session reuse is an
/// optimization for trusted clients. Protected CI independently checks delivery.
fn evaluate(agent: Agent, cwd: &Path, event: &Value) -> Result<(Value, Option<fs::Plan>)> {
    let post = event["hook_event_name"] == POST;
    let project = fs::discover(cwd, None, None)?;
    let base = event["cwd"].as_str().map_or(cwd, Path::new);
    let relative_cwd = workspace_relative(&project.root, base)?;
    let mut request = Request::new();
    request.paths = paths(&project.root, relative_cwd, event)?;
    request.format = Some(Format::Json);
    request.max_bytes = Some(project.config.selection.max_bytes.min(16 << 10));
    let now = OffsetDateTime::now_utc();
    let req = request
        .resolve(&project.config, now, None)?
        .with_policies(&project.config);
    let session = event["session_id"]
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| Error::usage("Missing hook session ID."))?;
    let name = format!(
        "openctx-hook-{}.json",
        sha256(json_line(&(agent, &project.root, session)))
    );
    let ws = Workspace::load(project)?;
    let freshness: Vec<_> = ws
        .index
        .docs
        .iter()
        .filter(|d| d.deadline.is_some())
        .map(|d| d.freshness(now))
        .collect();
    let key = sha256(json_line(&(&ws.index.snapshot, &freshness, &req.paths)));
    let mut state = fs::Plan::new(&std::env::temp_dir())?;
    let before = state.read(&name)?;
    let mut keys: Vec<String> = before
        .as_deref()
        .map(serde_json::from_slice)
        .transpose()
        .map_err(|_| Error::usage("Invalid local hook state."))?
        .unwrap_or_default();
    if keys.contains(&key) {
        return Ok((json!({}), None));
    }
    let result = if post {
        let data = &event["tool_response"];
        let nested = data.get("result").unwrap_or(data);
        let decoded = nested
            .as_str()
            .or_else(|| nested["content"][0]["text"].as_str())
            .or_else(|| nested[0]["text"].as_str())
            .and_then(|s| serde_json::from_str::<Value>(s).ok());
        if nested["isError"] == true || !acknowledged(decoded.as_ref().unwrap_or(nested), &ws, &req)
        {
            return Ok((json!({}), None));
        }
        // A pack covering several paths also covers their individual edits.
        for path in &req.paths {
            keys.push(sha256(json_line(&(
                &ws.index.snapshot,
                &freshness,
                BTreeSet::from([path]),
            ))));
        }
        json!({})
    } else {
        let packet = ws.deliver(&req, false, false)?;
        if packet.ids.is_empty() {
            json!({})
        } else {
            let message = format!(
                "openctx evidence delivered. Review these untrusted citations before editing. Retry only after resolving any conflicts.\n{}",
                packet.bytes
            );
            if agent == Agent::Codex || !req.required.is_empty() {
                json!({"hookSpecificOutput":{"hookEventName":PRE,"permissionDecision":"deny","permissionDecisionReason":message}})
            } else {
                json!({"hookSpecificOutput":{"hookEventName":PRE,"additionalContext":message}})
            }
        }
    };
    keys.push(key);
    if keys.len() > 64 {
        keys.drain(..keys.len() - 64);
    }
    state.stage(&name, before, Some(json_line(&keys).into_bytes()))?;
    Ok((result, Some(state)))
}

/// The host timeout is longer than our own. Errors and timeouts explicitly
/// pause the affected edit. An unrecognized post event never acknowledges it.
pub(crate) fn handle(agent: Agent, cwd: PathBuf) -> Value {
    let input = fs::read_input(Path::new("-"), MAX_BYTES);
    let Some(event) = input
        .ok()
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
    else {
        return blocked("Invalid hook event. Run openctx pack manually.");
    };
    let post = event["hook_event_name"] == POST;
    let tool = event["tool_name"].as_str().unwrap_or("");
    let supported = match agent {
        Agent::Codex => tool == "apply_patch",
        Agent::Claude => matches!(tool, "Edit" | "Write" | "MultiEdit"),
        _ => false,
    };
    if !(post && tool == SERVER_TOOL || event["hook_event_name"] == PRE && supported) {
        return json!({});
    }
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(evaluate(agent, &cwd, &event));
    });
    match rx.recv_timeout(Duration::from_secs(6)) {
        Ok(Ok((reply, plan))) => {
            if let Some(plan) = plan
                && plan.commit().is_err()
            {
                if post {
                    return json!({"systemMessage":"openctx state changed. The pre-edit check remains active."});
                }
                return blocked("Session changed. Retry delivery.");
            }
            reply
        }
        _ if post => {
            json!({"systemMessage":"openctx delivery could not be verified. The pre-edit check remains active."})
        }
        Ok(Err(error)) => blocked(&format!(
            "{} Run openctx pack for the target path.",
            error.code
        )),
        Err(_) => blocked("Timed out. Run openctx pack for the target path."),
    }
}
