//! Knowledge review handoffs and their versioned evidence input.
use super::*;

fn source() -> Value {
    object(
        "file sha256 lines sources",
        json!({
            "file":string(),"sha256":pattern(HASH),"lines":nullable(lines()),
            "sources":array(object("resource",json!({"resource":string(),"id":string()}),false))
        }),
        true,
    )
}

fn action() -> Value {
    choices("create amend retire no_change")
}

fn decisions() -> Value {
    let citation = object(
        "kind path lines label",
        json!({"kind":choices("test diff adr benchmark decision"),
        "path":string(),"lines":lines(),"label":string()}),
        true,
    );
    let citations = json!({"type":"array","minItems":1,"items":citation});
    let contrary = object(
        "citation disposition reason",
        json!({"citation":citation,"disposition":choices("rejected unresolved"),"reason":string()}),
        true,
    );
    let review = object(
        "action reason citations",
        json!({"action":action(),"reason":string(),"citations":citations}),
        true,
    );
    object(
        "id action claim citations",
        json!({"id":id(),"action":action(),"claim":string(),
        "owner":nullable(string()),"citations":citations,"contrary":array(contrary),
        "replacement":nullable(id()),"review":nullable(review)}),
        true,
    )
}

pub(super) fn assets() -> Vec<(&'static str, Value)> {
    let proposal = object(
        "id action state owner source evidence open_questions direct references",
        json!({"id":id(),"action":action(),"state":choices("needs_evidence conflict for_review"),
        "owner":nullable(string()),"source":nullable(source()),"evidence":nullable(decisions()),
        "open_questions":array(string()),"direct":bool_schema(),"references":array(id())}),
        true,
    );
    vec![
        (
            "proposal-evidence",
            schema(
                "proposal-evidence",
                "snapshot_id code_ref paths decisions",
                json!({
                    "snapshot_id":pattern(HASH),"code_ref":code_ref(),"paths":array(string()),"decisions":array(decisions())
                }),
                true,
            ),
        ),
        (
            "proposal",
            schema(
                "proposal",
                "snapshot_id as_of code_ref code_base paths affected proposals open_questions unresolved warnings",
                json!({"snapshot_id":pattern(HASH),"as_of":time(),"code_ref":code_ref(),"code_base":code_ref(),"paths":array(string()),
            "affected":array(id()),"proposals":array(proposal),"open_questions":array(string()),"unresolved":array(string()),"warnings":warnings()}),
                false,
            ),
        ),
    ]
}
