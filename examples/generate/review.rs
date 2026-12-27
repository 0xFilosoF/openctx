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

fn drift() -> Value {
    let anchor = object(
        "repository commit",
        json!({"repository":pattern(ALIAS),"commit":pattern("^(?:[0-9a-f]{40}|[0-9a-f]{64})$")}),
        true,
    );
    let finding = object(
        "id state reasons next_action protected owner evidence reviewed_code direct changed_paths since_review deleted lost_patterns references",
        json!({
            "id":id(),"state":choices("clean review_needed unknown invalid"),"reasons":array(string()),"next_action":string(),
            "protected":bool_schema(),"owner":nullable(string()),"evidence":nullable(source()),"reviewed_code":nullable(anchor),
            "direct":bool_schema(),"changed_paths":array(string()),"since_review":array(string()),"deleted":array(string()),
            "lost_patterns":array(string()),"references":array(id())
        }),
        true,
    );
    schema(
        "drift",
        "snapshot_id as_of code_base code_ref repository heads paths matched_policies unresolved findings warnings gate",
        json!({"snapshot_id":pattern(HASH),"as_of":time(),"code_base":code_ref(),"code_ref":code_ref(),"repository":pattern(ALIAS),
            "heads":{"type":"object","additionalProperties":code_ref()},"paths":array(string()),
            "matched_policies":{"type":"object","additionalProperties":array(string())},"unresolved":array(string()),
            "findings":array(finding),"warnings":warnings(),"gate":object("enforced passed blocking",
                json!({"enforced":bool_schema(),"passed":bool_schema(),"blocking":array(id())}),true)
        }),
        false,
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
        ("drift", drift()),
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
