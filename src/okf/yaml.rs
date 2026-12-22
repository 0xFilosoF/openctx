//! Build a small arena first. Anchors reference completed nodes only. Count
//! expanded nodes, aliases and scalar bytes before copying their contents.
use {
    crate::domain::*,
    saphyr_parser::{Event, Marker, Parser, ScalarStyle, Tag},
    std::collections::BTreeMap,
};

/// Parsed frontmatter and a borrowed Markdown body with its first source line.
pub(super) struct Document<'a> {
    pub front: Option<Value>,
    pub body: &'a str,
    pub line: usize,
    pub bom: bool,
}

fn end_line(s: &str) -> &str {
    s.strip_suffix("\r\n")
        .or_else(|| s.strip_suffix('\n'))
        .unwrap_or(s)
}

/// Split optional frontmatter at exact delimiter lines and account for a leading BOM.
/// The outer result aborts on resource limits. The inner result carries a recoverable
/// syntax finding so a check can continue with the remaining files.
pub(super) fn document<'a>(
    raw: &'a str,
    file: &str,
    limit: usize,
) -> Result<std::result::Result<Document<'a>, Diagnostic>> {
    let text = raw.strip_prefix('\u{feff}').unwrap_or(raw);
    let bom = text.len() != raw.len();
    let mut lines = text.split_inclusive('\n');
    let first = lines.next().unwrap_or("");
    if end_line(first) != "---" {
        return Ok(Ok(Document {
            front: None,
            body: text,
            line: 1,
            bom,
        }));
    }
    let mut offset = first.len();
    for (i, line) in lines.enumerate() {
        if end_line(line) == "---" {
            let yaml = &text[first.len()..offset];
            let front = match parse(yaml) {
                Ok(v) => v,
                Err(Failure::Limit) => {
                    return Err(Error::limit(format!(
                        "{file} exceeds YAML expansion, event or depth limits."
                    )));
                }
                Err(Failure::Syntax(pos, reason)) => {
                    let mut d = Diagnostic::new(
                        file,
                        pos.line().max(1) + 1,
                        "BAD_FRONTMATTER",
                        "conformance",
                        reason,
                    );
                    d.column = pos.col() + 1;
                    return Ok(Err(d));
                }
            };
            return Ok(Ok(Document {
                front: Some(front),
                body: &text[offset + line.len()..],
                line: i + 3,
                bom,
            }));
        }
        offset += line.len();
        if offset - first.len() > limit {
            return Err(Error::limit(format!(
                "{file} exceeds max_frontmatter_bytes."
            )));
        }
    }
    Ok(Err(Diagnostic::new(
        file,
        1,
        "BAD_FRONTMATTER",
        "conformance",
        "Close the YAML mapping with an exact --- line.",
    )))
}

/// Keep syntax locations separate from resource exhaustion during YAML decoding.
#[derive(Debug)]
enum Failure {
    Syntax(Marker, &'static str),
    Limit,
}

/// Parsing result before converting a failure into a file diagnostic or fatal limit error.
type Parsed<T> = std::result::Result<T, Failure>;

/// Resolve scalar values according to their YAML style and explicit tag.
fn scalar(s: &str, style: ScalarStyle, tag: Option<&Tag>) -> Value {
    let explicit = tag
        .filter(|t| t.is_yaml_core_schema())
        .map(|t| t.suffix.as_str());
    if explicit == Some("str")
        || (explicit.is_none() && (style != ScalarStyle::Plain || tag.is_some()))
    {
        return Value::String(s.into());
    }
    match s {
        "" | "~" | "null" | "Null" | "NULL" => return Value::Null,
        "true" | "True" | "TRUE" => return true.into(),
        "false" | "False" | "FALSE" => return false.into(),
        _ => {}
    }
    if let Some(i) = s
        .strip_prefix("0x")
        .and_then(|v| u64::from_str_radix(v, 16).ok())
        .or_else(|| {
            s.strip_prefix("0o")
                .and_then(|v| u64::from_str_radix(v, 8).ok())
        })
    {
        return i.into();
    }
    if let Ok(i) = s.parse::<i64>() {
        return i.into();
    }
    if let Ok(i) = s.parse::<u64>() {
        return i.into();
    }
    if s.bytes()
        .all(|c| c.is_ascii_digit() || matches!(c, b'.' | b'e' | b'E' | b'+' | b'-'))
        && let Ok(n) = s.parse::<f64>()
        && n.is_finite()
    {
        return n.into();
    }
    Value::String(s.into())
}

/// One stored YAML value or a reference to a previously completed node.
enum Node {
    Scalar(Value),
    Alias(usize),
    List(Vec<usize>),
    Map(Vec<(usize, usize)>),
}

/// Nodes and anchor references for one frontmatter mapping.
#[derive(Default)]
struct Arena {
    nodes: Vec<(Node, Marker)>,
    anchors: BTreeMap<usize, usize>,
}

/// Lookahead over parser events paired with their source locations.
type Tokens<'a> = std::iter::Peekable<std::vec::IntoIter<(Event<'a>, Marker)>>;
impl Arena {
    /// Consume a node from the event stream and return its arena position.
    fn read(&mut self, events: &mut Tokens<'_>, depth: usize) -> Parsed<usize> {
        let (event, at) = events.next().ok_or(Failure::Syntax(
            Marker::default(),
            "Incomplete frontmatter.",
        ))?;
        let (node, anchor) = match event {
            Event::Scalar(s, style, a, tag) => (Node::Scalar(scalar(&s, style, tag.as_deref())), a),
            Event::Alias(id) => {
                let &n = self
                    .anchors
                    .get(&id)
                    .ok_or(Failure::Syntax(at, "Unknown or cyclic YAML alias."))?;
                (Node::Alias(n), 0)
            }
            Event::SequenceStart(a, _) => {
                if depth >= 32 {
                    return Err(Failure::Limit);
                }
                let mut values = Vec::new();
                while !matches!(events.peek(), Some((Event::SequenceEnd, _))) {
                    values.push(self.read(events, depth + 1)?);
                }
                events.next();
                (Node::List(values), a)
            }
            Event::MappingStart(a, _) => {
                if depth >= 32 {
                    return Err(Failure::Limit);
                }
                let mut pairs = Vec::new();
                while !matches!(events.peek(), Some((Event::MappingEnd, _))) {
                    pairs.push((self.read(events, depth + 1)?, self.read(events, depth + 1)?));
                }
                events.next();
                (Node::Map(pairs), a)
            }
            _ => return Err(Failure::Syntax(at, "Expected a single YAML mapping.")),
        };
        let idx = self.nodes.len();
        self.nodes.push((node, at));
        if anchor != 0 {
            self.anchors.insert(anchor, idx);
        }
        Ok(idx)
    }

    /// Materialize a node as JSON, charging each alias expansion against the shared cost.
    fn expand(&self, n: usize, depth: usize, cost: &mut Cost) -> Parsed<Value> {
        cost.nodes += 1;
        if cost.nodes > 20_000 || depth > 32 {
            return Err(Failure::Limit);
        }
        match &self.nodes[n].0 {
            Node::Scalar(value) => {
                cost.bytes += value.as_str().map_or(0, str::len);
                if cost.bytes > MAX_BYTES {
                    return Err(Failure::Limit);
                }
                Ok(value.clone())
            }
            Node::Alias(target) => {
                cost.aliases += 1;
                if cost.aliases > 1000 {
                    return Err(Failure::Limit);
                }
                self.expand(*target, depth, cost)
            }
            Node::List(items) => items
                .iter()
                .map(|&i| self.expand(i, depth + 1, cost))
                .collect::<Parsed<Vec<_>>>()
                .map(Value::Array),
            Node::Map(pairs) => {
                let mut object = serde_json::Map::new();
                for &(k, v) in pairs {
                    let key = match self.expand(k, depth + 1, cost)? {
                        Value::String(s) => s,
                        other => {
                            let key = other.to_string();
                            cost.bytes += key.len();
                            if cost.bytes > MAX_BYTES {
                                return Err(Failure::Limit);
                            }
                            key
                        }
                    };
                    if object.contains_key(&key) {
                        return Err(Failure::Syntax(self.nodes[k].1, "Duplicate YAML key."));
                    }
                    object.insert(key, self.expand(v, depth + 1, cost)?);
                }
                Ok(Value::Object(object))
            }
        }
    }
}

/// Cumulative expansion counters for the entire document, including repeated aliases.
#[derive(Default)]
struct Cost {
    nodes: usize,
    aliases: usize,
    bytes: usize,
}

/// Accept a single bounded YAML document with a mapping at its root.
fn parse(yaml: &str) -> Parsed<Value> {
    let mut tokens = Vec::new();
    let mut started = false;
    for (i, event) in Parser::new_from_str(yaml).enumerate() {
        if i >= 10_000 {
            return Err(Failure::Limit);
        }
        let (event, span) = event.map_err(|e| {
            Failure::Syntax(
                *e.marker(),
                "Invalid YAML syntax. Check indentation, delimiters and anchors.",
            )
        })?;
        if matches!(event, Event::DocumentStart(_)) {
            if started {
                return Err(Failure::Syntax(
                    span.start,
                    "Only one YAML document is allowed.",
                ));
            }
            started = true;
        }
        if !matches!(
            event,
            Event::StreamStart | Event::StreamEnd | Event::DocumentStart(_) | Event::DocumentEnd
        ) {
            tokens.push((event, span.start));
        }
    }
    let mut events = tokens.into_iter().peekable();
    let mut arena = Arena::default();
    let root = arena.read(&mut events, 0)?;
    if events.next().is_some() || !matches!(arena.nodes[root].0, Node::Map(..)) {
        return Err(Failure::Syntax(
            arena.nodes[root].1,
            "Frontmatter must contain one YAML mapping.",
        ));
    }
    arena.expand(root, 0, &mut Cost::default())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn core() {
        let value=parse("type: yes\nx: [true, off, 0x10, 0o12, 012, null, 2.5, '2', 2025-01-03, !!str 45]\na: &foo [1]\nb: *foo").unwrap();
        assert_eq!(
            value,
            json!({"type":"yes","x":[true,"off",16,10,12,null,2.5,"2","2025-01-03","45"],"a":[1],"b":[1]})
        );
        for s in [
            "",
            "a: 1\na: 2",
            "a: &a [*a]",
            "[hello]",
            "type: {a: 2, a: 2}",
        ] {
            assert!(parse(s).is_err(), "{s}")
        }
    }
    #[test]
    fn expansion() {
        let yaml = "a: &a [1,2,3,4,5]\nb: &b [*a,*a,*a,*a,*a]\nc: &c [*b,*b,*b,*b,*b]\nd: &d [*c,*c,*c,*c,*c]\ne: &e [*d,*d,*d,*d,*d]\nf: [*e,*e]";
        assert!(matches!(parse(yaml), Err(Failure::Limit)));
        assert!(matches!(
            parse(&format!("a: {}{}", "[".repeat(32), "]".repeat(32))),
            Err(Failure::Limit)
        ));
    }
}
