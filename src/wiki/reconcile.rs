//! Three-way reconciliation over exact Markdown slices. Results are proposals only.
//! There is no network adapter or unconditional publication path in this module.

use {
    super::*,
    draft::Draft,
    plan::{Brief, Page, Plan},
    pulldown_cmark::{Event, Parser, Tag},
    std::ops::Range,
};

/// An explicit observation from the publisher. An empty lookup is distinct from a deletion.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Live {
    schema: String,
    state: String,
    path: String,
    locale: String,
    remote_id: Option<String>,
    revision: Option<String>,
    title: Option<String>,
    markdown: Option<String>,
    sha256: Option<String>,
}

impl Live {
    fn valid(&self) -> bool {
        self.schema == "wiki-live.v1"
            && relative(&self.path)
            && locale(&self.locale)
            && match self.state.as_str() {
                "present" => {
                    self.remote_id.as_deref().is_some_and(label)
                        && self.revision.as_deref().is_some_and(label)
                        && self.title.as_deref().is_some_and(label)
                        && self
                            .markdown
                            .as_ref()
                            .is_some_and(|s| self.sha256 == Some(sha256(s)))
                }
                "absent" => {
                    self.remote_id.is_none()
                        && self.revision.is_none()
                        && self.title.is_none()
                        && self.markdown.is_none()
                        && self.sha256.is_none()
                }
                "deleted" => self.markdown.is_none() && self.sha256.is_none(),
                _ => false,
            }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Source {
    id: String,
    sha256: String,
    lines: Lines,
    facts: Vec<String>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Mark {
    id: String,
    owner: Owner,
    sha256: String,
    sources: Vec<Source>,
}

/// This record is a candidate until the host checks the stored source and rendered page.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Copy {
    page: Key,
    path: String,
    title: String,
    audience: String,
    owner: String,
    input_digest: String,
    markdown: String,
    sha256: String,
    sections: Vec<Mark>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Baseline {
    schema: String,
    remote_id: String,
    revision: String,
    published: Copy,
}

impl Baseline {
    /// Recompute body digests and validate the marker layout before trusting the sidecar.
    fn ranges(&self) -> Option<Vec<Range<usize>>> {
        let copy = &self.published;
        if self.schema != "wiki-baseline.v1"
            || !label(&self.remote_id)
            || !label(&self.revision)
            || !hash(&copy.input_digest)
            || sha256(&copy.markdown) != copy.sha256
            || !(1..=64).contains(&copy.sections.len())
        {
            return None;
        }
        let ranges = boundaries(&copy.markdown, copy.sections.iter().map(|m| m.id.as_str()))?;
        for (m, range) in copy.sections.iter().zip(&ranges) {
            if m.sha256 != sha256(&copy.markdown[range.clone()])
                || !identifier(&m.id)
                || (m.owner == Owner::Editor) != m.sources.is_empty()
                || m.sources
                    .iter()
                    .any(|s| !qualified(&s.id) || !hash(&s.sha256) || !contains(s.lines, s.lines))
            {
                return None;
            }
        }
        Some(ranges)
    }

    /// Withdrawn sections, narrower permissions or a different audience invalidate a live copy.
    /// A newly approved revision of the same fact can replace its former wording.
    fn withdrawn(&self, page: &Page) -> bool {
        self.published.audience != page.audience
            || self.published.sections.iter().any(|old| {
                old.sources.iter().any(|source| {
                    !page
                        .sections
                        .iter()
                        .filter(|s| s.id == old.id)
                        .flat_map(|s| &s.sources)
                        .any(|s| {
                            s.id == source.id
                                && source.facts.iter().all(|fact| s.facts.contains(fact))
                                && (s.sha256 != source.sha256 || contains(s.lines, source.lines))
                        })
                })
            })
    }
}

/// Require a complete ordered sequence of top-level HTML comments. A marker inside a
/// code fence, an extra marker or a changed boundary makes ownership ambiguous.
fn boundaries<'a>(text: &str, ids: impl Iterator<Item = &'a str>) -> Option<Vec<Range<usize>>> {
    let markers: BTreeSet<_> = Parser::new(text)
        .into_offset_iter()
        .filter_map(|(event, span)| matches!(event, Event::Html(_)).then_some(span.start))
        .collect();
    let mut ids = ids.peekable();
    let mut offset = 0;
    let mut open = None;
    let mut ranges = Vec::new();
    for line in text.split_inclusive('\n') {
        let start = offset;
        offset += line.len();
        if !line.to_ascii_lowercase().contains("<!-- openctx") {
            continue;
        }
        if !markers.contains(&start) {
            return None;
        }
        let id = ids.peek()?;
        let line = line.trim_end_matches(['\r', '\n']);
        if let Some(from) = open.take() {
            if line != format!("<!-- openctx:end {id} -->") {
                return None;
            }
            ranges.push(from..start);
            ids.next();
        } else {
            if line != format!("<!-- openctx:start {id} -->") {
                return None;
            }
            open = Some(offset);
        }
    }
    (open.is_none() && ids.next().is_none()).then_some(ranges)
}

/// Collect an independent expectation for the publisher's rendered read-back.
fn presentation(markdown: &str) -> Value {
    let mut text = String::new();
    let mut links = Vec::new();
    for event in Parser::new(markdown) {
        match event {
            Event::Text(t) | Event::Code(t) => text.push_str(&t),
            Event::SoftBreak | Event::HardBreak | Event::Rule => text.push(' '),
            Event::Start(Tag::Link { dest_url, .. }) => links.push(dest_url.to_string()),
            Event::Start(Tag::Heading { .. } | Tag::Paragraph | Tag::Item | Tag::CodeBlock(_)) => {
                text.push(' ')
            }
            _ => {}
        }
    }
    json!({"text":text.split_whitespace().collect::<Vec<_>>().join(" "),"links":links})
}

/// Only approved generated content receives a new body. Editor text comes from the live slices.
fn body(section: &Brief, draft: &Draft) -> String {
    let mut result = format!("\n## {}\n\n", section.heading);
    if let Some(s) = draft.sections.iter().find(|s| s.id == section.id) {
        result.push_str(&s.markdown);
        result.push_str("\n\n");
    }
    result
}

fn candidate(page: &Page, sections: &[&Brief], markdown: String) -> Result<Copy> {
    if markdown.len() > MAX_BYTES {
        return Err(Error::limit("The proposed page exceeds 1 MiB."));
    }
    let ranges =
        boundaries(&markdown, sections.iter().map(|s| s.id.as_str())).ok_or_else(|| {
            Error::new(
                5,
                "WIKI_BOUNDARY",
                "Review ambiguous section boundaries before publishing.",
            )
        })?;
    let marks = sections
        .iter()
        .zip(ranges)
        .map(|(s, range)| Mark {
            id: s.id.clone(),
            owner: s.owner,
            sha256: sha256(&markdown[range]),
            sources: s
                .sources
                .iter()
                .map(|src| Source {
                    id: src.id.clone(),
                    sha256: src.sha256.clone(),
                    lines: src.lines,
                    facts: src.facts.clone(),
                })
                .collect(),
        })
        .collect();
    Ok(Copy {
        page: Key {
            id: page.id.clone(),
            locale: page.locale.clone(),
        },
        path: page.path.clone(),
        title: page.title.clone(),
        audience: page.audience.clone(),
        owner: page.owner.clone(),
        input_digest: page.input_digest.clone(),
        sha256: sha256(&markdown),
        markdown,
        sections: marks,
    })
}

#[derive(Default)]
struct Update {
    changes: Vec<Value>,
    conflicts: Vec<Value>,
    reasons: BTreeSet<&'static str>,
}

impl Update {
    fn merge(
        &mut self,
        old: &Copy,
        ranges: Vec<Range<usize>>,
        current: &str,
        sections: &[&Brief],
        draft: &Draft,
    ) -> Option<String> {
        let live = boundaries(current, sections.iter().map(|s| s.id.as_str()))?;
        let mut merged = String::new();
        let mut from = 0;
        for ((s, base), now) in sections.iter().zip(ranges).zip(live) {
            merged.push_str(&current[from..now.start]);
            from = now.end;
            let prior = &old.markdown[base];
            let today = &current[now];
            let mut action = "unchanged";
            let mut replacement = today.to_owned();
            if s.owner == Owner::Editor {
                if prior != today {
                    action = "preserve";
                }
            } else {
                let proposed = body(s, draft);
                if today != proposed {
                    if today == prior {
                        action = "replace";
                        replacement = proposed;
                    } else {
                        action = "conflict";
                        let why = if proposed == prior {
                            "edited_generated_section"
                        } else {
                            "both_changed"
                        };
                        self.reasons.insert(why);
                        self.conflicts.push(
                            json!({"section":s.id,"reason":why,"current":today,"draft":proposed}),
                        );
                    }
                }
            }
            self.changes.push(json!({"section":s.id,"action":action}));
            merged.push_str(&replacement);
        }
        merged.push_str(&current[from..]);
        Some(merged)
    }
}

/// Read the three host handoffs. Recheck publication rights before exposing any live text,
/// including alternatives in a conflict. An adapter may only propose a reviewed patch.
pub(crate) fn reconcile(
    plan: &Plan,
    draft: Draft,
    base: Option<&str>,
    current: &str,
    create: bool,
) -> Result<Value> {
    let live: Live =
        serde_json::from_str(current).map_err(|_| Error::usage("Invalid wiki-live.v1."))?;
    let baseline: Option<Baseline> = base
        .map(serde_json::from_str)
        .transpose()
        .map_err(|_| Error::usage("Invalid wiki-baseline.v1."))?;
    let page = plan.find(&draft.page);
    let owner = page
        .map(|p| &p.owner)
        .or_else(|| baseline.as_ref().map(|b| &b.published.owner));
    let mut report = json!({"schema":"wiki-update.v1","page":draft.page,"owner":owner,
        "expected_revision":live.revision,"remote_id":live.remote_id,"operation":"review",
        "changes":[],"conflicts":[],"reasons":[],"alert_owner":false,"candidate":null,"presentation":null});
    let stop = |why: &str, urgent: bool| -> Result<Value> {
        let mut result = report.clone();
        result["reasons"] = json!([why]);
        if urgent {
            result["operation"] = json!("restrict");
            result["alert_owner"] = json!(true);
            result["next_action"] = json!(
                "Restrict or retire the live page immediately. Recheck every published fact with the owner."
            );
        }
        Ok(result)
    };
    let Some(page) = page else {
        return stop("unknown_page", baseline.is_some());
    };
    if !page.blockers.is_empty() || baseline.as_ref().is_some_and(|b| b.withdrawn(page)) {
        return stop(
            "restricted_or_withdrawn",
            live.state == "present" || baseline.is_some(),
        );
    }
    if !live.valid() {
        return stop("invalid_live_record", false);
    }
    if page.locale != live.locale || page.path != live.path {
        return stop("relocate_page", false);
    }
    if draft.check(plan, page).is_err() {
        return stop("refresh_draft", false);
    }
    if !draft::reader_copy(&page.title, page, &plan.aliases)
        || page
            .sections
            .iter()
            .any(|s| !draft::reader_copy(&s.heading, page, &plan.aliases))
    {
        return stop("review_reader_copy", false);
    }
    let sections: Vec<_> = page
        .sections
        .iter()
        .filter(|s| s.omitted.is_none())
        .collect();
    let mut update = Update::default();
    let mut copy = None;
    let operation = if live.state == "deleted" || (live.state == "absent" && baseline.is_some()) {
        return stop("restore_page", false);
    } else if live.state == "absent" {
        if !create {
            return stop("explicit_create_required", false);
        }
        let mut markdown = String::new();
        for s in &sections {
            if !markdown.is_empty() {
                markdown.push('\n');
            }
            markdown.push_str(&format!(
                "<!-- openctx:start {} -->\n{}<!-- openctx:end {} -->\n",
                s.id,
                body(s, &draft),
                s.id
            ));
            update
                .changes
                .push(json!({"section":s.id,"action":"create"}));
        }
        copy = Some(candidate(page, &sections, markdown)?);
        "create"
    } else {
        if create {
            return stop("destination_occupied", false);
        }
        let Some(base) = baseline else {
            return stop("adopt_page", false);
        };
        let old = &base.published;
        if old.page != draft.page || live.remote_id.as_ref() != Some(&base.remote_id) {
            return stop("adopt_page", false);
        }
        if old.path != page.path {
            return stop("relocate_page", false);
        }
        let Some(ranges) = base.ranges() else {
            return stop("invalid_baseline", false);
        };
        if !old
            .sections
            .iter()
            .map(|s| (&s.id, s.owner))
            .eq(sections.iter().map(|s| (&s.id, s.owner)))
        {
            return stop("review_layout", false);
        }
        let title = live.title.as_ref().expect("present title");
        if title != &old.title && title != &page.title {
            return stop("review_title", false);
        }
        let current = live.markdown.as_deref().expect("present Markdown");
        let Some(merged) = update.merge(old, ranges, current, &sections, &draft) else {
            return stop("ambiguous_markers", false);
        };
        if !update.conflicts.is_empty() {
            "review"
        } else if merged == current && title == &page.title {
            "skip"
        } else {
            copy = Some(candidate(page, &sections, merged)?);
            "patch"
        }
    };
    report["operation"] = json!(operation);
    report["changes"] = json!(update.changes);
    report["conflicts"] = json!(update.conflicts);
    report["reasons"] = json!(update.reasons);
    if let Some(copy) = copy {
        report["presentation"] = presentation(&copy.markdown);
        report["candidate"] = json!(copy);
        report["draft_digest"] = json!(digest(&draft));
    }
    Ok(report)
}
