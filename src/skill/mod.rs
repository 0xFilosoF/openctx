use {
    crate::{adapters::fs, domain::*},
    std::path::Path,
};

pub(crate) const WORKFLOW: &str = include_str!("../../skills/openctx-workflow/SKILL.md");

#[derive(Clone, Copy, clap::ValueEnum)]
pub(crate) enum Target {
    Agents,
    Claude,
}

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
