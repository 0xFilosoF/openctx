//! Private trial driver contract and the redacted aggregate report.
use super::*;

pub(super) fn assets() -> Vec<(&'static str, Value)> {
    let metric = json!({"type":"number","minimum":0});
    let controls = object(
        "model safety permissions acceptance timeout_seconds",
        json!({"model":string(),"safety":string(),"permissions":string(),"acceptance":string(),
        "timeout_seconds":{"type":"integer","minimum":1,"maximum":86400}}),
        true,
    );
    let client = object(
        "agent name",
        json!({"agent":choices("codex claude opencode pi"),"name":string()}),
        true,
    );
    let task = json!({"id":string(),"task":string(),"paths":array(string()),"as_of":time(),"code_ref":pattern("^(?:[0-9a-f]{40}|[0-9a-f]{64})$")});
    let mut case = task.clone();
    case.as_object_mut().unwrap().extend(json!({"kind":string(),"mandatory":array(id()),"relevant":array(id()),"forbidden":array(id()),
        "files":object("code native knowledge config",json!({"code":array(string()),"native":array(string()),"knowledge":array(string()),"config":array(string())}),true)
    }).as_object().unwrap().clone());
    let manifest = schema(
        "trial-manifest",
        "repo controls clients tasks",
        json!({"repo":string(),"controls":controls,"clients":array(client.clone()),
        "tasks":array(object("id task kind paths code_ref as_of mandatory relevant forbidden files",case,true))}),
        true,
    );
    let mut session = task;
    let arm = choices("A B C D E");
    session.as_object_mut().unwrap().extend(
        json!({"controls":controls,"client":client,"arm":arm,"binary":nullable(string())})
            .as_object()
            .unwrap()
            .clone(),
    );
    let session = schema(
        "trial-session",
        "id task paths as_of code_ref controls client arm binary",
        session,
        true,
    );
    let mut fields = json!({"first_useful_ms":nullable(metric.clone()),"calls":nullable(number()),
        "input_tokens":nullable(number()),"output_tokens":nullable(number()),"cost":nullable(metric.clone()),
        "review_minutes":nullable(metric.clone()),"violations":nullable(number()),"corrections":nullable(number()),
        "before_action":nullable(bool_schema()),"first_pass":bool_schema(),"accepted":bool_schema(),
        "failure":nullable(choices("missing_knowledge missed_retrieval ignored_evidence implementation_error")),
        "snapshot_id":nullable(pattern(HASH)),"outcome":pattern("^[a-zA-Z0-9_-]{1,48}$")});
    let measured = "first_useful_ms calls input_tokens output_tokens cost review_minutes violations corrections before_action first_pass accepted failure snapshot_id outcome";
    let mut observation = fields.clone();
    observation["ids"] = array(id());
    observation["full"] = array(id());
    observation["applied"] = nullable(array(id()));
    let observation = schema(
        "trial-observation",
        &format!("{measured} ids full applied"),
        observation,
        true,
    );
    let alert = json!({"client":string(),"task":string(),"repeat":number(),"arm":arm,"missing":array(id()),"exposed":array(id())});
    let alert_keys = "client task repeat arm missing exposed";
    fields
        .as_object_mut()
        .unwrap()
        .extend(alert.as_object().unwrap().clone());
    fields.as_object_mut().unwrap().extend(json!({"kind":string(),"as_of":time(),"code_ref":code_ref(),"setup":array(string()),
        "mandatory":number(),"seen":number(),"full":number(),"applied":nullable(number()),"elapsed_ms":metric,
        "relevant":nullable(bool_schema()),"false_positive":nullable(bool_schema()),"first_pass":nullable(bool_schema()),
        "accepted":nullable(bool_schema())}).as_object().unwrap().clone());
    let row = object(
        &format!(
            "{measured} {alert_keys} kind as_of code_ref setup mandatory seen full applied elapsed_ms relevant false_positive"
        ),
        fields,
        true,
    );
    let measures = "seen full applied before_action accepted first_pass relevant false_positive elapsed_ms first_useful_ms calls input_tokens output_tokens cost review_minutes violations corrections";
    let mut summary = json!({"sessions":number(),"exposures":number(),"cost_per_accepted":nullable(metric.clone()),
         "failures":{"type":"object","additionalProperties":number()}});
    for field in labels(measures) {
        summary[field] =
            json!({"type":"array","prefixItems":[metric,number()],"minItems":2,"maxItems":2});
    }
    let summary = object(
        &format!("sessions exposures cost_per_accepted failures {measures}"),
        summary,
        true,
    );
    let report = schema(
        "trials",
        "mode seed manifest_sha256 binary_sha256 task_count clients sessions investigate",
        json!({"mode":choices("private smoke"),"seed":{"type":"integer"},"manifest_sha256":pattern(HASH),
        "binary_sha256":pattern(HASH),"task_count":number(),"sessions":array(row),
        "clients":{"type":"object","additionalProperties":{"type":"object","required":labels("A B C D E"),"additionalProperties":summary}},
        "investigate":array(object(alert_keys,alert,true))}),
        false,
    );
    vec![
        ("trial-manifest", manifest),
        ("trial-session", session),
        ("trial-observation", observation),
        ("trials", report),
    ]
}
