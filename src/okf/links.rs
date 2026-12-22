//! Resolve references against captured bundle entries without accessing the network or disk.

use {percent_encoding::percent_decode_str, std::collections::BTreeSet};

/// A local entry, an unresolved path or a reference outside local lookup.
pub(super) enum Target {
    External,
    Missing,
    Local(String),
}

/// Recognize a scheme or network-path reference before resolving local components.
fn external(s: &str) -> bool {
    s.starts_with("//")
        || s.split_once(':').is_some_and(|(scheme, _)| {
            scheme
                .as_bytes()
                .first()
                .is_some_and(u8::is_ascii_alphabetic)
                && scheme
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"+.-".contains(&b))
        })
}

/// Validate every percent escape before passing a segment to the UTF-8 decoder.
fn decode(part: &str) -> Option<&str> {
    if part.is_empty() {
        return None;
    }
    for (i, b) in part.bytes().enumerate() {
        if b == b'%'
            && !part
                .as_bytes()
                .get(i + 1..i + 3)
                .is_some_and(|pair| pair.iter().all(u8::is_ascii_hexdigit))
        {
            return None;
        }
    }
    Some(part)
}

/// Normalize one segment at a time, rejecting decoded separators and traversal above the root.
fn local(from: &str, raw: &str) -> Option<String> {
    let mut parts: Vec<String> = if raw.starts_with('/') {
        Vec::new()
    } else {
        from.rsplit_once('/')
            .map_or_else(Vec::new, |(p, _)| p.split('/').map(str::to_owned).collect())
    };
    for part in raw
        .strip_prefix('/')
        .unwrap_or(raw)
        .trim_end_matches('/')
        .split('/')
    {
        let decoded = percent_decode_str(decode(part)?).decode_utf8().ok()?;
        if decoded.contains(['/', '\\']) || decoded.chars().any(char::is_control) {
            return None;
        }
        match decoded.as_ref() {
            "." => {}
            ".." => {
                parts.pop()?;
            }
            _ => parts.push(decoded.into_owned()),
        }
    }
    Some(parts.join("/"))
}

/// Resolve a path within one alias. For legacy fields, `fallback` permits a second
/// lookup from the bundle root when the document-relative target is absent.
pub(super) fn resolve(
    entries: &BTreeSet<(String, String)>,
    alias: &str,
    from: &str,
    raw: &str,
    fallback: bool,
) -> Target {
    if external(raw) {
        return Target::External;
    }
    let path = raw.split('#').next().unwrap_or("");
    if path.is_empty() || path == "/" {
        return Target::External;
    }
    let Some(mut target) = local(from, path) else {
        return Target::Missing;
    };
    let contains = |s: &str| s.is_empty() || entries.contains(&(alias.to_owned(), s.to_owned()));
    if !contains(&target) {
        if fallback
            && !path.starts_with('/')
            && let Some(root) = local("", path)
            && contains(&root)
        {
            target = root;
        } else {
            return Target::Missing;
        }
    }
    Target::Local(target)
}

/// Keep citations useful without forwarding authentication material.
pub(crate) fn sanitize(resource: &str) -> String {
    let resource = resource.split(['?', '#']).next().unwrap_or("");
    if resource.contains('@') || resource.chars().any(char::is_control) {
        return "[redacted]".into();
    }
    resource.into()
}

#[cfg(test)]
mod tests {
    use {super::*, proptest::prelude::*};
    proptest! {
        #[test]
        fn resolution_never_escapes(raw in ".{0,180}"){
            if let Some(path)=local("folder/file.md",&raw){
                prop_assert!(!path.starts_with('/'));
                prop_assert!(!path.contains('\\'));
                prop_assert!(!path.split('/').any(|p|p==".."||p=="."));
            }
        }
    }
}
