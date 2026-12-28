//! Install or check the embedded agent Skills in the consuming project.

use {
    crate::{adapters::fs, domain::*},
    clap::ValueEnum,
    std::path::Path,
};

/// Skills shipped with this build. Each one works through the openctx executable only.
#[derive(Clone, Copy, ValueEnum)]
pub(crate) enum Guide {
    /// Read project rules for a task.
    Workflow,
    /// Write, retire and validate project rules.
    Author,
}
impl Guide {
    /// Exact Markdown bytes installed by this build and emitted by `skill print`.
    pub fn text(self) -> &'static str {
        match self {
            Self::Workflow => include_str!("../skills/openctx-workflow/SKILL.md"),
            Self::Author => include_str!("../skills/openctx-author/SKILL.md"),
        }
    }

    /// Exact bundled bytes from earlier builds, separated by guide. A project
    /// receipt by itself must never authorize replacing an arbitrary file.
    pub(crate) fn previous_digests(self) -> &'static [&'static str] {
        match self {
            Self::Workflow => &[
                "3d191ea5a38472eb42ea6ad408246e2876d9b6233a74e5acd109b4dfc5deb9a5", // 0.2.0
                "1d407bb50e59187dbbf652a2e0df0a95b91a240a41efb42290915e4667b43609", // 0.3.0-rc.1
                "c0de23f012030256d85c421bbbd56ca6fb4922e86ea8f83f64cceccd5f74049f", // 0.3.0-rc.2
                "d1261daae4949f1a6319b8515a1cdb6c03c7ac3071967ec3d120e28a2afc7977", // 0.3.0 preview after #39
            ],
            Self::Author => &[
                "1cfbdba28d06ccbdf7de16f51203a86ad7591eef98c6e3c91c6b32cff9a0e8ab", // 0.2.0
                "dd07605a4f9fb83fdd7f6e16e852a084f8ab20184fb40f73eb6f459855b72aee", // 0.3.0-rc.1
                "8d11a3e177cd36724e8823cb27d5af1b2b93631b88d6aa8023d4b1856b1d8631", // 0.3.0-rc.2
                "6c9a7df4056efeda9b5b486dc36f1f22e20597f506760d616f5eb1acb1913b01", // 0.3.0 preview after #39
            ],
        }
    }

    /// Directory name, which clients expect to equal the Skill name.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Workflow => "openctx-workflow",
            Self::Author => "openctx-author",
        }
    }
}

/// Project-local Skill layout selected by the caller.
#[derive(Clone, Copy, ValueEnum)]
pub(crate) enum Target {
    Agents,
    Claude,
}

/// Select the target paths and delegate drift checks and writes to the filesystem adapter.
pub(crate) fn manage(
    cwd: &Path,
    target: Target,
    check: bool,
    dry: bool,
    replace: bool,
) -> Result<Value> {
    let dir = match target {
        Target::Agents => ".agents",
        Target::Claude => ".claude",
    };
    let files: Vec<_> = Guide::value_variants()
        .iter()
        .map(|g| (format!("{dir}/skills/{}", g.name()), g.text()))
        .collect();
    fs::skill_files(cwd, &files, check, dry, replace)
}
