//! One-command, project-scoped setup and read-only capability checks.

mod evidence;
pub(crate) mod hook;
mod initial;
mod settings;
pub(crate) use initial::init;

use {
    crate::{
        adapters::fs::{self, Plan},
        app::Workspace,
        domain::*,
        retrieval,
    },
    clap::ValueEnum,
    serde::{Deserialize, Serialize},
    settings::{Asset, Ownership, Route},
    std::{
        collections::{BTreeMap, BTreeSet},
        path::Path,
    },
    time::OffsetDateTime,
};

const RECEIPT: &str = ".openctx/clients.json";
const FIRST_TASK: &str = "Use openctx-author to check for an existing rule and inspect the README, ADRs and tests. Find one behavior that an existing test requires. Show its name and source lines, explain the decision in one sentence, flag uncertainty and propose the narrowest affected path. Leave one sourced proposal with status: draft for review. If evidence is missing, ask which behavior the team wants to protect.";

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Deserialize, Serialize, ValueEnum)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Agent {
    Codex,
    Claude,
    Opencode,
    Pi,
}

pub(crate) enum Operation {
    Add {
        agent: Agent,
        root: Option<String>,
        empty: bool,
        no_mcp: bool,
        no_hooks: bool,
    },
    Remove(Agent),
    Status,
}

fn conflict() -> Error {
    Error::new(
        7,
        "WRITE_CONFLICT",
        "A project entry conflicts with openctx. Review existing settings and local edits first.",
    )
}

#[derive(Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Receipt {
    clients: BTreeMap<Agent, Route>,
    owned: BTreeMap<String, Ownership>,
}

impl Receipt {
    fn assets(&self) -> BTreeMap<String, Asset> {
        self.clients
            .iter()
            .flat_map(|(&agent, &route)| agent.assets(route))
            .map(|a| (a.path.clone(), a))
            .collect()
    }
    fn decode(bytes: Option<&[u8]>) -> Result<Self> {
        bytes
            .map(|b| serde_json::from_slice(b).map_err(|_| conflict()))
            .transpose()
            .map(Option::unwrap_or_default)
    }

    /// Never label client behavior verified from configuration bytes alone.
    fn report(&self, plan: &Plan) -> Value {
        let mut clients = BTreeMap::new();
        for &agent in Agent::value_variants() {
            let Some(&route) = self.clients.get(&agent) else {
                clients.insert(agent, json!({"state":"missing"}));
                continue;
            };
            let mut capabilities = BTreeMap::new();
            for asset in agent.assets(route) {
                let state = match plan.read(&asset.path) {
                    Ok(None) => "missing",
                    Ok(Some(bytes))
                        if asset
                            .install(Some(&bytes))
                            .is_ok_and(|(after, _)| after == bytes) =>
                    {
                        if matches!(asset.capability, "reader" | "author") {
                            "verified"
                        } else {
                            "configured"
                        }
                    }
                    _ => "degraded",
                };
                capabilities.insert(asset.capability, state);
            }
            let degraded = capabilities
                .values()
                .any(|s| matches!(*s, "missing" | "degraded"));
            capabilities.entry("mcp").or_insert("disabled");
            capabilities.entry("hooks").or_insert(
                if matches!(agent, Agent::Opencode | Agent::Pi) {
                    "unsupported"
                } else {
                    "disabled"
                },
            );
            clients.insert(agent,json!({"state":if degraded{"degraded"}else{"configured"},"capabilities":capabilities}));
        }
        json!(clients)
    }
}

/// A present, compatible file from another installer is usable but stays unowned.
fn reconcile(
    plan: &mut Plan,
    receipt: &mut Receipt,
    agent: Agent,
    next: Option<Route>,
) -> Result<Vec<String>> {
    let old = receipt.clients.remove(&agent);
    let shared = receipt.assets();
    let mut previous = BTreeMap::new();
    if let Some(route) = old {
        for asset in agent.assets(route) {
            previous.insert(asset.path.clone(), asset);
        }
    }
    let mut desired = BTreeMap::new();
    if let Some(route) = next {
        receipt.clients.insert(agent, route);
        for asset in agent.assets(route) {
            desired.insert(asset.path.clone(), asset);
        }
    }
    let mut preserved = vec![];
    let paths: BTreeSet<_> = previous.keys().chain(desired.keys()).collect();
    for path in paths {
        let before = plan.read(path)?;
        let mut current = before.clone();
        let switching = old
            .zip(next)
            .is_some_and(|(a, b)| a.mcp != b.mcp || a.hooks != b.hooks);
        if let Some(asset) = previous.get(path)
            && !shared.contains_key(path)
            && (!desired.contains_key(path) || switching && asset.capability == "hooks")
        {
            if let Some(bytes) = current.as_deref() {
                if let Some(owner) = receipt.owned.remove(path) {
                    match asset.remove(bytes, &owner) {
                        Ok(data) => current = data,
                        Err(_) => preserved.push(path.clone()),
                    }
                } else {
                    preserved.push(path.clone());
                }
            } else {
                receipt.owned.remove(path);
            }
        }
        if let Some(asset) = desired.get(path) {
            if (previous.contains_key(path) || shared.contains_key(path))
                && let (Some(bytes), Some(owner)) = (current.as_deref(), receipt.owned.get(path))
                && asset.previous_skill(bytes, owner)
            {
                // Issue a new ownership digest. The plan still checks and
                // retains the actual preimage for replacement and rollback.
                current = None;
            }
            let (after, owner) = asset
                .install(current.as_deref())
                .map_err(|e| e.details(json!({"path":path})))?;
            if current.as_deref() != Some(&after) {
                receipt.owned.insert(path.clone(), owner);
            }
            current = Some(after);
        }
        plan.stage(path, before, current)?;
    }
    Ok(preserved)
}

fn route(plan: &Plan, agent: Agent, no_mcp: bool, no_hooks: bool) -> Result<Route> {
    let mcp = !no_mcp;
    let hooks = !no_hooks && matches!(agent, Agent::Codex | Agent::Claude);
    let mut jsonc = false;
    if agent == Agent::Opencode && mcp {
        jsonc = plan.read("opencode.jsonc")?.is_some();
        if jsonc && plan.read("opencode.json")?.is_some() {
            return Err(Error::config(
                "Choose one OpenCode project configuration before setup.",
            ));
        }
    }
    Ok(Route { mcp, hooks, jsonc })
}

/// The CLI canonicalizes its working directory. A host may use a normal
/// Windows drive path or a symlinked parent such as /var on macOS. Match
/// the workspace directory itself and keep the path below it lexical.
/// A pending edit may name a file whose parents do not yet exist.
fn workspace_relative<'a>(root: &Path, path: &'a Path) -> Result<&'a Path> {
    use std::path::Component;

    if !path.is_absolute() || path.components().any(|c| c == Component::ParentDir) {
        return Err(Error::outside());
    }
    if let Ok(relative) = path.strip_prefix(root) {
        return Ok(relative);
    }
    // Never probe a network share or device supplied by a hook.
    #[cfg(windows)]
    if !matches!(
        path.components().next(),
        Some(Component::Prefix(p)) if matches!(p.kind(), std::path::Prefix::Disk(_) | std::path::Prefix::VerbatimDisk(_))
    ) {
        return Err(Error::outside());
    }
    let alias = path
        .ancestors()
        .find(|dir| {
            dir.file_name() == root.file_name() && dir.canonicalize().is_ok_and(|p| p == root)
        })
        .ok_or_else(Error::outside)?;
    path.strip_prefix(alias).map_err(|_| Error::outside())
}

fn workspace(
    root: &Path,
    configured: bool,
    explicit: Option<&str>,
    plan: &mut Plan,
) -> Result<(Config, bool)> {
    let explicit = explicit
        .map(|raw| {
            let raw = Path::new(raw);
            let path = if raw.is_absolute() {
                workspace_relative(root, raw)?
            } else {
                raw
            };
            normalize_root(
                &path
                    .to_str()
                    .ok_or_else(Error::outside)?
                    .replace(std::path::MAIN_SEPARATOR, "/"),
            )
        })
        .transpose()?;
    if configured {
        let config = fs::discover(root, None, None)?.config;
        if let Some(path) = explicit
            && !config.bundles.iter().any(|b| b.root == path)
        {
            return Err(Error::usage(
                "--root cannot change an existing workspace. Review the workspace configuration.",
            ));
        }
        return Ok((config, true));
    }
    let bundle = if let Some(path) = explicit {
        if !plan.has_dir(&path)? {
            return Err(Error::config(
                "--root must select an existing relative directory.",
            ));
        }
        path
    } else {
        initial::choose(plan)?
    };
    let exists = plan.has_dir(&bundle)?;
    plan.mkdir(&bundle)?;
    plan.stage(
        fs::CONFIG,
        None,
        Some(fs::initial_config(&bundle).into_bytes()),
    )?;
    Ok((Config::single(bundle), exists))
}

/// Test a known eligible ID without printing evidence, writing rules or depending on search scores.
fn smoke(
    root: &Path,
    config: &Config,
    now: OffsetDateTime,
) -> Result<(usize, Option<String>, usize)> {
    let ws = Workspace::load(fs::Project {
        root: root.to_owned(),
        config: config.clone(),
    })?;
    ws.complete()?;
    let issues = retrieval::policy_issues(&ws.index, now)?;
    if !issues.is_empty() {
        return Err(Error::new(
            5,
            "CHECK_FAILED",
            "Resolve unavailable workspace policies before setup.",
        )
        .details(json!({"findings":issues})));
    }
    let mut request = Request::new();
    request.task = Some("setup".into());
    let req = request.resolve(config, now, None)?;
    let mut count = 0;
    let mut id = None;
    for (i, d) in ws.index.docs.iter().enumerate() {
        if !d.empty_rule()
            && retrieval::exclusion(d, &req).is_none()
            && retrieval::closure(&ws.index, i, &req).is_ok()
        {
            count += 1;
            if id.is_none() {
                ws.get(&req, &d.id, false)?;
                id = Some(d.id.clone());
            }
        }
    }
    Ok((
        count,
        id,
        ws.index.docs.iter().filter(|d| d.status == "draft").count(),
    ))
}

/// A client can override its global settings with a path inside the project.
/// Resolve the nearest existing parent even on the first installation.
fn protect_global_settings(root: &Path, changes: &BTreeMap<String, Value>) -> Result<()> {
    for name in [
        "HOME",
        "USERPROFILE",
        "CODEX_HOME",
        "CLAUDE_CONFIG_DIR",
        "PI_CODING_AGENT_DIR",
        "OPENCODE_CONFIG_DIR",
        "OPENCODE_CONFIG",
    ] {
        let Some(raw) = std::env::var_os(name).filter(|p| !p.is_empty()) else {
            continue;
        };
        let path = std::path::absolute(raw).map_err(|_| Error::outside())?;
        let Some(global) = path.ancestors().find_map(|ancestor| {
            let base = ancestor.canonicalize().ok()?;
            Some(base.join(path.strip_prefix(ancestor).ok()?))
        }) else {
            return Err(Error::outside());
        };
        if global.starts_with(root)
            && changes
                .keys()
                .any(|entry| root.join(entry).starts_with(&global))
        {
            return Err(Error::new(
                3,
                "OUTSIDE_ROOT",
                format!(
                    "Project setup would change global settings selected by {name}. Choose a separate checkout."
                ),
            ));
        }
    }
    Ok(())
}

/// Compare the first executable on this process's PATH with the running
/// binary. Never start a second executable or print any search directories.
fn executable_on_path() -> &'static str {
    let Some(paths) = std::env::var_os("PATH") else {
        return "unknown";
    };
    let Ok(current) = std::env::current_exe().and_then(|path| path.canonicalize()) else {
        return "unknown";
    };
    let name = format!("openctx{}", std::env::consts::EXE_SUFFIX);
    for dir in std::env::split_paths(&paths) {
        let path = dir.join(&name);
        let Ok(metadata) = path.metadata() else {
            continue;
        };
        if !metadata.is_file() {
            continue;
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if metadata.permissions().mode() & 0o111 == 0 {
                continue;
            }
        }
        return match path.canonicalize() {
            Ok(candidate) if candidate == current => "same",
            Ok(_) => "different",
            Err(_) => "unknown",
        };
    }
    "missing"
}

pub(crate) fn run(
    cwd: &Path,
    operation: Operation,
    dry: bool,
    now: OffsetDateTime,
) -> Result<Value> {
    let (root, config_name) = fs::location(cwd)?;
    let configured = config_name.is_some();
    let mut plan = Plan::new(&root)?;
    let status = matches!(operation, Operation::Status);
    let collect = matches!(
        &operation,
        Operation::Add {
            empty: false,
            root: None,
            ..
        }
    );
    let receipt_bytes = plan.read(RECEIPT)?;
    let mut receipt = Receipt::decode(receipt_bytes.as_deref())?;
    let (action, agent, next, explicit) = match operation {
        Operation::Add {
            agent,
            root,
            no_mcp,
            no_hooks,
            ..
        } => (
            "add",
            Some(agent),
            Some(route(&plan, agent, no_mcp, no_hooks)?),
            root,
        ),
        Operation::Remove(agent) => ("remove", Some(agent), None, None),
        Operation::Status => ("status", None, None, None),
    };
    let (config, exists) = if configured || next.is_some() {
        workspace(&root, configured, explicit.as_deref(), &mut plan)?
    } else {
        (Config::single(fs::DEFAULT_ROOT.into()), false)
    };
    let seeded = if collect && !configured && !exists {
        evidence::collect(&root, &mut plan, &config, &config.bundles[0], &[])?
    } else {
        evidence::Collection::default()
    };
    let mut managed = vec![RECEIPT.to_owned(), fs::CONFIG.to_owned()];
    managed.extend(receipt.assets().into_keys());
    if let Some((a, r)) = agent.zip(next) {
        managed.extend(a.assets(r).into_iter().map(|a| a.path));
    }
    if !status
        && config.bundles.iter().any(|b| {
            b.root == "."
                || managed
                    .iter()
                    .any(|path| path == &b.root || path.starts_with(&format!("{}/", b.root)))
        })
    {
        return Err(Error::config(
            "Keep client settings, config and the receipt outside all knowledge roots.",
        ));
    }

    let (eligible, lookup, drafts, mut state) = if exists {
        match smoke(&root, &config, now) {
            Ok((n, id, drafts)) => (
                n,
                id,
                drafts,
                if n == 0 { "configured" } else { "verified" },
            ),
            Err(e) if next.is_some() => return Err(e),
            Err(_) => (0, None, 0, "degraded"),
        }
    } else {
        (
            0,
            None,
            seeded.count,
            if next.is_some() {
                "configured"
            } else {
                "missing"
            },
        )
    };
    let mut preserved = vec![];
    if let Some(a) = agent {
        preserved = reconcile(&mut plan, &mut receipt, a, next)?;
        let bytes = (!receipt.clients.is_empty()).then(|| json_line(&receipt).into_bytes());
        plan.stage(RECEIPT, receipt_bytes, bytes)?;
    }
    let changes = plan.changes();
    if !changes.is_empty() {
        protect_global_settings(&root, &changes)?;
    }
    let changed = !dry && !changes.is_empty();
    if changed {
        plan.commit()?;
    }
    let clients = receipt.report(&Plan::new(&root)?);
    if !dry
        && clients
            .as_object()
            .unwrap()
            .values()
            .any(|v| v["state"] == "degraded")
    {
        state = "degraded";
    }
    let next_action = if action == "remove" {
        "Review preserved files with openctx status."
    } else if state == "missing" {
        "Run openctx add claude for Claude Code or openctx add codex for Codex."
    } else if state == "degraded" {
        "Review local configuration and run openctx check."
    } else if eligible == 0 {
        &initial::next_action(&seeded, Some(eligible), Some(drafts), dry)
    } else {
        "Ask the agent to pack the task and known paths before its first edit."
    };
    let capabilities: Vec<_> = agent
        .zip(next)
        .into_iter()
        .flat_map(|(a, r)| a.assets(r))
        .map(|a| a.capability)
        .collect();
    Ok(
        json!({"schema":"setup.v1","action":action,"agent":agent,"workspace":root,"bundles":if configured||next.is_some(){config.bundles}else{vec![]},
        "executable_on_path":executable_on_path(),"drafts":drafts,"collection":seeded.report,"state":state,"planned":dry,"changed":changed,"changes":changes,"clients":clients,"capabilities":capabilities,"eligible_rules":eligible,"verified_id":lookup,
        "preserved":preserved,"next_action":next_action}),
    )
}
