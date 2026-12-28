//! Split only at source UTF-8 boundaries. Cosine scores never enter BM25 statistics.

use super::*;
use std::collections::BTreeMap;

const PREFIX: &str = "passage: ";
const MAX_BYTES_PER_CHUNK: usize = 1536;

/// Encoders return content tokens. Framing adds the initial and final special tokens.
pub(super) trait Encoder {
    fn encode(&self, text: &str) -> Result<Vec<i64>>;
    fn embed(&mut self, tokens: &[i64]) -> Result<Vec<f32>>;
}

#[derive(Debug)]
pub(super) struct Row {
    pub doc: usize,
    pub start: usize,
    pub end: usize,
    pub vector: Vec<f32>,
}

pub(super) fn invalid() -> Error {
    unavailable(
        "invalid_vector",
        "Expected a finite nonzero 384-dimensional E5 vector. Check the pinned assets.",
    )
}

fn norm(vector: &[f32]) -> Result<f64> {
    let squared: f64 = vector.iter().map(|&v| f64::from(v).powi(2)).sum();
    if vector.len() != DIM || !squared.is_finite() || squared <= 0. {
        return Err(invalid());
    }
    Ok(squared.sqrt())
}

pub(super) fn check_unit(vector: &[f32]) -> Result<()> {
    if (norm(vector)? - 1.).abs() > 0.00001 {
        return Err(invalid());
    }
    Ok(())
}

fn embedding(encoder: &mut impl Encoder, content: &[i64]) -> Result<Vec<f32>> {
    let tokens = [&[0], content, &[2]].concat();
    let mut vector = encoder.embed(&tokens)?;
    let length = norm(&vector)?;
    for v in &mut vector {
        *v = (f64::from(*v) / length) as f32;
    }
    check_unit(&vector)?;
    Ok(vector)
}

/// Retain the nearest heading for later chunks, without attributing prefix text to source bytes.
pub(super) fn build(index: &Index, encoder: &mut impl Encoder) -> Result<Vec<Row>> {
    let mut rows = Vec::new();
    for (doc, concept) in index.docs.iter().enumerate() {
        let body = &concept.body;
        if concept.status == "deprecated" || body.text.is_empty() {
            continue;
        }
        let title = &concept.title[..concept.title.floor_char_boundary(96)];
        let mut start = 0;
        let mut heading = "";
        for end in body
            .sections
            .iter()
            .map(|s| s.raw.start)
            .chain([body.text.len()])
        {
            let section = &body.text[start..end];
            let mut chunk = section;
            while !chunk.is_empty() {
                let mut len = chunk.floor_char_boundary(MAX_BYTES_PER_CHUNK);
                let (raw, tokens) = loop {
                    let mut raw = &chunk[..len];
                    if len < chunk.len()
                        && let Some(boundary) =
                            raw.rfind(char::is_whitespace).filter(|&i| i > len / 2)
                    {
                        raw = &raw[..boundary];
                    }
                    let input = format!("{PREFIX}{title}\n{heading}\n{raw}");
                    let tokens = encoder.encode(&input)?;
                    if tokens.len() <= MAX_TOKENS - 2 {
                        break (raw, tokens);
                    }
                    len = chunk.floor_char_boundary(len / 2);
                    if len == 0 {
                        return Err(invalid());
                    }
                };
                if !raw.trim().is_empty() {
                    if rows.len() == MAX_ROWS {
                        return Err(Error::limit(
                            "The semantic index supports at most 8192 passages. Narrow the authorized workspace.",
                        ));
                    }
                    let begin = end - chunk.len();
                    rows.push(Row {
                        doc,
                        start: begin,
                        end: begin + raw.trim_end_matches(['\r', '\n']).len(),
                        vector: embedding(encoder, &tokens)?,
                    });
                }
                chunk = &chunk[raw.len()..];
            }
            start = end;
            if end < body.text.len() {
                let next = body.text[end..].lines().next().unwrap_or_default();
                heading = &next[..next.floor_char_boundary(64)];
            }
        }
    }
    Ok(rows)
}

/// Scan all eligible rows and retain the strongest passage per concept, earliest on ties.
/// The ranker later applies the command's limit in score then qualified-ID order.
pub(super) fn search(
    index: &Index,
    encoder: &mut impl Encoder,
    rows: &[Row],
    query: &str,
    eligible: &[bool],
    minimum: u64,
) -> Result<Vec<(usize, Support)>> {
    let query = query.trim();
    let mut tokens = encoder.encode(&format!(
        "query: {}",
        &query[..query.floor_char_boundary(4096)]
    ))?;
    tokens.truncate(MAX_TOKENS - 2);
    let vector = embedding(encoder, &tokens)?;
    let mut best = BTreeMap::<usize, (u64, &Row)>::new();
    for row in rows {
        if !eligible[row.doc] {
            continue;
        }
        let dot = row
            .vector
            .iter()
            .zip(&vector)
            .map(|(&a, &b)| f64::from(a) * f64::from(b))
            .sum::<f64>();
        let score = crate::retrieval::micros(dot.clamp(0., 1.));
        if score < minimum || best.get(&row.doc).is_some_and(|(prev, _)| *prev >= score) {
            continue;
        }
        best.insert(row.doc, (score, row));
    }
    Ok(best
        .into_iter()
        .map(|(doc, (cosine_micros, row))| {
            let body = &index.docs[doc].body;
            let breaks = |s: &str| s.bytes().filter(|&b| b == b'\n').count();
            let first = body.line + breaks(&body.text[..row.start]);
            let last = first + breaks(&body.text[row.start..row.end]);
            (
                doc,
                Support {
                    body_bytes: [row.start, row.end],
                    lines: [first, last],
                    cosine_micros,
                },
            )
        })
        .collect())
}
