//! CPU-only E5 inference. No discovery, downloads or native code paths from workspace data.

use {
    super::{
        cache::Cache,
        passages::{self, Encoder, Row},
        *,
    },
    ort::{session::Session, value::Tensor},
    sentencepiece_rust::SentencePieceProcessor,
    std::{
        env,
        fs::{self, File},
        io::Read,
        os::fd::AsRawFd,
        sync::Mutex,
    },
};

pub(crate) struct Store {
    root: PathBuf,
    loaded: Mutex<Option<Loaded>>,
}

struct Loaded {
    model: E5,
    rows: Vec<Row>,
}

fn assets() -> Error {
    unavailable(
        "assets_invalid",
        "Check the pinned onnx/model.onnx and sentencepiece.bpe.model files outside the workspace and rebuild the index.",
    )
}

fn runtime() -> Error {
    unavailable(
        "runtime_unavailable",
        "Set OPENCTX_ORT_DYLIB to the absolute path of the pinned ONNX Runtime 1.31.0 CPU library outside the project.",
    )
}

fn failed() -> Error {
    unavailable(
        "inference_failed",
        "E5 inference failed. Verify the pinned CPU profile and rebuild the index.",
    )
}

impl Store {
    pub fn new(root: PathBuf) -> Self {
        Self {
            root,
            loaded: Mutex::new(None),
        }
    }

    fn location(&self, create: bool) -> Result<(PathBuf, Cache)> {
        let root = self.root.canonicalize().map_err(|_| assets())?;
        let base = env::var_os("XDG_CACHE_HOME")
            .filter(|p| !p.is_empty())
            .map(PathBuf::from)
            .or_else(|| env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))
            .ok_or_else(|| {
                unavailable(
                    "cache_unavailable",
                    "Set XDG_CACHE_HOME to a private absolute path outside the project.",
                )
            })?;
        let cache = Cache::open(&root, &base, create)?;
        Ok((root, cache))
    }

    pub fn build(&self, index: &Index, model_dir: &Path) -> Result<Value> {
        let (root, cache) = self.location(true)?;
        let model_dir = model_dir.canonicalize().map_err(|_| assets())?;
        let mut model = E5::open(&root, &model_dir)?;
        let rows = passages::build(index, &mut model)?;
        let bytes = cache.save(index, &model_dir, &rows)?;
        let result = json!({"schema":"index.v1","snapshot_id":index.snapshot,"provider_fingerprint":fingerprint(),
            "profile":profile(),"passages":rows.len(),"bytes":bytes});
        *self.loaded.lock().map_err(|_| failed())? = Some(Loaded { model, rows });
        Ok(result)
    }
}

impl Provider for Store {
    fn discover(
        &self,
        index: &Index,
        text: &str,
        eligible: &[bool],
    ) -> Result<Vec<(usize, Support)>> {
        let mut guard = self.loaded.lock().map_err(|_| failed())?;
        if guard.is_none() {
            let (root, cache) = self.location(false)?;
            let (model_dir, rows) = cache.load(index)?;
            let model = E5::open(&root, &model_dir)?;
            *guard = Some(Loaded { model, rows });
        }
        let Loaded { model, rows } = guard.as_mut().expect("loaded for this immutable workspace");
        passages::search(index, model, rows, text, eligible, MIN_SCORE)
    }
}

struct E5 {
    session: Session,
    tokenizer: SentencePieceProcessor,
}

/// Validate bytes from a regular file before handing them to any parser.
fn read_pinned(root: &Path, path: &Path, size: u64, digest: &str) -> Result<(File, Vec<u8>)> {
    if !path.is_absolute()
        || path.starts_with(root)
        || path.canonicalize().map_err(|_| assets())? != path
    {
        return Err(assets());
    }
    let valid = |m: fs::Metadata| m.is_file() && m.len() == size;
    if !valid(path.symlink_metadata().map_err(|_| assets())?) {
        return Err(assets());
    }
    let mut file = File::open(path).map_err(|_| assets())?;
    if !valid(file.metadata().map_err(|_| assets())?) {
        return Err(assets());
    }
    let mut bytes = Vec::with_capacity(size as usize + 1);
    (&mut file)
        .take(size + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| assets())?;
    if bytes.len() != size as usize || sha256(&bytes) != digest {
        return Err(assets());
    }
    Ok((file, bytes))
}

impl E5 {
    fn open(root: &Path, dir: &Path) -> Result<Self> {
        let tokenizer = read_pinned(
            root,
            &dir.join("sentencepiece.bpe.model"),
            5_069_051,
            TOKENIZER,
        )?
        .1;
        let library = env::var_os("OPENCTX_ORT_DYLIB").ok_or_else(runtime)?;
        let (handle, _) =
            read_pinned(root, Path::new(&library), 29_352_200, RUNTIME).map_err(|_| runtime())?;
        // Load the checked file descriptor, even if its path has since been replaced.
        let env = ort::init_from(format!("/proc/self/fd/{}", handle.as_raw_fd()))
            .map_err(|_| runtime())?
            .build()
            .map_err(|_| runtime())?;
        let model = read_pinned(root, &dir.join("onnx/model.onnx"), 470_268_510, MODEL)?.1;
        let session = Session::builder(&env)
            .map_err(|_| runtime())?
            .with_intra_threads(2)
            .map_err(|_| runtime())?
            .with_inter_threads(1)
            .map_err(|_| runtime())?
            .with_deterministic_compute(true)
            .map_err(|_| runtime())?
            .commit_from_memory(&model)
            .map_err(|_| assets())?;
        drop(model);
        let tokenizer = SentencePieceProcessor::from_bytes(&tokenizer).map_err(|_| assets())?;
        Ok(Self { session, tokenizer })
    }
}

impl Encoder for E5 {
    /// XLM-R reserves slot 1 for padding and maps SentencePiece unknowns to slot 3.
    fn encode(&self, text: &str) -> Result<Vec<i64>> {
        Ok(self
            .tokenizer
            .encode(text)
            .map_err(|_| failed())?
            .into_iter()
            .map(|id| if id == 0 { 3 } else { i64::from(id) + 1 })
            .collect())
    }

    /// One unpadded sequence. Mean pool every attended token, including BOS and EOS.
    fn embed(&mut self, tokens: &[i64]) -> Result<Vec<f32>> {
        let n = tokens.len();
        let tensor = |v: Vec<i64>| Tensor::from_array(([1, n], v)).map_err(|_| failed());
        let outputs = self
            .session
            .run(ort::inputs![
                "input_ids"=>tensor(tokens.to_vec())?, "attention_mask"=>tensor(vec![1;n])?,
                "token_type_ids"=>tensor(vec![0;n])?
            ])
            .map_err(|_| failed())?;
        let (shape, data) = outputs["last_hidden_state"]
            .try_extract_tensor::<f32>()
            .map_err(|_| failed())?;
        if **shape != [1, n as i64, DIM as i64] {
            return Err(passages::invalid());
        }
        let mut pooled = vec![0f64; DIM];
        for token in data.chunks_exact(DIM) {
            for (out, &v) in pooled.iter_mut().zip(token) {
                *out += f64::from(v);
            }
        }
        Ok(pooled.into_iter().map(|v| (v / n as f64) as f32).collect())
    }
}

/// Check the predeclared cut against development controls without exposing a threshold knob.
#[test]
#[ignore = "requires separately provisioned E5 assets and ONNX Runtime"]
fn calibrate_e5() {
    let root = Path::new("fixtures/semantic");
    let ws = crate::Workspace::open(root).unwrap();
    let index = &ws.index;
    let assets = env::var_os("OPENCTX_MODEL_DIR").expect("supply the pinned E5 profile");
    let mut model = E5::open(&root.canonicalize().unwrap(), Path::new(&assets)).unwrap();
    let rows = passages::build(index, &mut model).unwrap();
    let mut request = Request::new();
    request.task = Some("calibration".into());
    request.only.push("local".into());
    let req = request
        .resolve(
            &index.config,
            instant("2026-12-01T00:00:00Z").unwrap(),
            None,
        )
        .unwrap();
    let eligible: Vec<_> = index
        .docs
        .iter()
        .map(|d| crate::retrieval::exclusion(d, &req).is_none())
        .collect();
    let mut controls = Vec::new();
    let mut positives = Vec::new();
    for line in fs::read_to_string(root.join("development.jsonl"))
        .unwrap()
        .lines()
    {
        let case: Value = serde_json::from_str(line).unwrap();
        let hits = passages::search(
            index,
            &mut model,
            &rows,
            case["query"].as_str().unwrap(),
            &eligible,
            0,
        )
        .unwrap();
        if let Some(id) = case["expected"].as_str() {
            positives.push(
                hits.iter()
                    .find(|(i, _)| index.docs[*i].id == id)
                    .unwrap()
                    .1
                    .cosine_micros,
            );
        } else {
            controls.push(hits.iter().map(|(_, s)| s.cosine_micros).max().unwrap());
        }
    }
    let highest = *controls.iter().max().unwrap();
    let cutoff = (highest / 1000 + 1) * 1000;
    println!(
        "Highest control {highest}, cutoff {cutoff}, positives {}/{}",
        positives.iter().filter(|&&s| s >= cutoff).count(),
        positives.len()
    );
    assert_eq!((positives.len(), controls.len()), (12, 10));
    assert_eq!(cutoff, MIN_SCORE);
}
