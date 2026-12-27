# 0012 · Opt in to one offline E5 profile

The default remains `lexical-v2`. An explicit retrieval mode selects v2 wire formats and can request exact cosine discovery. The CLI, in-process workspace and tests share the same eligibility and packet fitter. The frozen v1 evaluation, MCP tools and ordinary installation require no model. A network embedding API would change the trust boundary. An approximate search service adds operational cost at this scale. Neither is needed to scan 8,192 passages.

## Pinned inputs

Provision these files separately. The [E5 model card](https://huggingface.co/intfloat/multilingual-e5-small) documents the MIT license, prefixes and pooling. Use [revision 614241f622f53c4eeff9890bdc4f31cfecc418b3](https://huggingface.co/intfloat/multilingual-e5-small/tree/614241f622f53c4eeff9890bdc4f31cfecc418b3). The first supported host is Linux x86-64 glibc with the CPU library from the [ONNX Runtime 1.31.0 release](https://pypi.org/project/onnxruntime/1.31.0/) under MIT. An administrator can extract the library from the specified wheel without installing Python packages. Retain the accompanying notices.

| Input | SHA-256 |
| --- | --- |
| `onnx/model.onnx` | `ca456c06b3a9505ddfd9131408916dd79290368331e7d76bb621f1cba6bc8665` |
| `sentencepiece.bpe.model` | `cfc8146abe2a0488e9e2a0c56de7952f7c11ab059eca145a0a727afce0db2865` |
| `onnxruntime-1.31.0-cp313-cp313-manylinux_2_28_x86_64.whl` | `37fd78cee5160c7a43a1730ccb3682ffd880af9c9e80385d625c0c2f8b125809` |
| `onnxruntime/capi/libonnxruntime.so.1.31.0` | `21901b1b02233484b80888c16f4f5473742f796bf5528d5d0c4073dbe9802001` |

The optional dependencies are [ort 2.0.0-rc.15](https://docs.rs/ort/2.0.0-rc.15/ort/) with dynamic loading and API 31, and [sentencepiece-rust 0.1.1](https://docs.rs/sentencepiece-rust/0.1.1/sentencepiece_rust/). The latter has no dependencies. Two broader tokenizer stacks pulled in unmaintained dependencies. The pinned encoder and the model's tokenizer.json via tokenizers 0.22.2 produced identical input IDs on 2,032 sampled lines. Literal special-token strings in document text are ordinary SentencePiece input.

The eight additions to Cargo.lock include the two direct dependencies, ort-sys, libloading, ndarray, matrixmultiply, rawpointer and num-complex. The dependency review issue for this change is **Review the pinned E5 runtime at each upgrade**. The release maintainer owns the ISC allowance for libloading 0.9.1, the native loader needed by ort. Its permission and copyright notice must travel with binaries. The allowance expires on dependency change or 2027-03-31, whichever comes first. Recheck the license before renewing. No security advisory is ignored.

## Preprocessing and evaluation

The `e5-headings-mean-v1` profile splits at top-level Markdown heading events, including subheadings. It bounds each source chunk to 1,536 UTF-8 bytes and prefers a word boundary near the end. Shorten it further until the input fits. The prefix is `passage: `, followed by the title (up to 96 bytes), nearest heading line (64 bytes) and original chunk separated with line feeds. Keep nonempty text and skip deprecated documents. Queries use `query: ` and up to 4,096 bytes of trimmed text. Limit each input to 254 content tokens plus BOS and EOS. Use the [XLM-R mapping](https://github.com/huggingface/transformers/blob/v4.57.1/src/transformers/models/xlm_roberta/tokenization_xlm_roberta.py) with BOS 0, EOS 2, unknown 3 and ordinary SentencePiece IDs offset by one.

Run one unpadded sequence at a time with all attention entries set, zero token types, two intra-op threads, one inter-op thread and deterministic compute enabled. Average all 384-dimensional token embeddings including markers, accumulate in f64, normalize and store f32 unit vectors. Reject invalid dimensions, zeros and non-finite numbers. Scan eligible unit vectors exactly, sum products in f64, round positive cosine scores to millionths, keep the strongest passage per concept and prefer the earliest range on ties. Order ties by qualified ID. Eligibility, redirects, mandatory text, group limits and graph expansion stay outside the model. A vector candidate receives no additive lexical, role, trust or graph score. The packet can excerpt the matching passage.

On [development queries](../../fixtures/semantic/development.jsonl) take the first multiple of 1,000 strictly above every irrelevant control's top score. Select the input layout delivering the most labeled positives with this rule. The title and heading layout returned 4/12. Body alone, a title with a period and a title with a colon each returned 3/12. The highest of ten control scores was 839,731. Freeze `e5-small-dev-v1` at 840,000 before evaluating [held-out cases](../../fixtures/semantic/held-out.jsonl). Changing any profile constant needs fresh calibration, an independent comparison and a new fingerprint.

See [offline results](../semantic.md#offline-job) for the comparison and its limits. Roll back by omitting the mode, removing the disposable cache and rebuilding without the feature. No document migration is required.
