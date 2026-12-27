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
        ("wiki-live", live()),
        ("wiki-update", update()),
        (
            "wiki-baseline",
            schema(
                "wiki-baseline",
                "remote_id revision published",
                json!({
            "remote_id":string(),"revision":string(),"published":copy()}),
                true,
            ),
        ),
        (
            "wiki-render",
            schema(
                "wiki-render",
                "remote_id revision path locale html",
                json!({
            "remote_id":string(),"revision":string(),"path":string(),"locale":string(),"html":string()}),
                true,
            ),
        ),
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

fn copy() -> Value {
    let source = object(
        "id sha256 lines facts",
        json!({"id":id(),"sha256":pattern(HASH),"lines":lines(),"facts":array(string())}),
        true,
    );
    let mark = object(
        "id owner sha256 sources",
        json!({"id":pattern(ALIAS),"owner":owner(),"sha256":pattern(HASH),"sources":array(source)}),
        true,
    );
    object(
        "page path title audience owner input_digest markdown sha256 sections",
        json!({
            "page":key(),"path":string(),"title":string(),"audience":string(),"owner":string(),
            "input_digest":pattern(HASH),"markdown":string(),"sha256":pattern(HASH),"sections":array(mark)
        }),
        true,
    )
}

fn update() -> Value {
    let change = object(
        "section action",
        json!({"section":pattern(ALIAS),"action":choices("create replace unchanged preserve conflict")}),
        true,
    );
    let conflict = object(
        "section reason current draft",
        json!({"section":pattern(ALIAS),"reason":string(),"current":string(),"draft":string()}),
        true,
    );
    let presentation = object(
        "text links",
        json!({"text":string(),"links":array(string())}),
        true,
    );
    schema(
        "wiki-update",
        "page owner expected_revision remote_id operation changes conflicts reasons alert_owner candidate presentation",
        json!({"page":key(),"owner":nullable(string()),"expected_revision":nullable(string()),"remote_id":nullable(string()),
            "operation":choices("create patch skip review restrict"),"changes":array(change),"conflicts":array(conflict),
            "reasons":array(string()),"alert_owner":bool_schema(),"next_action":string(),"candidate":nullable(copy()),
            "presentation":nullable(presentation),"draft_digest":pattern(HASH)}),
        false,
    )
}

fn live() -> Value {
    let mut live = schema(
        "wiki-live",
        "state path locale",
        json!({"state":choices("present absent deleted"),
        "path":string(),"locale":string(),"remote_id":string(),"revision":string(),"title":string(),
        "markdown":string(),"sha256":pattern(HASH)}),
        true,
    );
    live["if"] = json!({"properties":{"state":{"const":"present"}}});
    live["then"] = json!({"required":labels("remote_id revision title markdown sha256")});
    live
}
