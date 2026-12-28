//! Intersect a versioned editorial mapping with grants supplied by the publishing host.
//! Only the approved text ranges cross the writer boundary.

use {
    super::*,
    crate::{index::Index, okf::Concept, retrieval},
    time::OffsetDateTime,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Spec {
    pages: Vec<Mapping>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Mapping {
    id: String,
    locale: String,
    path: String,
    title: String,
    audience: String,
    question: String,
    owner: String,
    min_trust: Trust,
    #[serde(default)]
    exclude: Vec<String>,
    sections: Vec<Section>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Section {
    id: String,
    heading: String,
    owner: Owner,
    required: bool,
    #[serde(default)]
    sources: Vec<String>,
    #[serde(default)]
    required_facts: Vec<String>,
    instruction: Option<String>,
}

impl Mapping {
    fn valid(&self) -> bool {
        let safe_path = relative(&self.path)
            && self.path.chars().count() <= 255
            && self.title.chars().count() <= 255
            && self.path == self.path.to_lowercase()
            && self
                .path
                .chars()
                .all(|c| c.is_alphanumeric() || "/-".contains(c));
        let mut sections = BTreeSet::new();
        identifier(&self.id)
            && locale(&self.locale)
            && safe_path
            && [&self.audience, &self.title, &self.question, &self.owner]
                .into_iter()
                .all(|s| label(s))
            && self.exclude.iter().all(|s| label(s))
            && (1..=64).contains(&self.sections.len())
            && self
                .sections
                .iter()
                .any(|s| s.owner == Owner::Generated && s.required)
            && self.sections.iter().all(|s| {
                identifier(&s.id)
                    && sections.insert(&s.id)
                    && label(&s.heading)
                    && s.instruction.as_deref().is_none_or(label)
                    && s.sources.len() <= 64
                    && s.sources.iter().all(|id| qualified(id))
                    && s.sources.iter().collect::<BTreeSet<_>>().len() == s.sources.len()
                    && s.required_facts.iter().all(|f| label(f))
                    && match s.owner {
                        Owner::Editor => {
                            s.sources.is_empty()
                                && s.required_facts.is_empty()
                                && s.instruction.is_none()
                        }
                        Owner::Generated => !s.sources.is_empty(),
                    }
            })
    }
}

/// A host approval covers just one audience, locale, source hash and body range.
/// Values are reviewer-defined fact identifiers used only for conflict detection.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Grant {
    audience: String,
    locale: String,
    source: String,
    sha256: String,
    lines: Lines,
    #[serde(default)]
    facts: BTreeMap<String, String>,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct Permissions {
    grants: Vec<Grant>,
}

impl Permissions {
    fn parse(text: Option<&str>) -> Result<Self> {
        let Some(text) = text else {
            return Ok(Self::default());
        };
        let perms: Self = toml::from_str(text)
            .map_err(|_| Error::usage("Invalid publisher permissions TOML."))?;
        let mut seen = BTreeSet::new();
        for grant in &perms.grants {
            if !label(&grant.audience)
                || !locale(&grant.locale)
                || !qualified(&grant.source)
                || !hash(&grant.sha256)
                || !contains(grant.lines, grant.lines)
                || !seen.insert((&grant.audience, &grant.locale, &grant.source))
                || grant
                    .facts
                    .iter()
                    .any(|(name, v)| !label(name) || !label(v))
            {
                return Err(Error::usage(
                    "Use one valid grant per audience, locale and source.",
                ));
            }
        }
        Ok(perms)
    }
}

#[derive(Serialize)]
pub(super) struct Excerpt {
    pub id: String,
    pub file: String,
    pub sha256: String,
    pub lines: Lines,
    pub facts: Vec<String>,
    pub text: String,
}

#[derive(Serialize)]
pub(super) struct Brief {
    pub id: String,
    pub heading: String,
    pub owner: Owner,
    pub required: bool,
    pub required_facts: Vec<String>,
    instruction: Option<String>,
    pub sources: Vec<Excerpt>,
    pub omitted: Option<&'static str>,
}

#[derive(Serialize)]
pub(super) struct Page {
    pub id: String,
    pub locale: String,
    pub path: String,
    pub title: String,
    pub audience: String,
    pub question: String,
    pub owner: String,
    pub min_trust: Trust,
    pub exclude: Vec<String>,
    pub sections: Vec<Brief>,
    pub blockers: Vec<Value>,
    pub input_digest: String,
}

#[derive(Serialize)]
pub(crate) struct Plan {
    #[serde(skip)]
    pub(super) aliases: Vec<String>,
    schema: &'static str,
    pub snapshot_id: String,
    as_of: String,
    mapping_digest: String,
    permissions_digest: String,
    input_digest: String,
    pages: Vec<Page>,
}

impl Plan {
    pub(super) fn find(&self, key: &Key) -> Option<&Page> {
        self.pages
            .iter()
            .find(|p| p.id == key.id && p.locale == key.locale)
    }

    pub(super) fn ready(&self, key: &Key) -> Result<&Page> {
        self.find(key)
            .filter(|p| p.blockers.is_empty())
            .ok_or_else(|| {
                Error::new(
                    5,
                    "WIKI_BLOCKED",
                    "Resolve the page blockers with the owner before drafting.",
                )
            })
    }

    /// Filter after checking global destination collisions. A writer can receive one page only.
    pub fn report(mut self, key: Option<&Key>) -> Result<Value> {
        if let Some(key) = key {
            self.pages
                .retain(|p| p.id == key.id && p.locale == key.locale);
            if self.pages.is_empty() {
                return Err(Error::usage("Unknown page or locale."));
            }
        }
        Ok(json!(self))
    }
}

type Selection<T> = std::result::Result<T, &'static str>;

/// Return only the exact approved body lines. A grant cannot expose frontmatter.
fn excerpt(doc: &Concept, grant: &Grant) -> Selection<Excerpt> {
    let first = doc.body.line;
    let last = first + doc.body.text.matches('\n').count();
    if !contains([first, last], grant.lines) {
        return Err("invalid_range");
    }
    let text = doc
        .body
        .text
        .split('\n')
        .map(|s| s.strip_suffix('\r').unwrap_or(s))
        .skip(grant.lines[0] - first)
        .take(grant.lines[1] - grant.lines[0] + 1)
        .collect::<Vec<_>>()
        .join("\n");
    if text.trim().is_empty() {
        return Err("missing_text");
    }
    Ok(Excerpt {
        id: doc.id.clone(),
        file: doc.file.clone(),
        sha256: doc.hash.clone(),
        lines: grant.lines,
        facts: grant.facts.keys().cloned().collect(),
        text,
    })
}

/// Check every ID against both allowlists, including retired aliases and all prerequisites.
/// Ordinary outbound links never cause automatic inclusion.
fn select(
    index: &Index,
    req: &Resolved,
    s: &Section,
    allowed: &BTreeMap<&str, &Grant>,
    facts: &mut BTreeMap<String, String>,
) -> Selection<Vec<Excerpt>> {
    let mut present = BTreeSet::new();
    let mut approved = Vec::new();
    let mut remaining = MAX_BYTES;
    for id in &s.sources {
        if allowed.contains_key(id.as_str())
            && let Some(&i) = index.ids.get(id)
            && index.docs[i]
                .requires
                .iter()
                .any(|id| !s.sources.contains(id) || !allowed.contains_key(id.as_str()))
        {
            return Err("restricted_dependency");
        }
    }
    for id in &s.sources {
        let grant = allowed.get(id.as_str()).ok_or("restricted_source")?;
        let &i = index.ids.get(id).ok_or("missing_source")?;
        let d = &index.docs[i];
        if d.hash != grant.sha256 {
            return Err("changed_source");
        }
        if d.status == "deprecated" {
            let (target, chain) =
                retrieval::redirect(index, i).map_err(|_| "invalid_replacement")?;
            if !s.sources.contains(&index.docs[target].id)
                || chain.iter().any(|old| !s.sources.contains(old))
            {
                return Err("restricted_replacement");
            }
            continue;
        }
        if let Some(reason) = retrieval::exclusion(d, req) {
            return Err(reason);
        }
        retrieval::closure(index, i, req).map_err(|_| "blocked_dependency")?;
        for (fact, value) in &grant.facts {
            if facts
                .insert(fact.clone(), value.clone())
                .is_some_and(|old| old != *value)
            {
                return Err("conflicting_facts");
            }
            present.insert(fact);
        }
        let selected = excerpt(d, grant)?;
        remaining = remaining
            .checked_sub(selected.text.len())
            .ok_or("section_too_large")?;
        approved.push(selected);
    }
    if approved.is_empty() || s.required_facts.iter().any(|fact| !present.contains(fact)) {
        return Err("missing_fact");
    }
    Ok(approved)
}

fn page(
    index: &Index,
    at: OffsetDateTime,
    m: Mapping,
    perms: &Permissions,
    duplicate: bool,
) -> Result<Page> {
    let mut request = Request::new();
    request.task = Some("wiki".into());
    request.allow_stale = Some(false);
    request.allow_drafts = Some(false);
    request.min_trust = Some(m.min_trust.max(index.config.selection.min_trust));
    let req = request.resolve(&index.config, at, None)?;
    let allowed = perms
        .grants
        .iter()
        .filter(|g| g.audience == m.audience && g.locale == m.locale)
        .map(|g| (g.source.as_str(), g))
        .collect();
    let mut blockers = Vec::new();
    if duplicate {
        blockers.push(json!({"reason":"duplicate_destination"}));
    }
    let mut sections = Vec::new();
    let mut facts = BTreeMap::new();
    let mut remaining = MAX_BYTES;
    for section in m.sections {
        let (sources, omitted) = if section.owner == Owner::Editor {
            (vec![], None)
        } else {
            let mut next = facts.clone();
            match select(index, &req, &section, &allowed, &mut next) {
                Ok(sources) => {
                    facts = next;
                    (sources, None)
                }
                Err(reason) => {
                    if section.required
                        || matches!(
                            reason,
                            "conflicting_facts" | "restricted_dependency" | "blocked_dependency"
                        )
                    {
                        blockers.push(json!({"section":section.id,"reason":reason}));
                    }
                    (vec![], Some(reason))
                }
            }
        };
        for source in &sources {
            remaining = remaining
                .checked_sub(source.text.len())
                .ok_or_else(|| Error::limit("Approved page text exceeds 1 MiB."))?;
        }
        sections.push(Brief {
            id: section.id,
            heading: section.heading,
            owner: section.owner,
            required: section.required,
            required_facts: section.required_facts,
            instruction: section.instruction,
            sources,
            omitted,
        });
    }
    if !blockers.is_empty() {
        for section in &mut sections {
            section.sources.clear();
        }
    }
    Ok(Page {
        id: m.id,
        locale: m.locale,
        path: m.path,
        title: m.title,
        audience: m.audience,
        owner: m.owner,
        question: m.question,
        exclude: m.exclude,
        min_trust: req.policy.min_trust,
        sections,
        blockers,
        input_digest: String::new(),
    })
}

pub(crate) fn build(
    index: &Index,
    at: OffsetDateTime,
    spec: &str,
    permissions: Option<&str>,
) -> Result<Plan> {
    let spec_digest = sha256(spec);
    let grants_digest = sha256(permissions.unwrap_or_default());
    let mut spec: Spec =
        toml::from_str(spec).map_err(|_| Error::usage("Invalid wiki mapping TOML."))?;
    let perms = Permissions::parse(permissions)?;
    spec.pages
        .sort_by(|a, b| (&a.id, &a.locale).cmp(&(&b.id, &b.locale)));
    let mut destinations = BTreeMap::<_, usize>::new();
    let mut identities = BTreeSet::new();
    let destination = |m: &Mapping| (m.locale.to_lowercase(), m.path.to_lowercase());
    if !(1..=256).contains(&spec.pages.len()) {
        return Err(Error::usage("Map 1..256 wiki pages."));
    }
    for mapping in &spec.pages {
        if !mapping.valid() || !identities.insert((&mapping.id, &mapping.locale)) {
            return Err(Error::usage(
                "Use unique page and section IDs, safe destinations and a required generated section.",
            ));
        }
        *destinations.entry(destination(mapping)).or_default() += 1;
    }
    let mut pages = Vec::new();
    let mut remaining = 16 * MAX_BYTES;
    for mapping in spec.pages {
        let duplicate = destinations[&destination(&mapping)] > 1;
        let mut p = page(index, at, mapping, &perms, duplicate)?;
        let canonical = json_line(&p);
        remaining = remaining
            .checked_sub(canonical.len())
            .ok_or_else(|| Error::limit("The wiki brief exceeds 16 MiB."))?;
        p.input_digest = digest(&(
            &index.snapshot,
            &spec_digest,
            &grants_digest,
            sha256(canonical),
        ));
        pages.push(p);
    }
    let input_digest = digest(&pages.iter().map(|p| &p.input_digest).collect::<Vec<_>>());
    Ok(Plan {
        aliases: index
            .config
            .bundles
            .iter()
            .map(|b| b.alias.clone())
            .collect(),
        schema: "wiki-plan.v1",
        snapshot_id: index.snapshot.clone(),
        as_of: utc(at),
        mapping_digest: spec_digest,
        permissions_digest: grants_digest,
        input_digest,
        pages,
    })
}
