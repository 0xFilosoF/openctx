//! Install or check the embedded agent workflow in the consuming project.

use {
    crate::{adapters::fs, domain::*},
    std::path::Path,
};

/// Exact Markdown bytes shipped with this build and emitted by `skill print`.
pub(crate) const WORKFLOW: &str = include_str!("../skills/openctx-workflow/SKILL.md");

/// Project-local Skill layout selected by the caller.
#[derive(Clone, Copy, clap::ValueEnum)]
pub(crate) enum Target {
    Agents,
    Claude,
}

/// Select the target path and delegate drift checks and writes to the filesystem adapter.
pub(crate) fn manage(
    cwd: &Path,
    target: Target,
    check: bool,
    dry: bool,
    replace: bool,
) -> Result<Value> {
    let path = match target {
        Target::Agents => ".agents/skills/openctx-workflow/SKILL.md",
        Target::Claude => ".claude/skills/openctx-workflow/SKILL.md",
    };
    fs::skill_file(cwd, path, WORKFLOW, check, dry, replace)
}
