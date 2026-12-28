//! First setup only. Collect reviewable references, never approvals, from
//! committed documentation and test changes. Existing bundles are read-only.

use super::{Plan, fs, protect_global_settings};
use crate::{adapters::git, domain::*};
use std::{collections::BTreeMap, path::Path};

const LIMIT: usize = 12;
pub(super) const REVIEW: &str = "Review the existing drafts with openctx search TERM --all-statuses or openctx pack --allow-drafts --require ID. Check the cited tests and decisions before approving any rule.";

#[derive(Default)]
pub(super) struct Collection {
    pub count: usize,
    pub report: Value,
}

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

/// Preserve a configured workspace, including user comments and multiple roots.
/// The same confined edit plan publishes the config, directory and draft files.
pub(crate) fn init(cwd: &Path, explicit: Option<&str>, empty: bool, dry: bool) -> Result<Value> {
    let (workspace, configured) = fs::location(cwd)?;
    let cwd = workspace.as_path();
    let mut plan = Plan::new(cwd)?;
    let explicit = explicit.map(normalize_root).transpose()?;
    if let Some(name) = configured {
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
        let mut files = vec![json!({"path":name})];
        for b in config.bundles {
            if !plan.has_dir(&b.root)? {
                return Err(Error::config(
                    "Configured root is missing. Restore it before setup.",
                ));
            }
            files.push(json!({"path":b.root}));
        }
        return Ok(
            json!({"schema":"init.v1","action":"init","planned":dry,"changed":false,
            "files":files,"collection":null}),
        );
    }
    let root = match &explicit {
        Some(path) => path.clone(),
        None => choose(&plan)?,
    };
    if root == "."
        || root == ".openctx"
        || [fs::CONFIG, super::RECEIPT]
            .iter()
            .any(|name| Path::new(&root).starts_with(name))
    {
        return Err(Error::config(
            "Use a separate knowledge directory such as .openctx/knowledge.",
        ));
    }
    let existing = plan.has_dir(&root)?;
    plan.mkdir(&root)?;
    let config = fs::initial_config(&root);
    plan.stage(fs::CONFIG, None, Some(config.into_bytes()))?;
    let seeded = if !existing && !empty && explicit.is_none() {
        collect(cwd, &mut plan)?
    } else {
        Collection::default()
    };
    let changes = plan.changes();
    protect_global_settings(cwd, &changes)?;
    let mut files = vec![json!({"path":root})];
    for (path, entry) in changes {
        if let Some(hash) = entry.get("after") {
            files.push(json!({"path":path,"after":hash}));
        }
    }
    if !dry {
        plan.commit()?;
    }
    Ok(
        json!({"schema":"init.v1","action":"init","planned":dry,"changed":!dry,
        "files":files,"collection":seeded.report,"drafts":seeded.count}),
    )
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    Glossary,
    Decision,
    Instructions,
    Test,
    Guide,
    Code,
}

/// Only conventional documentation and test files become review candidates.
/// Paths also enter Markdown, URIs and globs, so keep a small literal alphabet.
fn classify(path: &str) -> Option<Kind> {
    if path.len() > 240
        || !path
            .chars()
            .all(|c| c.is_alphanumeric() || "/._- ".contains(c))
        || path.split('/').any(|p| {
            p.starts_with('.') && p != ".agents"
                || matches!(
                    p,
                    "vendor" | "node_modules" | "target" | "dist" | "build" | "knowledge"
                )
        })
    {
        return None;
    }
    let name = path.rsplit('/').next()?;
    let components = || path.split('/');
    match name {
        "GLOSSARY.md" | "GLOSSARY-MAP.md" | "CONTEXT.md" => return Some(Kind::Glossary),
        "AGENTS.md" => return Some(Kind::Instructions),
        _ => {}
    }
    if name.ends_with(".md") || name.ends_with(".rst") {
        if components().any(|p| matches!(p, "adr" | "decisions")) {
            return Some(Kind::Decision);
        }
        return (name.starts_with("README.") || components().any(|p| p == "docs"))
            .then_some(Kind::Guide);
    }
    if !matches!(
        name.rsplit_once('.')?.1,
        "rs" | "py"
            | "pyi"
            | "go"
            | "ts"
            | "tsx"
            | "js"
            | "jsx"
            | "rb"
            | "java"
            | "kt"
            | "cs"
            | "php"
            | "cpp"
            | "c"
            | "swift"
    ) {
        return None;
    }
    if components().any(|p| matches!(p, "test" | "tests" | "__tests__" | "spec"))
        || name.starts_with("test_")
        || name.contains("_test.")
        || name.contains(".test.")
        || name.contains(".spec.")
        || name.ends_with("Test.java")
    {
        Some(Kind::Test)
    } else {
        Some(Kind::Code)
    }
}

#[derive(Default)]
struct Candidate {
    changes: usize,
    // Preserve the most recent local evidence for each related file.
    related: BTreeMap<String, String>,
}

fn candidates(evidence: &git::Evidence) -> Vec<(String, Kind, Candidate)> {
    let mut items = BTreeMap::new();
    for path in &evidence.history.files {
        if let Some(kind) = classify(path)
            && kind != Kind::Code
        {
            items.insert(path.clone(), (kind, Candidate::default()));
        }
    }
    for (sha, paths) in &evidence.commits {
        // Bulk imports and mass formatting provide poor file associations.
        if paths.len() > 32 {
            continue;
        }
        let code: Vec<_> = paths
            .iter()
            .filter(|p| classify(p) == Some(Kind::Code))
            .collect();
        for path in paths {
            if let Some((_, candidate)) = items.get_mut(path) {
                candidate.changes += 1;
                for &other in &code {
                    if candidate.related.len() >= 8 {
                        break;
                    }
                    candidate
                        .related
                        .entry(other.clone())
                        .or_insert_with(|| sha.clone());
                }
            }
        }
    }
    let mut result: Vec<_> = items.into_iter().map(|(p, (k, c))| (p, k, c)).collect();
    result.sort_by_key(|(_, kind, c)| (*kind, c.related.is_empty(), std::cmp::Reverse(c.changes)));
    result
}

/// Preserve test names and line numbers for review. Never copy arbitrary
/// source lines, comments, commit messages, user identities or test bodies.
fn test_names(data: &[u8]) -> String {
    let mut lines = String::new();
    let mut annotated = false;
    for (n, line) in String::from_utf8_lossy(data).lines().enumerate() {
        let s = line.trim();
        let rust = annotated;
        annotated = s == "#[test]";
        if let Some(rest) = ["async def ", "def ", "fn ", "func "]
            .iter()
            .find_map(|p| s.strip_prefix(p))
            && let Some((name, _)) = rest.split_once('(')
            && (rust || name.starts_with("test_") || name.starts_with("Test"))
            && !name.is_empty()
            && name.len() <= 120
            && name.chars().all(|c| c.is_alphanumeric() || c == '_')
        {
            lines.push_str(&format!("- L{} `{name}`\n", n + 1));
            if lines.len() >= 4096 {
                break;
            }
        }
    }
    lines
}

fn draft(
    evidence: &git::Evidence,
    path: &str,
    kind: Kind,
    candidate: &Candidate,
) -> Result<String> {
    let head = &evidence.history.head;
    let data = evidence.source(path)?;
    let mut paths = vec![path];
    paths.extend(candidate.related.keys().map(String::as_str));
    let source = format!("git:{head}/{}", path.replace(' ', "%20"));
    let title = json!(format!("Review {path}"));
    let mut text = format!(
        "---\ntype: Evidence\nstatus: draft\ntitle: {title}\ngenerated:\n  by: openctx-init\nsources:\n  - resource: {source}\nx-source-sha256: \"{}\"\nx-openctx-paths: {}\n---\nReview `{path}` at `{head}`. Confirm the current behavior against the source before writing a rule.\n",
        sha256(&data),
        json!(paths)
    );
    if kind == Kind::Test {
        let tests = test_names(&data);
        if !tests.is_empty() {
            text.push_str("\nTest declarations to inspect\n\n");
            text.push_str(&tests);
        }
    }
    if !candidate.related.is_empty() {
        text.push_str("\nFiles changed together. Check for later reversals.\n\n");
        for (code, commit) in &candidate.related {
            text.push_str(&format!("- `{code}` in `{commit}`\n"));
        }
    }
    Ok(text)
}

pub(super) fn collect(root: &Path, plan: &mut Plan) -> Result<Collection> {
    if !root.join(".git").exists() {
        return Ok(Collection {
            count: 0,
            report: json!({"state":"no_repository"}),
        });
    }
    let evidence = match git::Evidence::read(root) {
        Ok(value) => value,
        Err(e) if e.code == "GIT_UNAVAILABLE" => {
            return Ok(Collection {
                count: 0,
                report: json!({"state":"unavailable","reason":"No readable local HEAD or Git history."}),
            });
        }
        Err(e) => return Err(e),
    };
    let items = candidates(&evidence);
    let mut selected = Vec::new();
    for (path, kind, candidate) in items.iter().take(LIMIT) {
        let content = draft(&evidence, path, *kind, candidate)?;
        let id = format!("review/{}", &sha256(path)[..16]);
        plan.stage(
            &format!("{}/{id}.md", fs::DEFAULT_ROOT),
            None,
            Some(content.into_bytes()),
        )?;
        selected.push(json!({"source":path,"id":format!("local:{id}")}));
    }
    Ok(Collection {
        count: selected.len(),
        report: json!({
            "state":"collected","head":evidence.history.head,"shallow":evidence.shallow,
            "truncated":evidence.truncated,"commits":evidence.commits.len(),
            "candidates":items.len(),"selected":selected,
        }),
    })
}
