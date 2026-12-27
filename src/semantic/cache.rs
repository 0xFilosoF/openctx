//! Private per-workspace index. One atomic replacement commits the manifest and all rows together.

use {
    super::{
        passages::{Row, check_unit},
        *,
    },
    cap_fs_ext::{DirExt, FollowSymlinks, OpenOptionsFollowExt},
    cap_std::{
        ambient_authority,
        fs::{
            Dir, DirBuilder, DirBuilderExt, MetadataExt, OpenOptions, Permissions, PermissionsExt,
        },
    },
    cap_tempfile::TempFile,
    serde::{Deserialize, Serialize},
    std::{
        fs,
        io::{self, Read, Write},
        os::unix::fs::MetadataExt as UnixMetadataExt,
    },
};

const ROW_BYTES: usize = (3 + DIM) * 4;
const MAX_HEADER: usize = 16 * 1024;
const MAX_FILE: usize = MAX_HEADER + 66 + MAX_ROWS * ROW_BYTES;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    workspace: String,
    snapshot: String,
    sources: String,
    profile: Value,
    model_dir: PathBuf,
    rows: usize,
}

/// Length-delimited canonical pairs in qualified-ID order. The snapshot also covers config.
fn sources(index: &Index) -> String {
    let hashes: Vec<_> = index.docs.iter().map(|d| (&d.id, &d.hash)).collect();
    sha256(json_line(&hashes))
}

pub(super) struct Cache {
    dir: Dir,
    name: String,
    workspace: String,
    owner: u32,
}

fn inaccessible() -> Error {
    unavailable(
        "cache_unavailable",
        "Use a private openctx directory under an absolute XDG_CACHE_HOME outside the workspace.",
    )
}

fn missing() -> Error {
    unavailable(
        "index_missing",
        "Run openctx index build --model-dir /absolute/path/to/local-model in this workspace.",
    )
}

fn invalid() -> Error {
    unavailable(
        "index_invalid",
        "Invalid semantic cache. Rebuild with openctx index build --model-dir /absolute/path/to/local-model.",
    )
}

fn check_file(meta: &cap_std::fs::Metadata, owner: u32) -> Result<()> {
    if !meta.is_file() || meta.uid() != owner || meta.mode() & 0o077 != 0 || meta.nlink() != 1 {
        return Err(inaccessible());
    }
    Ok(())
}

impl Cache {
    /// The caller selects the cache base. A checkout can never supply it through a config key.
    pub fn open(root: &Path, base: &Path, create: bool) -> Result<Self> {
        if !base.is_absolute() || base.starts_with(root) {
            return Err(inaccessible());
        }
        let no_dir = |e: io::Error| {
            if !create && e.kind() == io::ErrorKind::NotFound {
                missing()
            } else {
                inaccessible()
            }
        };
        let owner = fs::metadata("/proc/self")
            .map_err(|_| inaccessible())?
            .uid();
        if create && !base.exists() {
            let parent = base.parent().ok_or_else(inaccessible)?;
            if parent.canonicalize().map_err(no_dir)?.starts_with(root) {
                return Err(inaccessible());
            }
            let mut opts = fs::DirBuilder::new();
            std::os::unix::fs::DirBuilderExt::mode(&mut opts, 0o700);
            if let Err(e) = opts.create(base)
                && e.kind() != io::ErrorKind::AlreadyExists
            {
                return Err(inaccessible());
            }
        }
        let base = base.canonicalize().map_err(no_dir)?;
        if base.starts_with(root) {
            return Err(inaccessible());
        }
        let parent = Dir::open_ambient_dir(base, ambient_authority()).map_err(no_dir)?;
        if create {
            let mut opts = DirBuilder::new();
            opts.mode(0o700);
            if let Err(e) = parent.create_dir_with("openctx", &opts)
                && e.kind() != io::ErrorKind::AlreadyExists
            {
                return Err(inaccessible());
            }
        }
        let dir = parent.open_dir_nofollow("openctx").map_err(no_dir)?;
        let meta = dir.dir_metadata().map_err(no_dir)?;
        if meta.uid() != owner || meta.mode() & 0o077 != 0 {
            return Err(inaccessible());
        }
        let workspace = sha256(root.as_os_str().as_encoded_bytes());
        let name = format!("{workspace}.e5");
        match dir.symlink_metadata(&name) {
            Ok(m) => check_file(&m, owner)?,
            Err(e) if create && e.kind() == io::ErrorKind::NotFound => (),
            Err(e) => return Err(no_dir(e)),
        }
        Ok(Self {
            dir,
            name,
            workspace,
            owner,
        })
    }

    /// Keep a failed or interrupted build invisible to readers.
    fn publish(
        &self,
        write: impl FnOnce(&mut cap_std::fs::File) -> io::Result<()>,
    ) -> io::Result<()> {
        let mut file = TempFile::new(&self.dir)?;
        file.as_file()
            .set_permissions(Permissions::from_mode(0o600))?;
        write(file.as_file_mut())?;
        file.as_file().sync_all()?;
        file.replace(&self.name)
    }

    pub fn save(&self, index: &Index, model_dir: &Path, rows: &[Row]) -> Result<usize> {
        let header = Manifest {
            workspace: self.workspace.clone(),
            snapshot: index.snapshot.clone(),
            sources: sources(index),
            profile: profile(),
            model_dir: model_dir.into(),
            rows: rows.len(),
        };
        let mut data = serde_json::to_vec(&header).map_err(|_| invalid())?;
        if data.len() > MAX_HEADER || rows.len() > MAX_ROWS {
            return Err(invalid());
        }
        data.push(b'\n');
        data.reserve(rows.len() * ROW_BYTES);
        for row in rows {
            for n in [row.doc, row.start, row.end] {
                data.extend_from_slice(&u32::try_from(n).map_err(|_| invalid())?.to_le_bytes());
            }
            check_unit(&row.vector)?;
            for v in &row.vector {
                data.extend_from_slice(&v.to_le_bytes());
            }
        }
        let digest = sha256(&data);
        self.publish(|file| {
            writeln!(file, "{digest}")?;
            file.write_all(&data)
        })
        .map_err(|_| inaccessible())?;
        Ok(data.len() + 65)
    }

    pub fn load(&self, index: &Index) -> Result<(PathBuf, Vec<Row>)> {
        let mut opts = OpenOptions::new();
        opts.read(true).follow(FollowSymlinks::No);
        let file = self
            .dir
            .open_with(&self.name, &opts)
            .map_err(|_| inaccessible())?;
        let meta = file.metadata().map_err(|_| inaccessible())?;
        check_file(&meta, self.owner)?;
        if meta.len() > MAX_FILE as u64 {
            return Err(invalid());
        }
        let mut bytes = Vec::new();
        file.take(MAX_FILE as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| inaccessible())?;
        if bytes.len() > MAX_FILE {
            return Err(invalid());
        }
        self.decode(index, &bytes)
    }

    fn decode(&self, index: &Index, bytes: &[u8]) -> Result<(PathBuf, Vec<Row>)> {
        let (digest, data) = bytes.split_at_checked(65).ok_or_else(invalid)?;
        if digest[64] != b'\n' || digest[..64] != *sha256(data).as_bytes() {
            return Err(invalid());
        }
        let n = data
            .iter()
            .take(MAX_HEADER + 1)
            .position(|&b| b == b'\n')
            .ok_or_else(invalid)?;
        let header: Manifest = serde_json::from_slice(&data[..n]).map_err(|_| invalid())?;
        if header.workspace != self.workspace
            || header.snapshot != index.snapshot
            || header.profile != profile()
            || header.sources != sources(index)
        {
            return Err(unavailable(
                "index_stale",
                "Knowledge or model profile changed. Run openctx index build again.",
            ));
        }
        let bytes = &data[n + 1..];
        if header.rows > MAX_ROWS
            || bytes.len() != header.rows * ROW_BYTES
            || !header.model_dir.is_absolute()
        {
            return Err(invalid());
        }
        let mut rows = Vec::with_capacity(header.rows);
        let mut previous = (0, 0);
        for raw in bytes.chunks_exact(ROW_BYTES) {
            let number =
                |i| u32::from_le_bytes(raw[i..i + 4].try_into().expect("fixed row")) as usize;
            let (doc, start, end) = (number(0), number(4), number(8));
            let concept = index.docs.get(doc).ok_or_else(invalid)?;
            if previous > (doc, start)
                || start >= end
                || concept.status == "deprecated"
                || concept.body.text.get(start..end).is_none()
            {
                return Err(invalid());
            }
            previous = (doc, end);
            let vector: Vec<_> = raw[12..]
                .chunks_exact(4)
                .map(|v| f32::from_le_bytes(v.try_into().expect("one float")))
                .collect();
            check_unit(&vector).map_err(|_| invalid())?;
            rows.push(Row {
                doc,
                start,
                end,
                vector,
            });
        }
        Ok((header.model_dir, rows))
    }
}

#[cfg(test)]
mod tests {
    use {super::*, crate::Workspace, std::os::unix::fs::symlink};

    #[test]
    fn private_atomic_cache_rejects_replaced_deleted_and_corrupt_sources() {
        let temp = tempfile::tempdir().unwrap();
        let base = temp.path().join("base");
        let root = temp.path().join("workspace");
        fs::create_dir_all(root.join("knowledge")).unwrap();
        fs::write(
            root.join("openctx.toml"),
            "schema=1\n[[bundles]]\nalias='local'\nroot='knowledge'\n",
        )
        .unwrap();
        let filename = root.join("knowledge/a.md");
        let first = "---\ntype: Rule\n---\nold body\n";
        fs::write(&filename, first).unwrap();
        let ws = Workspace::open(&root).unwrap();
        let cache = Cache::open(&root, &base, true).unwrap();
        let mut vector = vec![0.; DIM];
        vector[0] = 1.;
        let rows = [Row {
            doc: 0,
            start: 0,
            end: 8,
            vector,
        }];
        let size = cache.save(&ws.index, Path::new("/model"), &rows).unwrap();
        let file = base.join("openctx").join(&cache.name);
        let bytes = fs::read(&file).unwrap();
        assert_eq!(size, bytes.len());
        assert_eq!(fs::metadata(&file).unwrap().mode() & 0o777, 0o600);
        assert_eq!(cache.dir.dir_metadata().unwrap().mode() & 0o777, 0o700);
        let (assets, entries) = cache.load(&ws.index).unwrap();
        assert_eq!(assets, Path::new("/model"));
        assert_eq!(entries[0].vector, rows[0].vector);
        cache
            .publish(|temporary| {
                temporary.write_all(b"interrupted")?;
                Err(io::Error::other("simulated failure"))
            })
            .unwrap_err();
        assert_eq!(fs::read(&file).unwrap(), bytes);
        let reason = || {
            cache
                .load(&Workspace::open(&root).unwrap().index)
                .unwrap_err()
                .details
                .unwrap()["reason"]
                .clone()
        };
        for changed in [
            "---\ntype: Rule\n---\nnew body\n",
            "---\ntype: Rule\nstatus: draft\n---\nold body\n",
        ] {
            fs::write(&filename, changed).unwrap();
            assert_eq!(reason(), "index_stale");
        }
        fs::remove_file(&filename).unwrap();
        assert_eq!(reason(), "index_stale");
        fs::write(&filename, first).unwrap();
        fs::write(&file, &bytes[..size - 1]).unwrap();
        assert_eq!(reason(), "index_invalid");
        // Even a well-checksummed obsolete profile or malformed row cannot be replayed.
        let resign = |data: &mut [u8]| {
            let hash = sha256(&data[65..]);
            data[..64].copy_from_slice(hash.as_bytes());
            fs::write(&file, data).unwrap();
        };
        let mut wrong_profile = bytes.clone();
        let offset = bytes
            .windows(MODEL.len())
            .position(|w| w == MODEL.as_bytes())
            .unwrap();
        wrong_profile[offset] = b'0';
        resign(&mut wrong_profile);
        assert_eq!(reason(), "index_stale");
        for (offset, invalid) in [
            (size - 4, f32::NAN.to_le_bytes()),
            (size - ROW_BYTES, u32::MAX.to_le_bytes()),
            (size - ROW_BYTES + 8, 999u32.to_le_bytes()),
        ] {
            let mut corrupted = bytes.clone();
            corrupted[offset..offset + 4].copy_from_slice(&invalid);
            resign(&mut corrupted);
            assert_eq!(reason(), "index_invalid");
        }
        fs::remove_file(&file).unwrap();
        symlink(&filename, &file).unwrap();
        assert!(Cache::open(&root, &base, true).is_err());
        assert!(cache.load(&ws.index).is_err());
        assert_eq!(fs::read_to_string(&filename).unwrap(), first);
    }

    #[test]
    fn reject_shared_symlinked_or_in_project_cache_and_read_only_misses() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("workspace");
        let base = temp.path().join("cache");
        fs::create_dir(&root).unwrap();
        assert!(Cache::open(&root, &root.join("cache"), true).is_err());
        assert!(Cache::open(&root, &base, false).is_err());
        assert!(!base.exists());
        fs::create_dir(&base).unwrap();
        let owned = base.join("openctx");
        symlink(&root, &owned).unwrap();
        assert!(Cache::open(&root, &base, true).is_err());
        fs::remove_file(&owned).unwrap();
        fs::create_dir(&owned).unwrap();
        fs::set_permissions(&owned, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
        assert!(Cache::open(&root, &base, true).is_err());
        assert!(!root.join("cache").exists());
    }
}
