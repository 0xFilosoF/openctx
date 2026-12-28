//! Capture the Markdown inputs for a single index build.
//!
//! A second walk checks for concurrent edits. The comparison is best effort,
//! so strict reproduction still requires an immutable checkout.

use {
    super::*,
    cap_fs_ext::MetadataExt,
    sha2::{Digest, Sha256},
    std::collections::{BTreeMap, BTreeSet},
};

/// Metadata compared before and after a read and across both directory walks.
#[derive(PartialEq, Eq)]
struct Stamp {
    size: u64,
    modified: Option<cap_std::time::SystemTime>,
    #[cfg(unix)]
    identity: (u64, u64, i64, i64),
}
impl From<&Metadata> for Stamp {
    fn from(m: &Metadata) -> Self {
        Self {
            size: m.len(),
            modified: m.modified().ok(),
            #[cfg(unix)]
            identity: (
                m.dev(),
                m.ino(),
                cap_fs_ext::OsMetadataExt::ctime(m),
                cap_fs_ext::OsMetadataExt::ctime_nsec(m),
            ),
        }
    }
}

/// Signal a retryable snapshot change to [`scan`].
fn changed() -> Error {
    Error::new(
        6,
        "SNAPSHOT_CHANGED",
        "Workspace changed during the scan. Retry in a stable checkout.",
    )
}

/// State shared by all bundle roots in one pass, including the total byte count.
#[derive(Default)]
struct Walk {
    stamps: BTreeMap<(String, String), Stamp>,
    entries: BTreeSet<(String, String)>,
    dirs: BTreeSet<(u64, u64)>,
    bytes: usize,
    files: Vec<Source>,
    read: bool,
}
impl Walk {
    /// Record safe entries for link resolution and read only Markdown file contents.
    fn visit(&mut self, dir: Dir, bundle: &Bundle, prefix: &str, limits: &Limits) -> Result<()> {
        let m = dir
            .dir_metadata()
            .map_err(|e| Error::io("Cannot inspect bundle directory", e))?;
        if !self.dirs.insert((m.dev(), m.ino())) {
            return Err(Error::config(
                "Bundle directories must be physically distinct.",
            ));
        }
        if prefix.len() > 4096 || prefix.matches('/').count() > 128 {
            return Err(Error::limit("Bundle directory is too deep."));
        }
        let iter = dir
            .entries()
            .map_err(|e| Error::io("Cannot list bundle directory", e))?;
        for entry in iter {
            let entry = entry.map_err(|e| Error::io("Cannot inspect bundle directory", e))?;
            let os = entry.file_name();
            if os.as_encoded_bytes().first() == Some(&b'.') {
                continue;
            }
            let name = os
                .into_string()
                .map_err(|_| Error::new(3, "INVALID_PATH", "Bundle filenames must be UTF-8."))?;
            if !relative(&name) {
                return Err(Error::new(
                    3,
                    "INVALID_PATH",
                    "Remove ambiguous separators or control characters in bundle filenames.",
                ));
            }
            let m = metadata(&dir, &name)?.ok_or_else(changed)?;
            if linked(&m) || !(m.is_dir() || m.is_file()) {
                continue;
            }
            let path = format!("{prefix}{name}");
            let key = (bundle.alias.clone(), path.clone());
            if !self.entries.insert(key.clone()) {
                return Err(changed());
            }
            if self.entries.len() > MAX_ENTRIES {
                return Err(Error::limit("Too many bundle entries."));
            }
            if m.is_dir() {
                let sub = dir
                    .open_dir_nofollow(&name)
                    .map_err(|e| Error::io("Cannot open bundle directory", e))?;
                self.visit(sub, bundle, &format!("{path}/"), limits)?;
            } else if name.ends_with(".md") {
                if self.stamps.len() >= limits.max_files {
                    return Err(Error::limit("Bundle exceeds max_files."));
                }
                if m.len() > limits.max_file_bytes as u64 {
                    return Err(Error::limit(format!(
                        "{} exceeds max_file_bytes.",
                        bundle.file(&path)
                    )));
                }
                self.bytes += m.len() as usize;
                if self.bytes > limits.max_total_bytes {
                    return Err(Error::limit("Bundles exceed max_total_bytes."));
                }
                let before = Stamp::from(&m);
                if self.read {
                    let mut handle = open(&dir, &name)?;
                    let stamp = |f: &cap_std::fs::File| {
                        f.metadata()
                            .map(|m| Stamp::from(&m))
                            .map_err(|e| Error::io("Cannot verify source", e))
                    };
                    if stamp(&handle)? != before {
                        return Err(changed());
                    }
                    let bytes = bounded(&mut handle, limits.max_file_bytes)?;
                    if stamp(&handle)? != before || bytes.len() != before.size as usize {
                        return Err(changed());
                    }
                    let hash = sha256(&bytes);
                    let file = bundle.file(&path);
                    let raw = String::from_utf8(bytes).map_err(|_| {
                        Error::new(5, "INVALID_ENCODING", format!("Convert {file} to UTF-8."))
                    })?;
                    self.files.push(Source {
                        alias: bundle.alias.clone(),
                        path,
                        file,
                        hash,
                        raw,
                    });
                }
                self.stamps.insert(key, before);
            }
        }
        Ok(())
    }

    /// Traverse every configured root. The verification pass skips file contents.
    fn capture(project: &Project, read: bool) -> Result<Self> {
        let mut walk = Self {
            read,
            ..Self::default()
        };
        let root = ambient(&project.root)?;
        for b in &project.config.bundles {
            walk.visit(
                directory(&root, &b.root, false)?,
                b,
                "",
                &project.config.limits,
            )?;
        }
        Ok(walk)
    }
}

/// Compare the walks, then hash the OKF pin, configuration and sorted source records.
/// Length prefixes keep adjacent fields distinct even when their contents overlap.
fn once(project: &Project) -> Result<Snapshot> {
    let mut walk = Walk::capture(project, true)?;
    let final_walk = Walk::capture(project, false)?;
    if walk.stamps != final_walk.stamps
        || walk.entries != final_walk.entries
        || walk.dirs != final_walk.dirs
    {
        return Err(changed());
    }
    walk.files
        .sort_unstable_by(|a, b| (&a.alias, &a.path).cmp(&(&b.alias, &b.path)));
    let mut digest = Sha256::new();
    let mut field = |s: &str| {
        digest.update((s.len() as u64).to_be_bytes());
        digest.update(s.as_bytes());
    };
    field("openctx-snapshot-v1");
    field(&profile().commit);
    field(json_line(&project.config).trim_end());
    for src in &walk.files {
        field(&src.alias);
        field(&src.path);
        field(&src.hash);
    }
    Ok(Snapshot {
        id: hex::encode(digest.finalize()),
        files: walk.files,
        entries: walk.entries,
    })
}

/// Retry the whole scan once if a file or directory changed during capture.
pub(crate) fn scan(project: &Project) -> Result<Snapshot> {
    match once(project) {
        Err(e) if e.exit == 6 => once(project),
        result => result,
    }
}
