mod config;
mod request;
pub(crate) use {
    config::*,
    request::*,
    serde_json::{Value, json},
};
use {
    serde::{Deserialize, Serialize},
    sha2::{Digest, Sha256},
    time::{
        Date, OffsetDateTime, UtcOffset, format_description::well_known::Rfc3339,
        macros::format_description,
    },
};

pub(crate) const RANKING: &str = "lexical-v1";
pub(crate) const PIN: &str = include_str!("../../compat/okf.lock.toml");

#[derive(Deserialize)]
pub(crate) struct Profile {
    pub version: String,
    pub commit: String,
}

pub(crate) fn profile() -> Profile {
    toml::from_str(PIN).expect("the embedded OKF pin must be valid")
}

pub(crate) type Result<T> = std::result::Result<T, Error>;

/// A workspace or command failure that serializes as an `error.v1` object.
///
/// Use [`Self::code`] for programmatic handling and [`Self::message`] for display.
#[derive(Debug, thiserror::Error, Serialize)]
#[error("{code}: {message}")]
pub struct Error {
    schema: &'static str,
    /// Machine-readable identifier, such as `SNAPSHOT_MISMATCH`.
    pub code: &'static str,
    /// Exit status the CLI returns for this failure.
    pub exit: u8,
    /// Human-readable explanation of the failure.
    pub message: String,
    /// Additional diagnostics, such as individual findings from a bundle check.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<Value>,
}

impl Error {
    pub(crate) fn new(exit: u8, code: &'static str, message: impl Into<String>) -> Self {
        Self {
            schema: "error.v1",
            code,
            exit,
            message: message.into(),
            details: None,
        }
    }
    pub(crate) fn details(mut self, details: Value) -> Self {
        self.details = Some(details);
        self
    }
    pub(crate) fn usage(message: impl Into<String>) -> Self {
        Self::new(2, "USAGE", message)
    }
    pub(crate) fn config(message: impl Into<String>) -> Self {
        Self::new(2, "BAD_CONFIG", message)
    }
    pub(crate) fn limit(message: impl Into<String>) -> Self {
        Self::new(5, "LIMIT_EXCEEDED", message)
    }
    pub(crate) fn outside() -> Self {
        Self::new(
            3,
            "OUTSIDE_ROOT",
            "Use a confined relative path without symlinks or traversal.",
        )
    }
    pub(crate) fn required(message: impl Into<String>) -> Self {
        Self::new(4, "REQUIRED_UNAVAILABLE", message)
    }
    pub(crate) fn no_match() -> Self {
        Self::new(4, "NO_MATCH", "No eligible concept matched the request.")
    }
    pub(crate) fn io(action: &str, e: std::io::Error) -> Self {
        Self::new(3, "IO", format!("{action} ({})", e.kind()))
    }
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct Diagnostic {
    pub code: &'static str,
    pub severity: &'static str,
    pub layer: &'static str,
    pub file: String,
    pub line: usize,
    pub column: usize,
    pub message: String,
}

impl Diagnostic {
    pub fn new(
        file: &str,
        line: usize,
        code: &'static str,
        layer: &'static str,
        message: impl Into<String>,
    ) -> Self {
        Self {
            code,
            severity: if layer == "conformance" {
                "error"
            } else {
                "warning"
            },
            layer,
            file: file.to_owned(),
            line,
            column: 1,
            message: message.into(),
        }
    }
    pub fn warning(&self, id: &str) -> Value {
        json!({"code":self.code,"message":self.message,"id":id})
    }
}

pub(crate) fn sha256(bytes: impl AsRef<[u8]>) -> String {
    hex::encode(Sha256::digest(bytes))
}

/// Convert through Value so the default BTreeMap ordering also applies to structs.
pub(crate) fn json_line(value: &impl Serialize) -> String {
    let mut value = serde_json::to_value(value).expect("wire values serialize");
    value.sort_all_objects();
    let mut out = value.to_string();
    out.push('\n');
    out
}

pub(crate) fn instant(s: &str) -> Option<OffsetDateTime> {
    if !matches!(s.as_bytes().get(10), Some(b'T' | b't')) {
        return None;
    }
    OffsetDateTime::parse(s, &Rfc3339)
        .ok()?
        .checked_to_offset(UtcOffset::UTC)
        .filter(|t| (0..=9999).contains(&t.year()))
}
pub(crate) fn date(s: &str) -> Option<Date> {
    if s.len() != 10 {
        return None;
    }
    Date::parse(s, format_description!("[year]-[month]-[day]")).ok()
}
pub(crate) fn timestamp(s: &str) -> Option<OffsetDateTime> {
    instant(s).or_else(|| date(s).map(|d| d.midnight().assume_utc()))
}
pub(crate) fn utc(t: OffsetDateTime) -> String {
    t.to_offset(UtcOffset::UTC)
        .format(&Rfc3339)
        .expect("validated UTC instant")
}

pub(crate) fn identifier(name: &str) -> bool {
    name.len() <= 32
        && name.as_bytes().first().is_some_and(u8::is_ascii_lowercase)
        && name
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
}
pub(crate) fn relative(path: &str) -> bool {
    !path.contains('\\')
        && !path.chars().any(char::is_control)
        && !path.split('/').any(|p| matches!(p, "" | "." | ".."))
        && !matches!(path.as_bytes(), [b'a'..=b'z' | b'A'..=b'Z', b':', ..])
}
pub(crate) fn qualified(id: &str) -> bool {
    id.split_once(':')
        .is_some_and(|(alias, path)| identifier(alias) && relative(path))
}
pub(crate) fn code_path(path: &str) -> Result<String> {
    let slash = path.replace('\\', "/");
    if slash.starts_with('/') || slash.chars().any(char::is_control) {
        return Err(Error::usage(
            "Use workspace-relative code paths without control characters.",
        ));
    }
    let path = slash
        .split('/')
        .filter(|s| !matches!(*s, "" | "."))
        .collect::<Vec<_>>()
        .join("/");
    if !relative(&path) {
        return Err(Error::usage(
            "Invalid path. Supply workspace-relative paths without traversal.",
        ));
    }
    Ok(path)
}

#[derive(Clone, Debug)]
pub(crate) struct Comparison {
    pub base: String,
    pub head: String,
    pub paths: Vec<String>,
}

pub(crate) struct Snapshot {
    pub id: String,
    pub files: Vec<Source>,
    pub entries: std::collections::BTreeSet<(String, String)>,
}
pub(crate) struct Source {
    pub alias: String,
    pub path: String,
    pub file: String,
    pub hash: String,
    pub raw: String,
}
