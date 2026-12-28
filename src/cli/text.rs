//! Human-readable views of the structured command reports.

use {
    crate::{domain::*, packet::render::safe},
    std::fmt::Write,
};

fn field(v: &Value) -> String {
    v.as_str().map_or_else(|| v.to_string(), str::to_owned)
}

fn collection(out: &mut String, v: &Value) {
    let report = &v["collection"];
    if let Some(state) = report["state"].as_str() {
        writeln!(out, "Local Git · {state}").unwrap();
        if state == "collected" {
            writeln!(
                out,
                "{} commits · {} candidates · shallow {} · truncated {}",
                report["commits"], report["candidates"], report["shallow"], report["truncated"]
            )
            .unwrap();
            if let Some(added) = report["added"].as_u64() {
                writeln!(out, "{added} new drafts · existing files kept").unwrap();
            }
            for entry in report["preserved"].as_array().into_iter().flatten() {
                writeln!(
                    out,
                    "  Preserved {} for {} · content differs, check revision",
                    field(&entry["id"]),
                    field(&entry["source"])
                )
                .unwrap();
            }
            for entry in report["selected"].as_array().into_iter().flatten() {
                writeln!(
                    out,
                    "  {}  {}",
                    field(&entry["id"]),
                    field(&entry["source"])
                )
                .unwrap();
            }
        }
    }
    if let Some(n) = v["drafts"].as_u64().filter(|n| *n > 0) {
        writeln!(out, "{n} drafts").unwrap();
    }
}

/// Choose a display layout by schema and sanitize terminal control characters.
pub(super) fn report(v: &Value) -> String {
    let mut out = String::new();
    let data = |key: &str| field(&v[key]);
    match v["schema"].as_str() {
        Some("version.v1") => {
            writeln!(
                out,
                "openctx {}\nOKF {} ({})\nRanking {} · wire v{} · features {}",
                data("version"),
                data("okf_version"),
                data("okf_commit"),
                data("ranking"),
                data("wire_version"),
                data("features")
            )
            .unwrap();
        }
        Some("setup.v1") => {
            let label = if v["planned"] == true {
                "Preview"
            } else if v["action"] == "remove" {
                "Disconnected"
            } else if v["state"] == "degraded" {
                "Degraded"
            } else if v["state"] == "missing" {
                "Missing"
            } else if v["eligible_rules"] == 0 && v["drafts"].as_u64().unwrap_or(0) > 0 {
                "Configured · drafts awaiting review"
            } else if v["eligible_rules"] == 0 {
                "Configured · no project rules yet"
            } else {
                "Local lookup verified"
            };
            writeln!(
                out,
                "{label} · {}\n{} eligible rules",
                data("workspace"),
                data("eligible_rules")
            )
            .unwrap();
            if v["action"] != "remove"
                && matches!(
                    v["executable_on_path"].as_str(),
                    Some("different" | "missing")
                )
            {
                writeln!(
                    out,
                    "openctx on PATH · {}. Check openctx version in the client environment.",
                    data("executable_on_path")
                )
                .unwrap();
            }
            if v["action"] == "status" {
                writeln!(out, "{}", data("clients")).unwrap();
            } else if v["action"] == "add" {
                writeln!(out, "{} · {}", data("agent"), data("capabilities")).unwrap();
            }
            if v["planned"] == true {
                for path in v["changes"].as_object().unwrap().keys() {
                    writeln!(out, "  {path}").unwrap();
                }
            }
            for path in v["preserved"].as_array().into_iter().flatten() {
                writeln!(out, "Preserved {}", field(path)).unwrap();
            }
            collection(&mut out, v);
            writeln!(out, "{}", data("next_action")).unwrap();
        }
        Some("init.v1" | "skill.v1") => {
            let status = if v["planned"] == true {
                "planned"
            } else if v["changed"] == true {
                "changed"
            } else {
                "unchanged"
            };
            writeln!(out, "{} · {status}", data("action")).unwrap();
            if let Some(n) = v["eligible_rules"].as_u64() {
                writeln!(out, "{n} eligible rules").unwrap();
            }
            collection(&mut out, v);
            if let Some(action) = v["next_action"].as_str() {
                writeln!(out, "{action}").unwrap();
            }
            for f in v["files"].as_array().into_iter().flatten() {
                writeln!(
                    out,
                    "{}  {}",
                    field(&f["path"]),
                    f["after"].as_str().unwrap_or("")
                )
                .unwrap()
            }
        }
        Some("index.v1") => {
            writeln!(
                out,
                "{} passages · {} bytes · snapshot {}\nProvider {}",
                data("passages"),
                data("bytes"),
                data("snapshot_id"),
                data("provider_fingerprint")
            )
            .unwrap();
        }
        Some("search.v1" | "search.v2") => {
            if let Some(route) = v.get("retrieval") {
                writeln!(out, "Retrieval {route}").unwrap();
            }
            writeln!(
                out,
                "{} · snapshot {}",
                data("outcome"),
                data("snapshot_id")
            )
            .unwrap();
            for m in v["matches"].as_array().into_iter().flatten() {
                writeln!(
                    out,
                    "{}  {}  {}  [{} · {} · {}]  {}",
                    field(&m["id"]),
                    field(&m["title"]),
                    m["score_micros"],
                    field(&m["status"]),
                    field(&m["trust"]),
                    field(&m["freshness"]),
                    m["reasons"]
                )
                .unwrap();
                for key in ["semantic", "explain", "redirects"] {
                    if let Some(detail) = m.get(key) {
                        writeln!(out, "  {key} {detail}").unwrap()
                    }
                }
            }
        }
        Some("check.v1") => {
            writeln!(
                out,
                "{} files · {} with path hints · {} · snapshot {}",
                data("files_checked"),
                data("path_mapped"),
                data("counts"),
                data("snapshot_id")
            )
            .unwrap();
            for d in v["findings"].as_array().into_iter().flatten() {
                writeln!(
                    out,
                    "{}:{}:{}  {} {}  {}",
                    field(&d["file"]),
                    d["line"],
                    d["column"],
                    field(&d["severity"]),
                    field(&d["code"]),
                    field(&d["message"])
                )
                .unwrap()
            }
            if let Some(impact) = v.get("impact") {
                out.push_str(&report(impact));
            }
        }
        Some("impact.v1") => {
            writeln!(out, "{}\n{}", data("scope"), data("paths")).unwrap();
            if !v["code_ref"].is_null() {
                writeln!(out, "{}..{}", data("code_base"), data("code_ref")).unwrap()
            }
            for key in ["direct", "indirect", "unresolved"] {
                for item in v[key].as_array().into_iter().flatten() {
                    writeln!(out, "{key}  {item}").unwrap()
                }
            }
        }
        Some("proposal.v1") => {
            writeln!(
                out,
                "Review · snapshot {} · commit {}",
                data("snapshot_id"),
                data("code_ref")
            )
            .unwrap();
            for item in v["proposals"].as_array().into_iter().flatten() {
                writeln!(
                    out,
                    "{}  {}  {}  {}",
                    field(&item["id"]),
                    field(&item["action"]),
                    field(&item["state"]),
                    field(&item["owner"])
                )
                .unwrap();
                for q in item["open_questions"].as_array().into_iter().flatten() {
                    writeln!(out, "  {}", field(q)).unwrap()
                }
            }
            for q in v["open_questions"].as_array().into_iter().flatten() {
                writeln!(out, "{}", field(q)).unwrap()
            }
        }
        Some("drift.v1") => {
            writeln!(
                out,
                "{}..{} · gate {}",
                data("code_base"),
                data("code_ref"),
                data("gate")
            )
            .unwrap();
            for item in v["findings"].as_array().into_iter().flatten() {
                writeln!(
                    out,
                    "{}  {}  {}  {}  {}",
                    field(&item["id"]),
                    field(&item["state"]),
                    field(&item["owner"]),
                    item["reasons"],
                    field(&item["next_action"])
                )
                .unwrap();
            }
        }
        Some("eval.v1") => writeln!(
            out,
            "Gate {}\n{}",
            data("gate"),
            serde_json::to_string_pretty(&v["metrics"]).unwrap()
        )
        .unwrap(),
        _ => out = json_line(v),
    }
    if matches!(
        v["schema"].as_str(),
        Some("search.v1" | "search.v2" | "impact.v1")
    ) {
        for w in v["warnings"].as_array().into_iter().flatten() {
            writeln!(
                out,
                "warning  {}  {}",
                field(&w["code"]),
                field(&w["message"])
            )
            .unwrap()
        }
    }
    safe(&out)
}
