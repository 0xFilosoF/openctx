//! Parse Markdown once for search, references and source-preserving excerpts.

use {
    crate::domain::*,
    pulldown_cmark::{Event, LinkType, Options, Parser, Tag, TagEnd},
    std::ops::Range,
};

/// The original body and its searchable text, with corresponding excerpt boundaries.
/// `line` is the first body line in the original file, counting from one.
#[derive(Default)]
pub(crate) struct Body {
    pub text: String,
    pub line: usize,
    pub sections: Vec<Unit>,
    pub blocks: Vec<Unit>,
    pub visible: String,
}

/// Paired UTF-8 byte ranges for one section or block in [`Body::text`] and [`Body::visible`].
pub(crate) struct Unit {
    pub raw: Range<usize>,
    pub visible: Range<usize>,
}

/// An unresolved destination and its source line for diagnostics.
pub(super) struct Link {
    pub target: String,
    pub line: usize,
}

/// Use the same Markdown extensions for concepts and reserved files.
fn options() -> Options {
    Options::ENABLE_TABLES | Options::ENABLE_FOOTNOTES
}

/// Count line breaks before a parser byte offset relative to the body start.
fn line_number(text: &str, offset: usize) -> usize {
    text.as_bytes()[..offset]
        .iter()
        .filter(|&&b| b == b'\n')
        .count()
}

/// Remove one final LF or CRLF without trimming significant spaces.
fn trim_end(text: &str) -> &str {
    text.strip_suffix("\r\n")
        .or_else(|| text.strip_suffix('\n'))
        .unwrap_or(text)
}

/// Collect visible text and links while tracking offsets into the original Markdown.
/// A section extends through its children up to the next peer or ancestor heading.
pub(super) fn parse(text: &str, line: usize) -> Result<(Body, Vec<Link>)> {
    let mut body = Body {
        text: trim_end(text).into(),
        line,
        ..Body::default()
    };
    let mut links = Vec::new();
    let mut depth = 0usize;
    let mut image = 0;
    let mut hidden = 0;
    let mut headings = Vec::new();
    let mut block = None;
    let mut last = 0;
    let mut number = line;
    for (event, span) in Parser::new_ext(text, options()).into_offset_iter() {
        match event {
            Event::Start(tag) => {
                if depth == 0 {
                    match tag {
                        Tag::Heading { level, .. } => {
                            headings.push((level, span.start, body.visible.len()))
                        }
                        Tag::Paragraph
                        | Tag::List(_)
                        | Tag::Table(_)
                        | Tag::CodeBlock(_)
                        | Tag::BlockQuote(_)
                        | Tag::FootnoteDefinition(_) => {
                            block = Some((span.clone(), body.visible.len()));
                        }
                        _ => {}
                    }
                }
                depth += 1;
                match tag {
                    Tag::Image { .. } => image += 1,
                    Tag::Link {
                        link_type: LinkType::Autolink | LinkType::Email,
                        ..
                    } => hidden += 1,
                    Tag::Link { dest_url, .. } if image == 0 => {
                        if links.len() >= 10_000 {
                            return Err(Error::limit("Too many Markdown links."));
                        }
                        let pos = span.start.max(last);
                        number += line_number(&text[last..], pos - last);
                        last = pos;
                        links.push(Link {
                            target: dest_url.into_string(),
                            line: number,
                        });
                    }
                    _ => {}
                }
            }
            Event::End(tag) => {
                depth = depth.saturating_sub(1);
                match tag {
                    TagEnd::Image => image -= 1,
                    TagEnd::Link => hidden = 0,
                    TagEnd::Item | TagEnd::Paragraph | TagEnd::TableCell => body.visible.push(' '),
                    _ => {}
                }
                if depth == 0 {
                    if let Some((raw, start)) = block.take() {
                        let end = raw.start + trim_end(&text[raw.clone()]).len();
                        body.blocks.push(Unit {
                            raw: raw.start..end,
                            visible: start..body.visible.len(),
                        });
                    }
                    body.visible.push(' ');
                }
            }
            Event::Text(s) | Event::Code(s) if hidden == 0 => body.visible.push_str(&s),
            Event::SoftBreak | Event::HardBreak | Event::Rule => body.visible.push(' '),
            _ => {}
        }
    }
    // A heading owns its child sections up to the next peer or ancestor.
    let mut ends = [(body.text.len(), body.visible.len()); 6];
    for &(level, start, visible) in headings.iter().rev() {
        let idx = level as usize - 1;
        let (end, visible_end) = ends[idx];
        let end = start + text[start..end].trim_end_matches(['\r', '\n']).len();
        body.sections.push(Unit {
            raw: start..end,
            visible: visible..visible_end,
        });
        ends[idx..].fill((start, visible));
    }
    body.sections.reverse();
    Ok((body, links))
}

/// Validate the structure of an index or log and locate errors in the source file.
pub(super) fn reserved(
    text: &str,
    file: &str,
    line: usize,
    log: bool,
) -> std::result::Result<(), Diagnostic> {
    let invalid = |offset, reason| {
        Diagnostic::new(
            file,
            line + line_number(text, offset),
            if log { "BAD_LOG" } else { "BAD_INDEX" },
            "conformance",
            reason,
        )
    };
    let mut previous = None;
    let mut groups = 0;
    let mut has_entry = false;
    let mut entry = None;
    let mut heading = None;
    let mut label = String::new();
    let mut title = false;
    for (event, r) in Parser::new_ext(text, options()).into_offset_iter() {
        match event {
            Event::Start(Tag::Heading { level, .. }) => {
                if groups > 0 && !has_entry {
                    return Err(invalid(r.start, "Each heading needs at least one entry."));
                }
                heading = Some((level as usize, r.start));
                label.clear();
            }
            Event::Text(s) | Event::Code(s) if heading.is_some() => label.push_str(&s),
            Event::End(TagEnd::Heading(_)) => {
                let Some((level, offset)) = heading.take() else {
                    continue;
                };
                if log {
                    if level == 1 && !title && groups == 0 && date(&label).is_none() {
                        title = true;
                        continue;
                    }
                    let day = date(&label)
                        .ok_or_else(|| invalid(offset, "Use YYYY-MM-DD for log dates."))?;
                    if previous.is_some_and(|p| day >= p) {
                        return Err(invalid(offset, "Order log dates newest first."));
                    }
                    previous = Some(day);
                } else if label.trim().is_empty() {
                    return Err(invalid(offset, "Use a nonempty index heading."));
                }
                groups += 1;
                has_entry = false;
            }
            Event::Start(Tag::Item) => {
                if groups == 0 {
                    return Err(invalid(r.start, "Place entries under a heading."));
                }
                entry = Some((r.start, false));
                has_entry = true;
            }
            Event::Start(Tag::Link { dest_url, .. }) if !dest_url.is_empty() => {
                if let Some(item) = &mut entry {
                    item.1 = true
                }
            }
            Event::End(TagEnd::Item) => {
                if let Some((start, false)) = entry.take()
                    && !log
                {
                    return Err(invalid(start, "Each index entry needs a Markdown link."));
                }
            }
            Event::Text(s) if log && groups > 0 && !s.trim().is_empty() => has_entry = true,
            _ => {}
        }
    }
    if groups == 0 || !has_entry {
        return Err(invalid(0, "Add at least one heading with entries."));
    }
    Ok(())
}
