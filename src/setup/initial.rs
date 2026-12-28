//! Adopt a workspace, then plan an optional, additive collection of Git references.

use {
    super::{Plan, evidence, fs, protect_global_settings, smoke},
    crate::domain::*,
    std::path::Path,
    time::OffsetDateTime,
};

const REVIEW: &str = "Drafts need review. Authorized authors can use openctx search Review --all-statuses and openctx get ID --original for local audit only. Check the source, write one scoped rule with a regression test and request review.";

/// Conventional roots can be adopted in place. Never guess between two stores.
pub(super) fn choose(plan: &Plan) -> Result<String> {
    let names = plan.candidates()?;
    match names.as_slice() {
        [] => Ok(fs::DEFAULT_ROOT.to_owned()),
        [name]
            if matches!(
                name.as_str(),
                fs::DEFAULT_ROOT | "knowledge" | ".okf/knowledge"
            ) =>
        {
            Ok(name.clone())
        }
        _ => Err(
            Error::config("Choose the intended OKF directory with --root DIR.")
                .details(json!({"candidates":names})),
        ),
    }
}

/// Stage configuration only on first setup. Reuse an existing workspace verbatim.
fn prepare(
    cwd: &Path,
    plan: &mut Plan,
    name: Option<&str>,
    explicit: Option<&str>,
) -> Result<(Config, bool)> {
    if let Some(name) = name {
        let config = fs::discover(cwd, Some(Path::new(name)), None)?.config;
        if let Some(path) = explicit
            && !config.bundles.iter().any(|b| b.root == path)
        {
            return Err(Error::new(
                7,
                "WRITE_CONFLICT",
                "The selected root differs from this workspace.",
            ));
        }
        for b in &config.bundles {
            if !plan.has_dir(&b.root)? {
                return Err(Error::config(
                    "Configured root is missing. Restore it before setup.",
                ));
            }
        }
        return Ok((config, true));
    }
    let root = match explicit {
        Some(path) => path.to_owned(),
        None => choose(plan)?,
    };
    if root == "."
        || root == ".openctx"
        || [fs::CONFIG, fs::LEGACY, super::RECEIPT]
            .iter()
            .any(|name| Path::new(&root).starts_with(name))
    {
        return Err(Error::config(
            "Use a separate knowledge directory such as .openctx/knowledge.",
        ));
    }
    let existing = plan.has_dir(&root)?;
    plan.mkdir(&root)?;
    plan.stage(
        fs::CONFIG,
        None,
        Some(fs::initial_config(&root).into_bytes()),
    )?;
    Ok((Config::single(root), existing))
}

pub(crate) fn init(
    cwd: &Path,
    explicit: Option<&str>,
    paths: &[String],
    empty: bool,
    dry: bool,
    now: OffsetDateTime,
) -> Result<Value> {
    let (root, name) = fs::location(cwd)?;
    let mut plan = Plan::new(&root)?;
    let explicit = explicit.map(normalize_root).transpose()?;
    let (config, existing) = prepare(&root, &mut plan, name, explicit.as_deref())?;
    let mut files = vec![];
    if let Some(name) = name {
        files.push(json!({"path":name}));
    }
    for b in &config.bundles {
        files.push(json!({"path":b.root}));
    }
    let seeded = if !paths.is_empty() || (!existing && !empty && explicit.is_none()) {
        // Never pick an imported knowledge store as a write target by discovery.
        let target = explicit.as_deref().unwrap_or(fs::DEFAULT_ROOT);
        let bundle = config
            .bundles
            .iter()
            .find(|b| b.root == target)
            .ok_or_else(|| {
                Error::usage("Use --root DIR with --path to add drafts to a non-default bundle.")
            })?;
        if config.selection.allow_drafts {
            return Err(Error::config(
                "This workspace delivers drafts by default. Disable selection.allow_drafts before collecting review references.",
            ));
        }
        evidence::collect(&root, &mut plan, &config, bundle, paths)?
    } else {
        evidence::Collection::default()
    };
    // Report unavailable counts explicitly. Adoption remains possible when a
    // producer's bundle needs repairs before it can serve ordinary requests.
    let readiness = if existing {
        smoke(&root, &config, now).ok()
    } else {
        Some((0, None, 0))
    };
    let eligible = readiness.as_ref().map(|(n, _, _)| *n);
    let drafts = readiness.as_ref().map(|(_, _, n)| n + seeded.count);
    let next = next_action(&seeded, eligible, drafts, dry);
    let changes = plan.changes();
    if !changes.is_empty() {
        protect_global_settings(&root, &changes)?;
    }
    for (path, entry) in &changes {
        if let Some(hash) = entry.get("after") {
            files.push(json!({"path":path,"after":hash}));
        }
    }
    let changed = !dry && !changes.is_empty();
    if changed {
        plan.commit()?;
    }
    let mut report = json!({"schema":"init.v1","action":"init","planned":dry,"changed":changed,
        "files":files,"collection":seeded.report,"eligible_rules":eligible,"next_action":next});
    if let Some(drafts) = drafts {
        report["drafts"] = json!(drafts);
    }
    Ok(report)
}

pub(super) fn next_action(
    seeded: &evidence::Collection,
    eligible: Option<usize>,
    drafts: Option<usize>,
    dry: bool,
) -> String {
    if eligible.is_none() {
        return "Run openctx check --strict to diagnose unavailable knowledge before use.".into();
    }
    if let Some(id) = &seeded.review_id {
        let when = if dry {
            "After applying this plan, run"
        } else {
            "Run"
        };
        return format!(
            "{when} openctx get {id} --original for authorized local audit only. This draft is unapproved. Compare the cited change with its parent, related tests and later revisions. Use openctx-author to propose one scoped rule with status: draft, sources and a regression check. Run openctx check --strict. After approval verify ordinary delivery for the affected file."
        );
    }
    if seeded.report["preserved"]
        .as_array()
        .is_some_and(|ids| !ids.is_empty())
    {
        return "Review preserved files against the current commit. Their contents and revision may differ from the selected sources.".into();
    }
    match (eligible, drafts) {
        (Some(0), Some(0)) => super::FIRST_TASK,
        (Some(0), _) => REVIEW,
        _ => "Run openctx pack --path FILE --explain with the actual project file and check the returned rules.",
    }.into()
}
