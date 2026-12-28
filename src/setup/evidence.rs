//! Select bounded references to committed files. Never infer approval or copy source bodies.

use {
    super::{Plan, fs},
    crate::{adapters::git, domain::*},
    std::{
        collections::{BTreeMap, BTreeSet},
        path::Path,
    },
};

const LIMIT: usize = 12;
const MAX_RELATED: usize = 8;

#[derive(Default)]
pub(super) struct Collection {
    pub count: usize,
    pub report: Value,
    pub review_id: Option<String>,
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
        "CLAUDE.md" | "AGENTS.md" => return Some(Kind::Instructions),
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
    narrowest: Option<usize>,
    // Keep the change size with each citation so a later bulk edit cannot
    // displace the narrower evidence that earned a scoped candidate its rank.
    related: BTreeMap<String, (usize, String)>,
}

/// Only break ties between files already connected by a commit. A matching
/// name alone is not evidence that the files changed together.
fn companion(test: &str, related: &BTreeMap<String, (usize, String)>) -> bool {
    let Some(stem) = Path::new(test).file_stem().and_then(|s| s.to_str()) else {
        return false;
    };
    let module = stem
        .strip_prefix("test_")
        .or_else(|| {
            ["_test", ".test", ".spec", "Test"]
                .iter()
                .find_map(|suffix| stem.strip_suffix(suffix))
        })
        .unwrap_or(stem);
    related
        .keys()
        .any(|code| Path::new(code).file_stem().is_some_and(|s| s == module))
}

fn candidates(
    evidence: &git::Evidence,
    focus: &BTreeSet<String>,
    config: &Config,
) -> Result<Vec<(String, Kind, Candidate)>> {
    let source = |p: &str| {
        if config
            .bundles
            .iter()
            .any(|b| b.root == "." || Path::new(p).starts_with(&b.root))
        {
            return None;
        }
        classify(p)
    };
    let mut items = BTreeMap::new();
    for path in &evidence.history.files {
        if let Some(kind) = source(path)
            && (kind != Kind::Code || focus.contains(path))
        {
            items.insert(path.clone(), (kind, Candidate::default()));
        }
    }
    for path in focus {
        if !items.contains_key(path) {
            return Err(Error::usage(
                "Each --path must name an exact supported source, test or documentation file tracked at HEAD outside the knowledge roots.",
            ));
        }
    }
    for (sha, paths) in &evidence.commits {
        // Bulk imports and mass formatting provide poor file associations.
        if paths.len() > 32 {
            continue;
        }
        let mut code: Vec<_> = paths
            .iter()
            .filter(|p| source(p) == Some(Kind::Code))
            .collect();
        // Count before filtering. A repository-wide rewrite can otherwise
        // look like a single implementation changing alongside its tests.
        if code.len() > MAX_RELATED {
            continue;
        }
        if !focus.is_empty() {
            code.retain(|p| focus.contains(*p));
            if code.is_empty() {
                continue;
            }
        }
        for path in paths {
            if let Some((kind, candidate)) = items.get_mut(path) {
                candidate.changes += 1;
                if *kind == Kind::Code {
                    continue;
                }
                if !focus.is_empty() {
                    candidate.narrowest =
                        Some(candidate.narrowest.unwrap_or(usize::MAX).min(paths.len()));
                }
                for &other in &code {
                    if let Some(citation) = candidate.related.get_mut(other) {
                        if paths.len() < citation.0 {
                            *citation = (paths.len(), sha.clone());
                        }
                    } else if candidate.related.len() < MAX_RELATED {
                        candidate
                            .related
                            .insert(other.clone(), (paths.len(), sha.clone()));
                    }
                }
            }
        }
    }
    let mut result: Vec<_> = items
        .into_iter()
        .filter(|(p, (_, c))| focus.is_empty() || focus.contains(p) || !c.related.is_empty())
        .map(|(p, (k, c))| (p, k, c))
        .collect();
    result.sort_by_key(|(p, kind, c)| {
        (
            !focus.contains(p),
            c.narrowest.unwrap_or(usize::MAX),
            *kind,
            c.related.is_empty(),
            std::cmp::Reverse(c.changes),
            !focus.is_empty() && *kind == Kind::Test && !companion(p, &c.related),
        )
    });
    Ok(result)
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
    let source = format!("git:{head}/{}", evidence.source_path(path)?);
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
        for (code, (_, commit)) in &candidate.related {
            text.push_str(&format!("- `{code}` in `{commit}`\n"));
        }
    }
    Ok(text)
}

/// Explicit requests fail before writing if a requested source is unavailable.
/// Default setup can still create an empty store without Git.
pub(super) fn collect(
    root: &Path,
    plan: &mut Plan,
    config: &Config,
    bundle: &Bundle,
    paths: &[String],
) -> Result<Collection> {
    let focus = paths
        .iter()
        .map(|p| code_path(p))
        .collect::<Result<BTreeSet<_>>>()?;
    if focus.len() > LIMIT {
        return Err(Error::usage(
            "Supply at most twelve distinct files to init --path.",
        ));
    }
    // Explicitly configured workspaces can be subtrees of a Git checkout.
    // The Git adapter confines tree and log reads to that workspace.
    if focus.is_empty() && !root.join(".git").exists() {
        return Ok(Collection {
            report: json!({"state":"no_repository"}),
            ..Collection::default()
        });
    }
    let evidence = match git::Evidence::read(root) {
        Ok(value) => value,
        Err(e) if focus.is_empty() && e.code == "GIT_UNAVAILABLE" => {
            return Ok(Collection {
                report: json!({"state":"unavailable","reason":"No readable local HEAD or Git history."}),
                ..Collection::default()
            });
        }
        Err(e) => return Err(e),
    };
    let items = candidates(&evidence, &focus, config)?;
    let mut selected = Vec::new();
    let mut review_id = None;
    let mut preserved = Vec::new();
    let mut added = Vec::new();
    for (path, kind, candidate) in items.iter().take(LIMIT) {
        let local = format!("review/{}", &sha256(path)[..16]);
        let file = format!("{local}.md");
        let target = bundle.file(&file);
        let id = format!("{}:{local}", bundle.alias);
        let content = draft(&evidence, path, *kind, candidate)?;
        if let Some(previous) = plan.read(&target)? {
            if previous != content.as_bytes() {
                // Older revisions, edited drafts and name collisions all stay intact.
                preserved.push(json!({"source":path, "id":id}));
                continue;
            }
        } else {
            plan.stage(&target, None, Some(content.clone().into_bytes()))?;
            added.push(Source {
                alias: bundle.alias.clone(),
                file: target,
                path: file,
                hash: sha256(&content),
                raw: content,
            });
        }
        // An assertion or decision gives the author a better starting point
        // than a bare source reference when investigating an implementation.
        if review_id.is_none() && *kind != Kind::Code {
            review_id = Some(id.clone());
        }
        selected.push(json!({"source":path,"id":id}));
    }
    if review_id.is_none() {
        review_id = selected
            .first()
            .and_then(|v| v["id"].as_str())
            .map(str::to_owned);
    }
    let count = added.len();
    if count > 0 && plan.has_dir(&bundle.root)? {
        preflight(root, config, added)?;
    }
    let mut report = json!({
        "state":"collected","head":evidence.history.head,"shallow":evidence.shallow,
        "truncated":evidence.truncated,"commits":evidence.commits.len(),
        "candidates":items.len(),"selected":selected,
    });
    if !focus.is_empty() {
        report["paths"] = json!(focus);
        report["added"] = json!(count);
        report["preserved"] = json!(preserved);
    }
    Ok(Collection {
        count,
        report,
        review_id,
    })
}

/// Refuse an addition that would make an existing bundle unreadable. Include
/// the proposed drafts in parser and scan limits without publishing them.
fn preflight(root: &Path, config: &Config, added: Vec<Source>) -> Result<()> {
    let mut snapshot = fs::scan(&fs::Project {
        root: root.to_owned(),
        config: config.clone(),
    })?;
    let limits = &config.limits;
    for f in &added {
        snapshot.entries.insert((f.alias.clone(), "review".into()));
        snapshot.entries.insert((f.alias.clone(), f.path.clone()));
    }
    snapshot.files.extend(added);
    if snapshot.entries.len() > fs::MAX_ENTRIES
        || snapshot.files.len() > limits.max_files
        || snapshot
            .files
            .iter()
            .any(|s| s.raw.len() > limits.max_file_bytes)
        || snapshot.files.iter().map(|s| s.raw.len()).sum::<usize>() > limits.max_total_bytes
    {
        return Err(Error::limit(
            "Review drafts would exceed the configured bundle limits.",
        ));
    }

    let index = crate::index::Index::build(snapshot, config.clone())?;
    if index.errors().next().is_some() {
        return Err(Error::new(
            5,
            "CHECK_FAILED",
            "Run openctx check and resolve bundle errors before adding review drafts.",
        ));
    }
    Ok(())
}
