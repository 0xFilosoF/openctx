//! Preflight project-local files and roll back only bytes written by this operation.

use {
    super::{
        write::{conflict, existing, inspect, publish},
        *,
    },
    std::collections::BTreeMap,
};

struct Edit {
    path: String,
    before: Option<Vec<u8>>,
    after: Option<Vec<u8>>,
}

impl Edit {
    fn split(&self) -> (&str, &str) {
        self.path.rsplit_once('/').unwrap_or((".", &self.path))
    }
}

/// A plan owns an open directory and the exact preimages it inspected.
/// No entry supplied by a receipt is used as a path.
pub(crate) struct Plan {
    dir: Dir,
    edits: Vec<Edit>,
    directories: Vec<String>,
}

impl Plan {
    pub fn new(root: &Path) -> Result<Self> {
        Ok(Self {
            dir: ambient(root)?,
            edits: vec![],
            directories: vec![],
        })
    }
    pub fn has_dir(&self, path: &str) -> Result<bool> {
        if path != "." && !relative(path) {
            return Err(Error::outside());
        }
        Ok(inspect(&self.dir, path)?.is_some())
    }
    /// Report existing, unconfigured OKF roots without traversing the code tree.
    pub fn candidates(&self) -> Result<Vec<String>> {
        let mut candidates = Vec::new();
        let entries = self
            .dir
            .entries()
            .map_err(|e| Error::io("Cannot list project", e))?;
        for entry in entries {
            let name = entry
                .map_err(|e| Error::io("Cannot read project entry", e))?
                .file_name();
            let Some(name) = name.to_str().filter(|s| !s.starts_with('.') && relative(s)) else {
                continue;
            };
            let Some(m) = metadata(&self.dir, name)? else {
                continue;
            };
            if !m.is_dir() || linked(&m) {
                continue;
            }
            if name == "knowledge" {
                candidates.push(name.to_owned());
                continue;
            }
            let sub = directory(&self.dir, name, false)?;
            if metadata(&sub, "index.md")?
                .is_some_and(|m| m.is_file() && !linked(&m) && m.len() <= MAX_BYTES as u64)
            {
                let raw = bounded(open(&sub, "index.md")?, MAX_BYTES)?;
                if let Ok(text) = std::str::from_utf8(&raw)
                    && text.starts_with("---")
                    && text
                        .lines()
                        .skip(1)
                        .take_while(|line| *line != "---")
                        .any(|line| line.starts_with("okf_version:"))
                {
                    candidates.push(name.to_owned());
                }
            }
        }
        candidates.sort();
        Ok(candidates)
    }
    pub fn read(&self, path: &str) -> Result<Option<Vec<u8>>> {
        if !relative(path) {
            return Err(Error::outside());
        }
        let (parent, name) = path.rsplit_once('/').unwrap_or((".", path));
        match inspect(&self.dir, parent)? {
            Some(dir) => existing(&dir, name),
            None => Ok(None),
        }
    }
    pub fn mkdir(&mut self, path: &str) -> Result<()> {
        if !self.has_dir(path)? {
            self.directories.push(path.into());
        }
        Ok(())
    }
    pub fn stage(
        &mut self,
        path: &str,
        before: Option<Vec<u8>>,
        after: Option<Vec<u8>>,
    ) -> Result<()> {
        if !relative(path) || self.edits.iter().any(|e| e.path == path) {
            return Err(conflict());
        }
        if after.as_ref().is_some_and(|b| b.len() > MAX_BYTES) {
            return Err(Error::limit("Managed file exceeds 1 MiB."));
        }
        if before != after {
            self.edits.push(Edit {
                path: path.to_owned(),
                before,
                after,
            });
        }
        Ok(())
    }
    pub fn changes(&self) -> BTreeMap<String, Value> {
        let mut changes: BTreeMap<_, _> = self
            .directories
            .iter()
            .map(|d| (d.clone(), json!({"create_directory":true})))
            .collect();
        for edit in &self.edits {
            changes.insert(edit.path.clone(),json!({"before":edit.before.as_ref().map(sha256),"after":edit.after.as_ref().map(sha256)}));
        }
        changes
    }

    fn ensure(&self, path: &str, created: &mut Vec<String>) -> Result<Dir> {
        let mut dir = directory(&self.dir, ".", false)?;
        if path == "." {
            return Ok(dir);
        }
        let mut prefix = String::new();
        for segment in path.split('/') {
            if !prefix.is_empty() {
                prefix.push('/');
            }
            prefix.push_str(segment);
            if metadata(&dir, segment)?.is_none() {
                dir.create_dir(segment)
                    .map_err(|e| Error::io("Cannot create project directory", e))?;
                created.push(prefix.clone());
            }
            dir = directory(&dir, segment, false)?;
        }
        Ok(dir)
    }

    /// Check every preimage again immediately before commit. The no-clobber
    /// create path protects simultaneous creators. Never undo someone else's edit.
    pub fn commit(self) -> Result<()> {
        self.apply(usize::MAX)
    }

    fn apply(self, interrupt_at: usize) -> Result<()> {
        for edit in &self.edits {
            if self.read(&edit.path)? != edit.before {
                return Err(conflict());
            }
            let (parent, name) = edit.split();
            if let Some(dir) = inspect(&self.dir, parent)?
                && metadata(&dir, name)?.is_some_and(|m| m.permissions().readonly())
            {
                return Err(conflict());
            }
        }
        let mut created = Vec::new();
        let mut done = 0;
        let result = (|| {
            for path in &self.directories {
                self.ensure(path, &mut created)?;
            }
            for edit in &self.edits {
                if done == interrupt_at {
                    return Err(conflict());
                }
                let (parent, name) = edit.split();
                let dir = self.ensure(parent, &mut created)?;
                if existing(&dir, name)? != edit.before {
                    return Err(conflict());
                }
                change(&dir, name, &edit.after, edit.before.is_some())?;
                done += 1;
            }
            Ok(())
        })();
        if result.is_err() {
            let mut failed = false;
            for edit in self.edits[..done].iter().rev() {
                let (parent, name) = edit.split();
                let rollback = directory(&self.dir, parent, false).and_then(|dir| {
                    if existing(&dir, name)? != edit.after {
                        return Err(conflict());
                    }
                    change(&dir, name, &edit.before, edit.after.is_some())
                });
                failed |= rollback.is_err();
            }
            for path in created.iter().rev() {
                let (parent, name) = path.rsplit_once('/').unwrap_or((".", path));
                if let Ok(dir) = directory(&self.dir, parent, false) {
                    let _ = dir.remove_dir(name);
                }
            }
            if failed {
                return Err(Error::new(
                    7,
                    "WRITE_CONFLICT",
                    "Project changed during rollback. Inspect openctx status and local edits.",
                ));
            }
        }
        result
    }
}

fn change(dir: &Dir, name: &str, data: &Option<Vec<u8>>, replace: bool) -> Result<()> {
    match data {
        Some(bytes) => publish(dir, name, bytes, replace),
        None => dir
            .remove_file(name)
            .map_err(|e| Error::io("Cannot remove managed file", e)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rollback_restores_preimages_and_leaves_existing_directories() {
        let root = tempfile::tempdir().unwrap();
        std::fs::write(root.path().join("config"), b"user").unwrap();
        for n in 0..3 {
            let mut plan = Plan::new(root.path()).unwrap();
            plan.mkdir("knowledge").unwrap();
            plan.stage("config", Some(b"user".to_vec()), Some(b"modified".to_vec()))
                .unwrap();
            plan.stage(".agents/skills/reader/SKILL.md", None, Some(vec![42]))
                .unwrap();
            plan.stage(".openctx/clients.json", None, Some(vec![42]))
                .unwrap();
            assert!(plan.apply(n).is_err());
            assert_eq!(std::fs::read(root.path().join("config")).unwrap(), b"user");
            assert_eq!(std::fs::read_dir(root.path()).unwrap().count(), 1);
        }
    }
}
