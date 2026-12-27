//! Derive explicitly selected modes from the v1 contracts, preserving legacy defaults.

use super::*;

pub(super) fn index() -> Value {
    let details = object(
        "name revision model_sha256 tokenizer_sha256 runtime_sha256 runtime tokenizer dimensions preprocessing max_tokens index_version max_passages threshold_revision minimum_micros",
        json!({"name":string(),"revision":pattern("^[0-9a-f]{40}$"),
            "model_sha256":pattern(HASH),"tokenizer_sha256":pattern(HASH),"runtime_sha256":pattern(HASH),
            "runtime":string(),"tokenizer":string(),"dimensions":{"const":384},"preprocessing":string(),
            "max_tokens":{"const":256},"index_version":{"const":1},"max_passages":{"const":8192},
            "threshold_revision":string(),"minimum_micros":micros()}),
        true,
    );
    schema(
        "index",
        "snapshot_id provider_fingerprint profile passages bytes",
        json!({"snapshot_id":pattern(HASH),"provider_fingerprint":pattern(HASH),"profile":details,
            "passages":{"type":"integer","minimum":0,"maximum":8192},"bytes":number()}),
        false,
    )
}

fn micros() -> Value {
    json!({"type":"integer","minimum":0,"maximum":1000000})
}

fn route() -> Value {
    let lexical = object(
        "mode route",
        json!({"mode":choices("lexical semantic fallback"),"route":{"const":"lexical"}}),
        true,
    );
    let semantic = object(
        "mode route provider_fingerprint threshold_revision",
        json!({"mode":choices("semantic fallback"),"route":{"const":"semantic"},
            "provider_fingerprint":pattern(HASH),"threshold_revision":string()}),
        true,
    );
    let degraded = object(
        "mode route degraded_reason",
        json!({"mode":{"const":"fallback"},"route":{"const":"lexical"},"degraded_reason":
        choices("feature_disabled unsupported_platform cache_unavailable index_missing index_invalid index_stale assets_invalid runtime_unavailable inference_failed invalid_vector provider_unavailable")}),
        true,
    );
    json!({"oneOf":[lexical,semantic,degraded]})
}

pub(super) fn upgrade(name: &str, v1: &Value) -> Option<Value> {
    let mut doc = v1.clone();
    let properties = &mut doc["properties"];
    match name {
        "request" => properties["retrieval"] = choices("lexical semantic fallback"),
        "packet" | "search" => {
            properties["retrieval"] = route();
            let list = if name == "packet" { "items" } else { "matches" };
            let item = &mut properties[list]["items"]["properties"];
            item["reasons"] = array(choices(
                "required lexical exact path role trust graph semantic",
            ));
            item["semantic"] = object(
                "body_bytes lines cosine_micros",
                json!({
                    "body_bytes":{"type":"array","minItems":2,"maxItems":2,"items":number()},
                    "lines":lines(),"cosine_micros":micros()
                }),
                true,
            );
        }
        _ => return None,
    }
    properties["schema"] = json!({"const":format!("{name}.v2")});
    doc["required"]
        .as_array_mut()
        .unwrap()
        .push(json!("retrieval"));
    Some(doc)
}
