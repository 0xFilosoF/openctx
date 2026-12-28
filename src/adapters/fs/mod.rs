//! Project discovery and bounded file access through directory handles.
//!
//! After opening the starting directory, descend into each bundle one
//! component at a time. Both the scanner and writers use these checks.

mod snapshot;
mod transaction;
mod write;
use {
    crate::domain::*,
    cap_fs_ext::{DirExt, FollowSymlinks, OpenOptionsFollowExt},
    cap_std::{
        ambient_authority,
        fs::{Dir, Metadata, OpenOptions},
    },
    std::{
        io::{self, Read},
        path::{Path, PathBuf},
    },
};
pub(crate) use {
    snapshot::scan,
    transaction::Plan,
    write::{initial_config, skill_files},
};

/// Maximum number of entries considered across all active bundles.
pub(crate) const MAX_ENTRIES: usize = 200_000;

/// The directory anchoring relative paths and its validated configuration.
pub(crate) struct Project {
    pub root: PathBuf,
    pub config: Config,
}

/// Open a starting directory selected by the caller or configuration discovery.
fn ambient(path: &Path) -> Result<Dir> {
    Dir::open_ambient_dir(path, ambient_authority())
        .map_err(|e| Error::io("Cannot open workspace", e))
}

/// Inspect an entry without following links. Only a missing entry yields `None`.
fn metadata(parent: &Dir, name: &str) -> Result<Option<Metadata>> {
    match parent.symlink_metadata(name) {
        Ok(m) => Ok(Some(m)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(Error::io("Cannot inspect workspace entry", e)),
    }
}

/// Recognize symbolic links and Windows reparse points before opening an entry.
fn linked(meta: &Metadata) -> bool {
    #[cfg(windows)]
    {
        use cap_fs_ext::OsMetadataExt;
        if meta.file_attributes() & 0x400 != 0 {
            return true;
        }
    }
    meta.file_type().is_symlink()
}

/// Descend from `parent` without following links, optionally creating missing directories.
fn directory(parent: &Dir, path: &str, create: bool) -> Result<Dir> {
    let mut dir = parent
        .try_clone()
        .map_err(|e| Error::io("Cannot open workspace", e))?;
    if path == "." {
        return Ok(dir);
    }
    if !relative(path) {
        return Err(Error::outside());
    }
    for name in path.split('/') {
        match metadata(&dir, name)? {
            Some(m) if linked(&m) => return Err(Error::outside()),
            None if create => dir
                .create_dir(name)
                .map_err(|e| Error::io("Cannot create project directory", e))?,
            _ => {}
        }
        dir = dir.open_dir_nofollow(name).map_err(|e| {
            Error::io(
                "Cannot open required directory. Check the configured root",
                e,
            )
        })?;
    }
    Ok(dir)
}

/// Open a regular file and check the handle before reading its contents.
fn open(parent: &Dir, name: &str) -> Result<cap_std::fs::File> {
    let mut opts = OpenOptions::new();
    opts.read(true).follow(FollowSymlinks::No);
    let file = parent
        .open_with(name, &opts)
        .map_err(|e| Error::io("Cannot read project file", e))?;
    let m = file
        .metadata()
        .map_err(|e| Error::io("Cannot inspect project file", e))?;
    if !m.is_file() || linked(&m) {
        return Err(Error::outside());
    }
    Ok(file)
}

/// Read one byte past the limit to distinguish overflow from an exact fit.
fn bounded(reader: impl Read, max: usize) -> Result<Vec<u8>> {
    let mut data = Vec::new();
    reader
        .take(max as u64 + 1)
        .read_to_end(&mut data)
        .map_err(|e| Error::io("Cannot read input", e))?;
    if data.len() > max {
        return Err(Error::limit(format!("Input exceeds {max} bytes.")));
    }
    Ok(data)
}

/// Read bounded UTF-8 input from a file, or from stdin when `path` is `-`.
pub(crate) fn read_input(path: &Path, max: usize) -> Result<String> {
    let bytes = if path == Path::new("-") {
        bounded(io::stdin().lock(), max)?
    } else {
        let (dir, name) = parent_name(path)?;
        let dir = ambient(dir)?;
        if let Some(m) = metadata(&dir, name)?
            && (linked(&m) || !m.is_file())
        {
            return Err(Error::outside());
        }
        bounded(open(&dir, name)?, max)?
    };
    String::from_utf8(bytes).map_err(|_| Error::usage("Supply a UTF-8 input file."))
}

/// Separate the file name from its parent, using the current directory for bare names.
fn parent_name(path: &Path) -> Result<(&Path, &str)> {
    let name = path
        .file_name()
        .and_then(|v| v.to_str())
        .ok_or_else(Error::outside)?;
    let dir = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    Ok((dir, name))
}

/// Resolve a bundle override, explicit configuration or nearest ancestor configuration.
/// Automatic discovery checks the directory containing `.git` before stopping.
pub(crate) fn discover(
    cwd: &Path,
    explicit: Option<&Path>,
    bundle: Option<&Path>,
) -> Result<Project> {
    if let Some(bundle) = bundle {
        let abs = cwd.join(bundle);
        let (dir, root) = if let Ok(rel) = abs.strip_prefix(cwd)
            && !rel
                .components()
                .any(|c| matches!(c, std::path::Component::ParentDir))
        {
            let s = rel
                .to_str()
                .ok_or_else(Error::outside)?
                .replace(std::path::MAIN_SEPARATOR, "/");
            (
                cwd,
                if s.is_empty() {
                    ".".into()
                } else {
                    normalize_root(&s)?
                },
            )
        } else {
            let (dir, name) = parent_name(&abs)?;
            (dir, normalize_root(name)?)
        };
        return Ok(Project {
            root: dir.to_owned(),
            config: Config::single(root),
        });
    }
    let file = if let Some(path) = explicit {
        cwd.join(path)
    } else {
        let (root, name) = location(cwd)?;
        root.join(name.ok_or_else(|| {
            Error::config("No workspace found. Run openctx init or pass --bundle DIR.")
        })?)
    };
    let (parent, filename) = parent_name(&file)?;
    // The managed config lives one level below the workspace. Its parent
    // must be opened through the workspace handle, even for explicit --config.
    let (root, text) = if file.ends_with(CONFIG) {
        let root = parent.parent().ok_or_else(Error::outside)?;
        let bytes = Plan::new(root)?
            .read(CONFIG)?
            .ok_or_else(|| Error::config("Missing .openctx/config.toml."))?;
        (
            root,
            String::from_utf8(bytes).map_err(|_| Error::config("Use a UTF-8 configuration."))?,
        )
    } else {
        (parent, read_input(&file, MAX_BYTES)?)
    };
    let mut config = Config::parse(&text)?;
    config.origin = Some(
        if file.ends_with(CONFIG) {
            CONFIG
        } else {
            filename
        }
        .to_owned(),
    );
    Ok(Project {
        root: root.to_owned(),
        config,
    })
}

pub(crate) const CONFIG: &str = ".openctx/config.toml";
pub(crate) const DEFAULT_ROOT: &str = ".openctx/knowledge";
pub(crate) const LEGACY: &str = "openctx.toml";

/// Do not silently select a different policy when a second config appears.
pub(crate) fn config_name(root: &Path) -> Result<Option<&'static str>> {
    let dir = ambient(root)?;
    let legacy = metadata(&dir, LEGACY)?.is_some();
    let managed = match write::inspect(&dir, ".openctx")? {
        Some(sub) => metadata(&sub, "config.toml")?.is_some(),
        None => false,
    };
    match (managed, legacy) {
        (true, true) => Err(Error::config(
            "Found both .openctx/config.toml and openctx.toml. Select one with --config or keep a single workspace configuration.",
        )),
        (true, false) => Ok(Some(CONFIG)),
        (false, true) => Ok(Some(LEGACY)),
        _ => Ok(None),
    }
}

/// Prefer the nearest configuration. A Git entry (including a linked worktree)
/// bounds discovery and anchors first setup when no configuration exists.
pub(crate) fn location(cwd: &Path) -> Result<(PathBuf, Option<&'static str>)> {
    for dir in cwd.ancestors() {
        let here = ambient(dir)?;
        if let Some(name) = config_name(dir)? {
            return Ok((dir.to_owned(), Some(name)));
        }
        if metadata(&here, ".git")?.is_some() {
            return Ok((dir.to_owned(), None));
        }
    }
    Ok((cwd.to_owned(), None))
}
