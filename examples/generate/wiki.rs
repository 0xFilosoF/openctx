//! Editorial handoffs. Reader copy and provenance travel separately.
use super::*;

fn key() -> Value {
    object(
        "id locale",
        json!({"id":pattern(ALIAS),"locale":string()}),
        true,
    )
}
fn owner() -> Value {
    choices("generated editor")
}

fn plan() -> Value {
    let source = object(
        "id file sha256 lines facts text",
        json!({"id":id(),"file":string(),"sha256":pattern(HASH),
        "lines":lines(),"facts":array(string()),"text":string()}),
        true,
    );
    let section = object(
        "id heading owner required required_facts instruction sources omitted",
        json!({"id":pattern(ALIAS),"heading":string(),"owner":owner(),"required":bool_schema(),
            "required_facts":array(string()),"instruction":nullable(string()),"sources":array(source),"omitted":nullable(string())}),
        true,
    );
    let page = object(
        "id locale path title audience question owner min_trust exclude sections blockers input_digest",
        json!({"id":pattern(ALIAS),"locale":string(),"path":string(),"title":string(),"audience":string(),
            "question":string(),"owner":string(),"min_trust":trust(),"exclude":array(string()),"sections":array(section),
            "blockers":array(object("reason",json!({"section":pattern(ALIAS),"reason":string()}),true)),"input_digest":pattern(HASH)}),
        true,
    );
    schema(
        "wiki-plan",
        "snapshot_id as_of mapping_digest permissions_digest input_digest pages",
        json!({"snapshot_id":pattern(HASH),"as_of":time(),"mapping_digest":pattern(HASH),"permissions_digest":pattern(HASH),
            "input_digest":pattern(HASH),"pages":array(page)}),
        false,
    )
}

fn draft() -> Value {
    let claim = object(
        "section lines source sha256 source_lines facts",
        json!({"section":pattern(ALIAS),"lines":lines(),"source":id(),"sha256":pattern(HASH),
            "source_lines":lines(),"facts":array(string())}),
        true,
    );
    schema(
        "wiki-draft",
        "page input_digest snapshot_id sections claims",
        json!({"page":key(),"input_digest":pattern(HASH),
        "snapshot_id":pattern(HASH),"sections":array(object("id markdown",json!({"id":pattern(ALIAS),"markdown":string()}),true)),
        "claims":array(claim)}),
        true,
    )
}

pub(super) fn assets() -> Vec<(&'static str, Value)> {
    vec![
        ("wiki-plan", plan()),
        ("wiki-draft", draft()),
        (
            "wiki-validation",
            schema(
                "wiki-validation",
                "page input_digest draft_digest valid requires_human_review",
                json!({"page":key(),"input_digest":pattern(HASH),"draft_digest":pattern(HASH),
                "valid":{"const":true},"requires_human_review":{"const":true}}),
                false,
            ),
        ),
    ]
}
