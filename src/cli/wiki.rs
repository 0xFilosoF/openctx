//! Read publisher inputs explicitly. Rebuild the brief at every validation boundary.

use {
    super::{Workspace, read},
    crate::{
        adapters::fs::Project,
        domain::*,
        wiki::{
            Key,
            draft::{self, Draft},
            plan, reconcile,
        },
    },
    clap::{Args, Subcommand},
    std::path::{Path, PathBuf},
    time::OffsetDateTime,
};

#[derive(Args)]
pub(super) struct Inputs {
    /// Editorial mapping outside the OKF roots.
    #[arg(long, default_value = "docs/wiki.toml", value_name = "FILE")]
    spec: PathBuf,
    /// Host-approved audience grants. Omitting the file grants no access.
    #[arg(long, value_name = "FILE")]
    permissions: Option<PathBuf>,
    /// Stop if the knowledge snapshot differs from this digest.
    #[arg(long, value_name = "SHA256")]
    expect_snapshot: Option<String>,
}

#[derive(Subcommand)]
pub(super) enum Action {
    /// Build a sorted brief. Check blockers before sharing any page.
    Plan {
        #[command(flatten)]
        inputs: Inputs,
        /// Limit the report to this page and its requested locale.
        #[arg(long, requires = "locale")]
        page: Option<String>,
        /// Locale of the selected page. Supply both flags together.
        #[arg(long, requires = "page")]
        locale: Option<String>,
    },
    /// Quote the approved ranges and produce a cited wiki-draft.v1.
    Draft {
        #[command(flatten)]
        inputs: Inputs,
        /// Page ID from the editorial mapping.
        #[arg(long)]
        page: String,
        /// Locale listed for the page.
        #[arg(long)]
        locale: String,
    },
    /// Check the writer's sections, citations, facts and current publishing eligibility.
    Validate {
        #[command(flatten)]
        inputs: Inputs,
        /// Candidate wiki-draft.v1 input. Use - for stdin.
        #[arg(long, value_name = "FILE")]
        draft: PathBuf,
    },
    /// Compare the last verified baseline, current page and new draft. Emit a proposal only.
    Reconcile {
        #[command(flatten)]
        inputs: Inputs,
        /// Last verified wiki baseline file. Use - for stdin.
        #[arg(long, value_name = "FILE")]
        base: Option<PathBuf>,
        /// Current destination state file. Use - for stdin.
        #[arg(long, value_name = "FILE")]
        current: PathBuf,
        /// Candidate wiki-draft.v1 input. Use - for stdin.
        #[arg(long, value_name = "FILE")]
        draft: PathBuf,
        /// Allow a new page only at an explicitly unoccupied destination.
        #[arg(long)]
        create: bool,
    },
}

fn outside(cwd: &Path, project: &Project, path: &Path) -> Result<()> {
    let path = cwd
        .join(path)
        .canonicalize()
        .map_err(|e| Error::io("Cannot open wiki input", e))?;
    for bundle in &project.config.bundles {
        if path.starts_with(project.root.join(&bundle.root)) {
            return Err(Error::usage(
                "Keep editorial inputs and private handoffs outside OKF roots.",
            ));
        }
    }
    Ok(())
}

pub(super) fn run(
    action: Action,
    project: Project,
    cwd: &Path,
    at: OffsetDateTime,
) -> Result<Value> {
    let inputs = match &action {
        Action::Plan { inputs, .. }
        | Action::Draft { inputs, .. }
        | Action::Validate { inputs, .. }
        | Action::Reconcile { inputs, .. } => inputs,
    };
    outside(cwd, &project, &inputs.spec)?;
    if let Some(path) = &inputs.permissions {
        outside(cwd, &project, path)?;
    }
    let files: Vec<&PathBuf> = match &action {
        Action::Validate { draft, .. } => vec![draft],
        Action::Reconcile {
            base,
            current,
            draft,
            ..
        } => base.iter().chain([current, draft]).collect(),
        _ => vec![],
    };
    if files
        .iter()
        .filter(|p| p.as_path() == Path::new("-"))
        .count()
        > 1
    {
        return Err(Error::usage("Only one handoff may consume stdin."));
    }
    for file in files.iter().filter(|p| p.as_path() != Path::new("-")) {
        outside(cwd, &project, file)?;
    }
    let spec = read(cwd, inputs.spec.clone(), MAX_BYTES)?;
    let permissions = inputs
        .permissions
        .as_ref()
        .map(|p| read(cwd, p.clone(), MAX_BYTES))
        .transpose()?;
    let ws = Workspace::load(project)?;
    if inputs
        .expect_snapshot
        .as_ref()
        .is_some_and(|s| *s != ws.index.snapshot)
    {
        return Err(Error::new(
            6,
            "SNAPSHOT_MISMATCH",
            "Rebuild the documentation brief at the current snapshot.",
        ));
    }
    let brief = plan::build(&ws.index, at, &spec, permissions.as_deref())?;
    match action {
        Action::Plan { page, locale, .. } => brief.report(
            page.zip(locale)
                .map(|(id, locale)| Key { id, locale })
                .as_ref(),
        ),
        Action::Draft { page, locale, .. } => draft::quote(&brief, Key { id: page, locale }),
        Action::Reconcile {
            base,
            current,
            draft,
            create,
            ..
        } => {
            let base = base.map(|p| read(cwd, p, 4 * MAX_BYTES)).transpose()?;
            let current = read(cwd, current, 4 * MAX_BYTES)?;
            let draft = Draft::parse(&read(cwd, draft, MAX_BYTES)?)?;
            reconcile::reconcile(&brief, draft, base.as_deref(), &current, create)
        }
        Action::Validate { draft, .. } => {
            Draft::parse(&read(cwd, draft, MAX_BYTES)?)?.validate(&brief)
        }
    }
}
