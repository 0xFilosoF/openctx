//! Slot-level ownership for project configuration. Insert at parsed object or
//! array boundaries so existing formatting, comments and user hooks survive.
//! Receipts contain digests only. Never replay a path or text from a receipt.

use {
    super::{Agent, conflict},
    crate::{domain::*, skill::Guide},
    jsonc_parser::{ParseOptions, ast, parse_to_ast},
    serde::{Deserialize, Serialize},
};

const SERVER: &str = "\n[mcp_servers.openctx]\ncommand = \"openctx\"\nargs = [\"mcp\"]\n";

/// Persist the choices needed to find this client's managed slots on uninstall.
#[derive(Clone, Copy, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Route {
    pub mcp: bool,
    pub hooks: bool,
    pub jsonc: bool,
}

#[derive(Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Ownership {
    created: Option<String>,
    fragments: Vec<String>,
}

pub(super) enum Content {
    Skill(Guide),
    Codex,
    Json(Vec<Slot>),
}

pub(super) struct Asset {
    pub path: String,
    pub capability: &'static str,
    content: Content,
}

/// A trailing empty key selects an element of an existing hook array.
pub(super) struct Slot {
    keys: Vec<&'static str>,
    value: Value,
}

impl Agent {
    pub(super) fn assets(self, route: Route) -> Vec<Asset> {
        let dir = if self == Self::Claude {
            ".claude"
        } else {
            ".agents"
        };
        let mut assets = Vec::new();
        for (capability, guide) in [("reader", Guide::Workflow), ("author", Guide::Author)] {
            assets.push(Asset {
                path: format!("{dir}/skills/{}/SKILL.md", guide.name()),
                capability,
                content: Content::Skill(guide),
            });
        }
        let (path, content) = match self {
            Self::Codex => (".codex/config.toml", Content::Codex),
            Self::Claude => (
                ".mcp.json",
                Content::Json(vec![Slot {
                    keys: vec!["mcpServers", "openctx"],
                    value: json!({"command":"openctx","args":["mcp"],"type":"stdio"}),
                }]),
            ),
            Self::Opencode => (
                if route.jsonc {
                    "opencode.jsonc"
                } else {
                    "opencode.json"
                },
                Content::Json(vec![Slot {
                    keys: vec!["mcp", "openctx"],
                    value: json!({"type":"local","command":["openctx","mcp"]}),
                }]),
            ),
            Self::Pi => (
                ".pi/mcp.json",
                Content::Json(vec![Slot {
                    keys: vec!["mcpServers", "openctx"],
                    value: json!({"command":"openctx","args":["mcp"],"exposure":"direct"}),
                }]),
            ),
        };
        if route.mcp {
            assets.push(Asset {
                path: path.into(),
                capability: "mcp",
                content,
            });
        }
        if route.hooks && matches!(self, Self::Codex | Self::Claude) {
            let (path, matcher, client) = if self == Self::Codex {
                (".codex/hooks.json", "^apply_patch$", "codex")
            } else {
                (
                    ".claude/settings.json",
                    "^(Edit|Write|MultiEdit)$",
                    "claude",
                )
            };
            let mut slots = vec![];
            for (event, matcher) in [
                ("PreToolUse", matcher),
                ("PostToolUse", "^mcp__openctx__openctx_pack$"),
            ] {
                if event == "PostToolUse" && !route.mcp {
                    continue;
                }
                slots.push(Slot{keys:vec!["hooks",event,""],value:json!({"matcher":matcher,"hooks":[{"type":"command","command":format!("openctx hook {client}"),"timeout":10}]})});
            }
            assets.push(Asset {
                path: path.into(),
                capability: "hooks",
                content: Content::Json(slots),
            });
        }
        assets
    }
}

fn toml_present(text: &str) -> Result<bool> {
    let doc: toml::Table = toml::from_str(text).map_err(|_| conflict())?;
    let Some(servers) = doc.get("mcp_servers") else {
        return Ok(false);
    };
    let Some(entry) = servers.as_table().ok_or_else(conflict)?.get("openctx") else {
        return Ok(false);
    };
    if json!(entry) != json!({"command":"openctx","args":["mcp"]}) {
        return Err(conflict());
    }
    Ok(true)
}

impl Slot {
    /// Build just the missing portion of a config path, including any wrappers.
    fn fragment(&self, depth: usize, comma: bool) -> String {
        let mut value = self.value.to_string();
        for (i, key) in self.keys.iter().enumerate().skip(depth).rev() {
            if !key.is_empty() {
                value = format!("\"{key}\":{value}");
            }
            if i > depth {
                value = if key.is_empty() {
                    format!("[{value}]")
                } else {
                    format!("{{{value}}}")
                };
            }
        }
        if comma {
            value.push(',');
        }
        value
    }

    /// Locate an empty slot. An occupied but incompatible slot is a conflict.
    fn insertion(&self, text: &str, comments: bool) -> Result<Option<(usize, String)>> {
        let options = ParseOptions {
            allow_comments: comments,
            allow_trailing_commas: comments,
            allow_loose_object_property_names: false,
            allow_single_quoted_strings: false,
            allow_missing_commas: false,
            allow_hexadecimal_numbers: false,
            allow_unary_plus_numbers: false,
            allow_bare_decimal_point_numbers: false,
            allow_non_finite_numbers: false,
            allow_extended_string_escapes: false,
        };
        let root = parse_to_ast(text, &Default::default(), &options)
            .map_err(|_| conflict())?
            .value
            .ok_or_else(conflict)?;
        let mut node = &root;
        for (depth, &key) in self.keys.iter().enumerate() {
            if key.is_empty() {
                let array = node.as_array().ok_or_else(conflict)?;
                let mut found = false;
                for element in &array.elements {
                    let data = Value::from(element.clone());
                    let managed = data["hooks"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .any(|hook| hook["command"] == self.value["hooks"][0]["command"]);
                    if managed {
                        if data != self.value || found {
                            return Err(conflict());
                        }
                        found = true;
                    }
                }
                return Ok((!found).then(|| {
                    (
                        array.range.start + 1,
                        self.fragment(depth, !array.elements.is_empty()),
                    )
                }));
            }
            let obj = node.as_object().ok_or_else(conflict)?;
            let mut props = obj
                .properties
                .iter()
                .filter(|prop| prop.name.as_str() == key);
            let Some(ast::ObjectProp { value, .. }) = props.next() else {
                return Ok(Some((
                    obj.range.start + 1,
                    self.fragment(depth, !obj.properties.is_empty()),
                )));
            };
            if props.next().is_some() {
                return Err(conflict());
            }
            node = value;
        }
        if Value::from(node.clone()) != self.value {
            return Err(conflict());
        }
        Ok(None)
    }
}

/// Remove exactly one known insertion. Validate the remaining document so that
/// a coincidental match in a comment or embedded string cannot erase user data.
fn strip(text: &str, part: &str) -> Option<String> {
    if text.matches(part).count() != 1 {
        return None;
    }
    Some(text.replacen(part, "", 1))
}

impl Asset {
    /// Only upgrade or remove a previous Skill if both the project and this
    /// build recognize the exact bytes at this guide's fixed path.
    pub(super) fn previous_skill(&self, bytes: &[u8], owner: &Ownership) -> bool {
        let (Content::Skill(guide), Some(digest)) = (&self.content, owner.created.as_deref())
        else {
            return false;
        };
        owner.fragments.is_empty()
            && guide.previous_digests().contains(&digest)
            && sha256(bytes) == digest
    }

    pub fn install(&self, old: Option<&[u8]>) -> Result<(Vec<u8>, Ownership)> {
        let before = old
            .map(std::str::from_utf8)
            .transpose()
            .map_err(|_| conflict())?;
        let mut receipt = Ownership::default();
        let data = match &self.content {
            Content::Skill(guide) => {
                if before.is_some_and(|s| s != guide.text()) {
                    return Err(conflict());
                }
                guide.text().to_owned()
            }
            Content::Codex => {
                let mut text = before.unwrap_or_default().to_owned();
                if !toml_present(&text)? {
                    text.push_str(SERVER);
                    if !toml_present(&text)? {
                        return Err(conflict());
                    }
                    receipt.fragments.push(sha256(SERVER));
                }
                text
            }
            Content::Json(slots) => {
                let initial = if self.path == "opencode.json" {
                    "{\"$schema\":\"https://opencode.ai/config.json\"}\n"
                } else {
                    "{}\n"
                };
                let mut text = before.unwrap_or(initial).to_owned();
                for slot in slots {
                    if let Some((at, part)) = slot.insertion(&text, self.comments())? {
                        text.insert_str(at, &part);
                        if slot.insertion(&text, self.comments())?.is_some() {
                            return Err(conflict());
                        }
                        receipt.fragments.push(sha256(&part));
                    }
                }
                text
            }
        };
        if old.is_none() {
            receipt.created = Some(sha256(&data));
        }
        Ok((data.into_bytes(), receipt))
    }

    fn comments(&self) -> bool {
        self.path.ends_with(".jsonc")
    }

    pub fn remove(&self, old: &[u8], receipt: &Ownership) -> Result<Option<Vec<u8>>> {
        if self.previous_skill(old, receipt) {
            return Ok(None);
        }
        if receipt.created.as_deref() == Some(&sha256(old)) {
            // Even a forged receipt cannot claim unrelated user bytes.
            if self.install(None)?.0 == old {
                return Ok(None);
            }
        }
        let mut text = std::str::from_utf8(old).map_err(|_| conflict())?.to_owned();
        match &self.content {
            Content::Skill(_) => return Err(conflict()),
            Content::Codex => {
                if !toml_present(&text)? || !receipt.fragments.contains(&sha256(SERVER)) {
                    return Err(conflict());
                }
                text = strip(&text, SERVER).ok_or_else(conflict)?;
                if toml_present(&text)? {
                    return Err(conflict());
                }
            }
            Content::Json(slots) => {
                for slot in slots.iter().rev() {
                    if slot.insertion(&text, self.comments())?.is_some() {
                        continue;
                    }
                    for depth in 0..slot.keys.len() {
                        for comma in [true, false] {
                            let part = slot.fragment(depth, comma);
                            if receipt.fragments.contains(&sha256(&part))
                                && let Some(after) = strip(&text, &part)
                                && matches!(slot.insertion(&after, self.comments()), Ok(Some(_)))
                            {
                                text = after;
                            }
                        }
                    }
                }
            }
        }
        if text.as_bytes() == old {
            return Err(conflict());
        }
        Ok(Some(text.into_bytes()))
    }
}
