//! Preview and apply project setup and Skill installation without overwriting unrelated files.

use {
    super::*,
    cap_tempfile::{TempDir, TempFile},
    std::io::Write,
};

/// Report a destination that cannot be created without replacing existing data.
pub(super) fn conflict() -> Error {
    Error::new(
        7,
        "WRITE_CONFLICT",
        "Refusing to overwrite an unexpected file. Review the existing content first.",
    )
}

/// Read a regular file for a byte comparison before deciding whether to write.
pub(super) fn existing(parent: &Dir, name: &str) -> Result<Option<Vec<u8>>> {
    let Some(meta) = metadata(parent, name)? else {
        return Ok(None);
    };
    if linked(&meta) {
        return Err(Error::outside());
    }
    if !meta.is_file() || meta.len() > MAX_BYTES as u64 {
        return Err(conflict());
    }
    bounded(open(parent, name)?, MAX_BYTES).map(Some)
}

/// Use a no-clobber hard link for creation. A simultaneous creator wins
/// without exposing a partial file. Only explicit replacement uses rename.
pub(super) fn publish(
    dir: &Dir,
    name: &str,
    data: &[u8],
    replace: bool,
    permissions: Option<&cap_std::fs::Permissions>,
) -> Result<()> {
    // Limit access before writing bytes, including to a named temporary file.
    let save = |file: &mut cap_std::fs::File| -> Result<()> {
        if let Some(permissions) = permissions {
            #[cfg(unix)]
            let permissions = {
                use cap_std::fs::{Permissions, PermissionsExt};
                Permissions::from_mode(permissions.mode() & 0o777)
            };
            #[cfg(not(unix))]
            let permissions = permissions.clone();
            file.set_permissions(permissions)
                .map_err(|e| Error::io("Cannot retain file permissions", e))?;
        }
        file.write_all(data)
            .and_then(|_| file.flush())
            .and_then(|_| file.sync_all())
            .map_err(|e| Error::io("Cannot save temporary file", e))
    };
    if replace {
        let mut tmp =
            TempFile::new(dir).map_err(|e| Error::io("Cannot create temporary file", e))?;
        save(tmp.as_file_mut())?;
        tmp.replace(name)
            .map_err(|e| Error::io("Cannot replace project file", e))
    } else {
        let tmp =
            TempDir::new_in(dir).map_err(|e| Error::io("Cannot create temporary directory", e))?;
        let mut file = tmp
            .open_with("data", OpenOptions::new().write(true).create_new(true))
            .map_err(|e| Error::io("Cannot create temporary file", e))?;
        save(&mut file)?;
        drop(file);
        tmp.hard_link("data", dir, name).map_err(|e| {
            if e.kind() == io::ErrorKind::AlreadyExists {
                conflict()
            } else {
                Error::io("Cannot install project file", e)
            }
        })
    }
}

/// Check a directory chain without creating missing components during a dry run.
pub(super) fn inspect(workspace: &Dir, path: &str) -> Result<Option<Dir>> {
    if path == "." {
        return directory(workspace, path, false).map(Some);
    }
    let mut dir = directory(workspace, ".", false)?;
    for segment in path.split('/') {
        let Some(m) = metadata(&dir, segment)? else {
            return Ok(None);
        };
        if linked(&m) {
            return Err(Error::outside());
        }
        if !m.is_dir() {
            return Err(conflict());
        }
        dir = directory(&dir, segment, false)?;
    }
    Ok(Some(dir))
}

/// Configuration shared by init and one-command project setup.
pub(crate) fn initial_config(root: &str) -> String {
    format!(
        "schema = 1\n\n[[bundles]]\nalias = \"local\"\nroot = {}\n",
        toml::Value::String(root.to_owned())
    )
}

/// Plan or create the configuration and knowledge root. Reject conflicting configuration.
pub(crate) fn init(cwd: &Path, root: &str, dry: bool) -> Result<Value> {
    let dir = ambient(cwd)?;
    let root = normalize_root(root)?;
    let name = "openctx.toml";
    let config = initial_config(&root);
    let old = existing(&dir, name)?;
    if old.as_deref().is_some_and(|s| s != config.as_bytes()) {
        return Err(conflict());
    }
    let missing = inspect(&dir, &root)?.is_none();
    if !dry {
        if missing {
            directory(&dir, &root, true)?;
        }
        if old.is_none() {
            publish(&dir, name, config.as_bytes(), false, None)?;
        }
    }
    Ok(
        json!({"schema":"init.v1","action":"init","planned":dry,"changed":!dry&&(missing||old.is_none()),
        "files":[{"path":name,"before":old.map(sha256),"after":sha256(config)},{"path":root}]}),
    )
}

/// Compare installed bytes with the embedded Skills, given as directory and content.
/// Check mode reports drift, and installation requires explicit replacement when the
/// contents differ. Every file is inspected before the first write.
pub(crate) fn skill_files(
    cwd: &Path,
    skills: &[(String, &str)],
    check: bool,
    dry: bool,
    replace: bool,
) -> Result<Value> {
    let name = "SKILL.md";
    let root = ambient(cwd)?;
    let mut files = Vec::new();
    let mut stale = Vec::new();
    for (parent, content) in skills {
        let old = match inspect(&root, parent)? {
            Some(dir) => existing(&dir, name)?,
            None => None,
        };
        if old.as_deref() != Some(content.as_bytes()) {
            if check {
                return Err(Error::new(
                    7,
                    "SKILL_DRIFT",
                    "A project Skill is missing or differs from this build.",
                ));
            }
            if old.is_some() && !replace {
                return Err(conflict());
            }
            stale.push((parent, content, old.is_some()));
        }
        files.push(json!({"path":format!("{parent}/{name}"),"before":old.map(sha256),"after":sha256(content)}));
    }
    if !dry {
        for (parent, content, exists) in &stale {
            let dir = directory(&root, parent, true)?;
            let permissions = metadata(&dir, name)?.map(|m| m.permissions());
            publish(
                &dir,
                name,
                content.as_bytes(),
                *exists,
                permissions.as_ref(),
            )?;
        }
    }
    Ok(
        json!({"schema":"skill.v1","action":if check{"check"}else{"install"},"planned":dry,
        "changed":!dry&&!stale.is_empty(),"files":files}),
    )
}
