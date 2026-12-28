//! Convert a local commit comparison into path hints for a workspace.
//!
//! Comparisons use changed filenames. Initial setup can also inspect selected blobs. The knowledge snapshot always comes
//! from the local filesystem, even when comparing two historical revisions.

use {
    crate::domain::*,
    std::{
        collections::{BTreeMap, BTreeSet},
        io::Read,
        path::{Path, PathBuf},
        process::{Command, Stdio},
        time::{Duration, Instant},
    },
    wait_timeout::ChildExt,
};

/// Per-subprocess byte ceiling, independent of the number of paths in a diff.
const MAX_STDOUT: u64 = 8 * 1024 * 1024;
/// Report a Git failure without relaying repository-controlled diagnostics.
fn unavailable() -> Error {
    Error::new(
        3,
        "GIT_UNAVAILABLE",
        "Cannot compare local commits. Check the repository, Git installation, local references and history depth.",
    )
}

/// Run one Git subprocess under the shared deadline with bounded stdout and prompts disabled.
fn execute(root: &Path, deadline: Instant, args: &[&str]) -> Result<Vec<u8>> {
    let mut command = Command::new("git");
    command.current_dir(root).env_clear();
    for key in ["PATH", "SystemRoot", "WINDIR", "TEMP", "TMP"] {
        if let Some(value) = std::env::var_os(key) {
            command.env(key, value);
        }
    }
    let null = if cfg!(windows) { "NUL" } else { "/dev/null" };
    command
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", null)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_NO_LAZY_FETCH", "1")
        .env("GIT_ALLOW_PROTOCOL", "")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_NO_REPLACE_OBJECTS", "1")
        .args([
            "--no-pager",
            "-c",
            "core.fsmonitor=false",
            "-c",
            &format!("core.hooksPath={null}"),
            "-c",
            "log.showSignature=false",
        ])
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .stdout(Stdio::piped());
    let mut child = command.spawn().map_err(|_| unavailable())?;
    let stdout = child.stdout.take().ok_or_else(unavailable)?;
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let data = stdout
            .take(MAX_STDOUT + 1)
            .read_to_end(&mut bytes)
            .map(|_| bytes);
        let _ = tx.send(data);
    });
    let outcome = (|| {
        let left = || {
            deadline
                .checked_duration_since(Instant::now())
                .ok_or_else(unavailable)
        };
        let data = rx
            .recv_timeout(left()?)
            .map_err(|_| unavailable())?
            .map_err(|_| unavailable())?;
        if data.len() > MAX_STDOUT as usize {
            return Err(Error::limit("Git output exceeds 8 MiB."));
        }
        let status = child
            .wait_timeout(left()?)
            .map_err(|_| unavailable())?
            .ok_or_else(unavailable)?;
        if !status.success() {
            return Err(unavailable());
        }
        Ok(data)
    })();
    if outcome.is_err() {
        let _ = child.kill();
        let _ = child.wait();
    }
    outcome
}

/// Limit revision arguments to simple names and ancestry expressions before invoking Git.
fn validate(rev: &str) -> Result<()> {
    if rev.is_empty()
        || rev.len() > 1024
        || rev.starts_with('-')
        || rev.contains("..")
        || !rev
            .chars()
            .all(|c| c.is_alphanumeric() || "_./-~^".contains(c))
    {
        return Err(Error::usage(
            "Use a local commit ID, branch or simple revision such as HEAD~1.",
        ));
    }
    Ok(())
}

fn line(root: &Path, deadline: Instant, args: &[&str]) -> Result<String> {
    let out = String::from_utf8(execute(root, deadline, args)?).map_err(|_| unavailable())?;
    let text = out
        .strip_suffix('\n')
        .ok_or_else(unavailable)?
        .trim_end_matches('\r');
    if text.chars().any(char::is_control) {
        return Err(unavailable());
    }
    Ok(text.to_owned())
}

fn prefix(root: &Path, deadline: Instant) -> Result<PathBuf> {
    let top = line(root, deadline, &["rev-parse", "--show-toplevel"])?;
    let top = Path::new(&top).canonicalize().map_err(|_| unavailable())?;
    let workspace = root.canonicalize().map_err(|_| unavailable())?;
    let prefix = workspace.strip_prefix(top).map_err(|_| unavailable())?;
    Ok(prefix.to_owned())
}
fn resolve(root: &Path, deadline: Instant, rev: &str) -> Result<String> {
    let id = line(
        root,
        deadline,
        &[
            "rev-parse",
            "--verify",
            "--end-of-options",
            &format!("{rev}^{{commit}}"),
        ],
    )?;
    if !matches!(id.len(), 40 | 64) || !id.bytes().all(|c| c.is_ascii_hexdigit()) {
        return Err(unavailable());
    }
    Ok(id)
}

fn paths(output: &[u8], prefix: &Path, limit: usize) -> Result<BTreeSet<String>> {
    if !output.is_empty() && !output.ends_with(&[0]) {
        return Err(unavailable());
    }
    let mut paths = BTreeSet::new();
    for (n, raw) in output
        .split(|&b| b == 0)
        .filter(|s| !s.is_empty())
        .enumerate()
    {
        if n >= limit {
            return Err(Error::limit(if limit == 10_000 {
                "Git diff exceeds 10,000 paths."
            } else {
                "Git tree exceeds 250,000 paths."
            }));
        }
        let raw =
            std::str::from_utf8(raw).map_err(|_| Error::usage("Git filenames must be UTF-8."))?;
        if !relative(raw) {
            return Err(Error::usage(
                "Git filename contains unsupported control characters or path components.",
            ));
        }
        let Ok(path) = Path::new(raw).strip_prefix(prefix) else {
            continue;
        };
        paths.insert(code_path(path.to_str().ok_or_else(Error::outside)?)?);
    }
    Ok(paths)
}

fn diff(root: &Path, deadline: Instant, prefix: &Path, range: &str) -> Result<BTreeSet<String>> {
    let output = execute(
        root,
        deadline,
        &[
            "diff",
            "--name-only",
            "-z",
            "--no-renames",
            "--no-ext-diff",
            "--no-textconv",
            "--ignore-submodules=all",
            range,
            "--",
        ],
    )?;
    paths(&output, prefix, 10_000)
}

/// Resolve both revisions to commits, then collect sorted paths under the workspace.
/// The diff starts at their merge base, so later commits on the base branch are left out.
/// The NUL-delimited diff preserves spaces. Disabling rename detection keeps both paths.
pub(crate) fn compare(root: &Path, base: &str, head: &str) -> Result<Comparison> {
    validate(base)?;
    validate(head)?;
    let deadline = Instant::now() + Duration::from_secs(15);
    let prefix = prefix(root, deadline)?;
    let base = resolve(root, deadline, base)?;
    let head = resolve(root, deadline, head)?;
    let paths = diff(root, deadline, &prefix, &format!("{base}...{head}"))?;
    Ok(Comparison {
        base,
        head,
        paths: paths.into_iter().collect(),
    })
}

/// A fixed, authorized head and its tracked files. Cache each reviewed anchor once.
/// No command takes a path or a symbolic revision from OKF metadata.
pub(crate) struct History {
    pub head: String,
    pub files: BTreeSet<String>,
    root: PathBuf,
    prefix: PathBuf,
    changes: BTreeMap<String, Option<BTreeSet<String>>>,
    remaining: usize,
    deadline: Instant,
}

impl History {
    pub fn open(root: &Path, head: &str, deadline: Instant) -> Result<Self> {
        let prefix = prefix(root, deadline)?;
        let head = resolve(root, deadline, head)?;
        let names = execute(
            root,
            deadline,
            &[
                "ls-tree",
                "-r",
                "--full-name",
                "--name-only",
                "-z",
                &head,
                "--",
                ".",
            ],
        )?;
        let files = paths(&names, &prefix, 250_000)?;
        Ok(Self {
            head,
            files,
            root: root.to_owned(),
            prefix,
            changes: BTreeMap::new(),
            remaining: 250_000,
            deadline,
        })
    }

    /// Missing commits, shallow history and diverged anchors cannot prove clean ancestry.
    pub fn since(&mut self, commit: &str) -> Result<Option<&BTreeSet<String>>> {
        if !self.changes.contains_key(commit) {
            if self.changes.len() >= 256 {
                return Err(Error::limit(
                    "Review at most 256 distinct anchors per repository.",
                ));
            }
            let changes = if execute(
                &self.root,
                self.deadline,
                &["merge-base", "--is-ancestor", commit, &self.head],
            )
            .is_err()
            {
                None
            } else {
                let paths = diff(
                    &self.root,
                    self.deadline,
                    &self.prefix,
                    &format!("{commit}..{}", self.head),
                )?;
                self.remaining = self
                    .remaining
                    .checked_sub(paths.len())
                    .ok_or_else(|| Error::limit("Cumulative review exceeds the path limit."))?;
                Some(paths)
            };
            self.changes.insert(commit.to_owned(), changes);
        }
        Ok(self.changes[commit].as_ref())
    }
}

/// Bounded, local history for first setup. Diff names are hints only. Pin HEAD
/// before reading the tree or walking commits so a branch switch cannot mix them.
pub(crate) struct Evidence {
    pub history: History,
    pub shallow: bool,
    pub truncated: bool,
    pub commits: Vec<(String, Vec<String>)>,
}

impl Evidence {
    pub fn read(root: &Path) -> Result<Self> {
        let deadline = Instant::now() + Duration::from_secs(10);
        let history = History::open(root, "HEAD", deadline)?;
        let shallow = line(root, deadline, &["rev-parse", "--is-shallow-repository"])? == "true";
        let bytes = execute(
            root,
            deadline,
            &[
                "log",
                "--no-merges",
                "--max-count=1001",
                "--no-renames",
                "--no-ext-diff",
                "--no-textconv",
                "--ignore-submodules=all",
                "--diff-filter=AM",
                "--relative",
                "--format=%x00%H",
                "--name-only",
                "-z",
                &history.head,
                "--",
                ".",
            ],
        )?;
        // A NUL before the hash separates records. Git adds one newline
        // before the first path. Do not trim whitespace in real filenames.
        let mut commits = Vec::new();
        let mut fields = bytes.split(|&b| b == 0).peekable();
        while let Some(marker) = fields.next() {
            if !marker.is_empty() {
                return Err(unavailable());
            }
            let Some(hash) = fields.next() else { break };
            if hash.len() != history.head.len() || !hash.iter().all(u8::is_ascii_hexdigit) {
                return Err(unavailable());
            }
            let mut names = Vec::new();
            let mut first = true;
            while fields.peek().is_some_and(|p| !p.is_empty()) {
                let name = fields.next().expect("peeked path");
                let name = if first {
                    name.strip_prefix(b"\n").unwrap_or(name)
                } else {
                    name
                };
                first = false;
                if let Ok(path) = std::str::from_utf8(name)
                    && history.files.contains(path)
                {
                    names.push(path.to_owned());
                }
            }
            commits.push((String::from_utf8_lossy(hash).into_owned(), names));
        }
        let truncated = commits.len() > 1000;
        commits.truncate(1000);
        Ok(Self {
            history,
            shallow,
            truncated,
            commits,
        })
    }

    /// Cite the full Git path even when file hints are relative to a nested workspace.
    pub fn source_path(&self, path: &str) -> Result<String> {
        let full = self.history.prefix.join(path);
        let mut encoded = String::new();
        for ch in full
            .to_str()
            .ok_or_else(unavailable)?
            .replace('\\', "/")
            .chars()
        {
            if ch.is_alphanumeric() || "/._-".contains(ch) {
                encoded.push(ch);
            } else {
                for byte in ch.encode_utf8(&mut [0; 4]).bytes() {
                    encoded.push_str(&format!("%{byte:02X}"));
                }
            }
        }
        Ok(encoded)
    }

    /// Read only a selected, tracked object at the pinned revision. No filters,
    /// symlink following, checkout reads, repository scripts or remote lookups.
    pub fn source(&self, path: &str) -> Result<Vec<u8>> {
        if !self.history.files.contains(path) {
            return Err(unavailable());
        }
        execute(
            &self.history.root,
            self.history.deadline,
            &[
                "cat-file",
                "blob",
                &format!("{}:./{path}", self.history.head),
            ],
        )
    }
}
