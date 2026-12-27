//! Keep citations in a separate claim map and validate each one against the live brief.

use {
    super::*,
    plan::{Page, Plan},
    pulldown_cmark::{Event, Parser, Tag},
};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Section {
    pub id: String,
    pub markdown: String,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Claim {
    section: String,
    lines: Lines,
    source: String,
    sha256: String,
    source_lines: Lines,
    facts: Vec<String>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Draft {
    schema: String,
    pub page: Key,
    pub input_digest: String,
    snapshot_id: String,
    pub(super) sections: Vec<Section>,
    claims: Vec<Claim>,
}

fn invalid() -> Error {
    Error::new(
        5,
        "INVALID_WIKI_DRAFT",
        "Check section coverage, reader copy, required facts and authorized claim ranges.",
    )
}

/// This is a conservative structural check. The owner reviews meaning and all exclusions.
pub(super) fn reader_copy(text: &str, page: &Page, aliases: &[String]) -> bool {
    let lower = text.to_lowercase();
    if text.trim().is_empty()
        || text
            .chars()
            .any(|c| c.is_control() && !matches!(c, '\n' | '\t'))
        || [
            "<!--",
            "-->",
            "x-openctx-",
            "score_micros",
            "snapshot_id",
            "packet.v",
            "wiki-draft.v",
            "\x60\x60\x60yaml",
            "\x60\x60\x60yml",
        ]
        .iter()
        .any(|s| lower.contains(s))
        || text.lines().any(|line| line.trim() == "---")
        || aliases
            .iter()
            .any(|alias| lower.contains(&format!("{alias}:")))
        || page
            .exclude
            .iter()
            .any(|s| lower.contains(&s.to_lowercase()))
    {
        return false;
    }
    Parser::new(text).all(|event| match event {
        Event::Html(_) | Event::InlineHtml(_) | Event::Start(Tag::Image { .. }) => false,
        Event::Start(Tag::Link { dest_url, .. }) => {
            dest_url.starts_with("https://")
                || dest_url.starts_with('#')
                || (dest_url.starts_with('/')
                    && !dest_url.starts_with("//")
                    && !dest_url.contains('\\'))
        }
        _ => true,
    })
}

impl Draft {
    pub fn parse(text: &str) -> Result<Self> {
        let d: Self = serde_json::from_str(text).map_err(|_| invalid())?;
        if d.schema != "wiki-draft.v1" || !identifier(&d.page.id) || !locale(&d.page.locale) {
            return Err(invalid());
        }
        Ok(d)
    }

    /// Require exactly the authorized generated sections. Every nonblank line needs
    /// a source citation and every required fact needs an approved supporting claim.
    pub(super) fn check(&self, plan: &Plan, page: &Page) -> Result<()> {
        if self.snapshot_id != plan.snapshot_id || self.input_digest != page.input_digest {
            return Err(Error::new(
                6,
                "STALE_WIKI_DRAFT",
                "Rebuild the documentation brief at the current snapshot and permissions.",
            ));
        }
        let expected: BTreeMap<_, _> = page
            .sections
            .iter()
            .filter(|s| s.owner == Owner::Generated && s.omitted.is_none())
            .map(|s| (&s.id, s))
            .collect();
        let actual: BTreeSet<_> = self.sections.iter().map(|s| &s.id).collect();
        if self.sections.len() != expected.len()
            || !actual.iter().copied().eq(expected.keys().copied())
            || self
                .claims
                .iter()
                .any(|c| !expected.contains_key(&c.section))
        {
            return Err(invalid());
        }
        for s in &self.sections {
            let brief = expected[&s.id];
            if !reader_copy(&s.markdown, page, &plan.aliases) {
                return Err(invalid());
            }
            let lines = s.markdown.split('\n').collect::<Vec<_>>();
            let mut covered = vec![false; lines.len()];
            let mut facts = BTreeSet::<&String>::new();
            for c in self.claims.iter().filter(|c| c.section == s.id) {
                let source = brief
                    .sources
                    .iter()
                    .find(|src| src.id == c.source)
                    .ok_or_else(invalid)?;
                if source.sha256 != c.sha256
                    || !contains(source.lines, c.source_lines)
                    || !contains([1, lines.len()], c.lines)
                    || c.facts.iter().any(|f| !source.facts.contains(f))
                    || (!c.facts.is_empty() && c.source_lines != source.lines)
                {
                    return Err(invalid());
                }
                if lines[c.lines[0] - 1..c.lines[1]]
                    .iter()
                    .all(|l| l.trim().is_empty())
                {
                    return Err(invalid());
                }
                covered[c.lines[0] - 1..c.lines[1]].fill(true);
                facts.extend(&c.facts);
            }
            if lines
                .iter()
                .zip(covered)
                .any(|(l, yes)| !yes && !l.trim().is_empty())
                || brief.required_facts.iter().any(|f| !facts.contains(f))
            {
                return Err(invalid());
            }
        }
        Ok(())
    }

    pub fn validate(&self, plan: &Plan) -> Result<Value> {
        let page = plan.ready(&self.page)?;
        self.check(plan, page)?;
        Ok(
            json!({"schema":"wiki-validation.v1","page":self.page,"input_digest":self.input_digest,
            "draft_digest":digest(self),"valid":true,"requires_human_review":true}),
        )
    }
}

/// A deterministic writer that quotes exact approved ranges in editorial order.
pub(crate) fn quote(plan: &Plan, key: Key) -> Result<Value> {
    let page = plan.ready(&key)?;
    let mut sections = Vec::new();
    let mut claims = Vec::new();
    for brief in page
        .sections
        .iter()
        .filter(|s| s.owner == Owner::Generated && s.omitted.is_none())
    {
        let mut markdown = String::new();
        let mut start = 1;
        for src in &brief.sources {
            if !markdown.is_empty() {
                markdown.push_str("\n\n");
            }
            markdown.push_str(&src.text.replace("\r\n", "\n"));
            let end = start + src.text.matches('\n').count();
            claims.push(Claim {
                section: brief.id.clone(),
                lines: [start, end],
                source: src.id.clone(),
                source_lines: src.lines,
                sha256: src.sha256.clone(),
                facts: src.facts.clone(),
            });
            start = end + 2;
        }
        sections.push(Section {
            id: brief.id.clone(),
            markdown,
        });
    }
    let draft = Draft {
        schema: "wiki-draft.v1".into(),
        page: key,
        input_digest: page.input_digest.clone(),
        snapshot_id: plan.snapshot_id.clone(),
        sections,
        claims,
    };
    draft.check(plan, page)?;
    if json_line(&draft).len() > MAX_BYTES {
        return Err(Error::limit("The wiki draft exceeds 1 MiB."));
    }
    Ok(json!(draft))
}
