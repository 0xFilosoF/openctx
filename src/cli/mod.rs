//! Translate process arguments into application calls and route output to the correct stream.
//!
//! [`pack_args`] combines request input and flags. [`dispatch`] returns a rendered
//! result or a structured error for [`run`] to write.

mod args;
mod text;
mod wiki;
use {
    crate::{
        adapters::fs,
        app::{self, Workspace},
        domain::*,
        eval,
        packet::render,
        setup::{self, Operation},
        skill,
    },
    args::*,
    clap::{ColorChoice, CommandFactory, FromArgMatches},
    std::{
        ffi::OsString,
        io::{self, Write},
        path::{Path, PathBuf},
        process::ExitCode,
        time::Instant,
    },
    time::OffsetDateTime,
};

/// Build the [`clap::Command`] used by [`run`] without parsing any arguments.
///
/// Use it to inspect the available commands or generate help and completions.
///
/// ```
/// let cli = openctx::command();
/// let pack = cli.find_subcommand("pack").unwrap();
/// assert!(pack.get_arguments().any(|arg| arg.get_long() == Some("request")));
/// ```
pub fn command() -> clap::Command {
    Cli::command()
}

/// Resolve a file against the selected working directory and preserve `-` for stdin.
fn read(cwd: &Path, path: PathBuf, limit: usize) -> Result<String> {
    fs::read_input(
        &if path == Path::new("-") {
            path
        } else {
            cwd.join(path)
        },
        limit,
    )
}

/// Apply explicit flags over a request file and reserve stdin for at most one input.
/// The selected output format also governs subsequent error reporting.
fn pack_args(args: Pack, cwd: &Path, report_json: &mut bool) -> Result<Request> {
    let stdin = Some(Path::new("-"));
    if args.request.as_deref() == stdin && args.task_file.as_deref() == stdin {
        return Err(Error::usage("Only one argument may consume stdin."));
    }
    let mut r = match args.request {
        Some(path) => app::decode(&read(cwd, path, MAX_BYTES)?)?,
        None => Request::new(),
    };
    if r.format == Some(Format::Json) {
        *report_json = true
    }
    if let Some(path) = args.task_file {
        r.task = Some(read(cwd, path, TASK_LIMIT).map_err(|e| {
            if e.code == "LIMIT_EXCEEDED" {
                Error::usage("Task exceeds 64 KiB.")
            } else {
                e
            }
        })?);
    } else if args.task.is_some() {
        r.task = args.task;
    }
    args.hints.apply(&mut r);
    if !args.required.is_empty() {
        r.required = args.required;
    }
    r.expect_snapshot = args.expect_snapshot.or(r.expect_snapshot);
    r.max_items = args.max_items.or(r.max_items);
    // A unit switch replaces the other budget inherited from the file.
    // Keep an inherited token profile when just changing the token count.
    if args.max_bytes.is_some() {
        r.budget = None;
        r.tokenizer = None;
    } else if args.budget.is_some() || args.tokenizer.is_some() {
        r.max_bytes = None;
    }
    r.max_bytes = args.max_bytes.or(r.max_bytes);
    r.link_depth = args.link_depth.or(r.link_depth);
    r.budget = args.budget.or(r.budget);
    r.tokenizer = args.tokenizer.or(r.tokenizer);
    Ok(r)
}

/// Rendered output and its measured size for `--stats`.
struct Output {
    bytes: String,
    size: usize,
    unit: &'static str,
}
impl Output {
    /// Measure a non-packet response in bytes, including any trailing newline.
    fn new(bytes: String) -> Self {
        Self {
            size: bytes.len(),
            bytes,
            unit: "bytes",
        }
    }

    /// Serialize a command report for machine consumption or terminal display.
    fn report(value: Value, json: bool) -> Self {
        Self::new(if json {
            json_line(&value)
        } else {
            text::report(&value)
        })
    }
}

/// Validate command-specific inputs and load a workspace only when the command needs one.
fn dispatch(cli: Cli, now: OffsetDateTime, report_json: &mut bool) -> Result<Output> {
    let cwd = std::env::current_dir()
        .map_err(|e| Error::io("Cannot open current directory", e))?
        .join(cli.cwd.unwrap_or_default());
    let cwd = cwd
        .canonicalize()
        .map_err(|e| Error::io("Cannot open -C directory", e))?;
    if !cwd.is_dir() {
        return Err(Error::usage("-C must select a directory."));
    }
    let json = cli.format == Some(Format::Json);
    if cli.format == Some(Format::Md)
        && !matches!(cli.command, Action::Pack(_) | Action::Get { .. })
    {
        return Err(Error::usage(
            "Markdown output is available for pack and get.",
        ));
    }
    if matches!(
        cli.command,
        Action::Init { .. }
            | Action::Add { .. }
            | Action::Remove { .. }
            | Action::Hook { .. }
            | Action::Status
            | Action::Version
            | Action::Skill { .. }
    ) && (cli.config.is_some() || cli.bundle.is_some() || cli.as_of.is_some())
    {
        return Err(Error::usage(
            "Workspace inputs and --as-of are for knowledge commands.",
        ));
    }
    let project = || fs::discover(&cwd, cli.config.as_deref(), cli.bundle.as_deref());
    let mut request = Request::new();
    request.as_of = cli.as_of.clone();
    let resolve = |p: &fs::Project, r: Request, git: &Git| {
        r.resolve(
            &p.config,
            now,
            app::comparison(p, git.base.as_deref(), git.head.as_deref())?,
        )
    };
    let value = match cli.command {
        Action::Mcp { min_trust } => {
            if cli.format.is_some() || cli.stats {
                return Err(Error::usage("MCP owns stdout. Omit --format and --stats."));
            }
            let p = project()?;
            let file = if cli.bundle.is_some() {
                None
            } else {
                Some(match cli.config {
                    Some(path) => cwd.join(path),
                    None => p.root.join(
                        fs::config_name(&p.root)?
                            .ok_or_else(|| Error::config("Workspace configuration changed."))?,
                    ),
                })
            };
            let at = cli
                .as_of
                .as_deref()
                .map(|s| parse_time(Some(s), now))
                .transpose()?;
            crate::adapters::mcp::serve(p, file, min_trust, at)?;
            return Ok(Output::new(String::new()));
        }
        Action::Version => {
            let pin = profile();
            let features: Vec<_> = cfg!(feature = "tokenizer")
                .then_some("tokenizer")
                .into_iter()
                .chain(cfg!(feature = "semantic").then_some("semantic"))
                .collect();
            json!({"schema":"version.v1","version":env!("CARGO_PKG_VERSION"),"okf_version":pin.version,"okf_commit":pin.commit,"ranking":RANKING,"wire_version":1,"features":features})
        }
        Action::Add {
            agent,
            root,
            empty,
            no_mcp,
            no_hooks,
            dry_run,
        } => setup::run(
            &cwd,
            Operation::Add {
                agent,
                root,
                empty,
                no_mcp,
                no_hooks,
            },
            dry_run,
            now,
        )?,
        Action::Remove { agent, dry_run } => {
            setup::run(&cwd, Operation::Remove(agent), dry_run, now)?
        }
        Action::Hook { agent } => {
            return Ok(Output::new(json_line(&setup::hook::handle(agent, cwd))));
        }
        Action::Status => setup::run(&cwd, Operation::Status, false, now)?,
        Action::Init {
            root,
            paths,
            empty,
            dry_run,
        } => setup::init(&cwd, root.as_deref(), &paths, empty, dry_run, now)?,
        Action::Skill { action } => match action {
            Skill::Print { skill } => {
                if json {
                    return Err(Error::usage("skill print emits raw Markdown only."));
                }
                return Ok(Output::new(skill.text().into()));
            }
            Skill::Install {
                target,
                dry_run,
                replace,
            } => skill::manage(&cwd, target, false, dry_run, replace)?,
            Skill::Check { target } => skill::manage(&cwd, target, true, false, false)?,
        },
        Action::Check { strict, git } => {
            let p = project()?;
            request.task = Some("check".into());
            let req = resolve(&p, request, &git)?;
            Workspace::load(p)?.check(&req, strict)?
        }
        Action::Get {
            id,
            original,
            policy,
        } => {
            let p = project()?;
            request.required.push(id.clone());
            policy.apply(&mut request);
            let req = resolve(&p, request, &Git::default())?;
            let data = Workspace::load(p)?.get(&req, &id, original)?;
            if !json {
                return Ok(Output::new(render::get(&data)));
            }
            data
        }
        Action::Index {
            action: IndexCommand::Build { model_dir },
        } => {
            if cli.as_of.is_some() {
                return Err(Error::usage(
                    "Index build has no evaluation clock. Omit --as-of.",
                ));
            }
            if !model_dir.is_absolute() {
                return Err(Error::usage(
                    "Use an absolute --model-dir outside the project.",
                ));
            }
            let workspace = Workspace::load(project()?)?;
            workspace.complete()?;
            workspace.semantic.build(&workspace.index, &model_dir)?
        }
        Action::Search {
            query,
            limit,
            all_statuses,
            hints,
        } => {
            if limit == 0 {
                return Err(Error::usage("Use a positive search limit."));
            }
            let p = project()?;
            let require_match = hints.require_match;
            request.task = Some(query);
            hints.apply(&mut request);
            request.link_depth = Some(0);
            let req = resolve(&p, request, &Git::default())?;
            Workspace::load(p)?.search(&req, all_statuses, limit, require_match)?
        }
        Action::Pack(mut args) => {
            let git = std::mem::take(&mut args.git);
            let (partial, require_match) = (args.allow_partial, args.hints.require_match);
            let expected = std::mem::take(&mut args.expected_policies);
            let mut r = pack_args(*args, &cwd, report_json)?;
            r.format = cli.format.or(r.format);
            *report_json = r.format == Some(Format::Json);
            r.as_of = cli.as_of.or(r.as_of);
            let p = project()?;
            let req = resolve(&p, r, &git)?.with_policies(&p.config);
            req.check_scope()?;
            req.delivery.check_expected(&expected)?;
            let delivered = Workspace::load(p)?.deliver(&req, partial, require_match)?;
            return Ok(Output {
                bytes: delivered.bytes,
                size: delivered.size,
                unit: req.budget.unit,
            });
        }
        Action::Impact { paths, git } => {
            if paths.is_empty() && git.base.is_none() {
                return Err(Error::usage("Supply --path or --base."));
            }
            let p = project()?;
            request.task = Some("impact".into());
            request.paths = paths;
            let req = resolve(&p, request, &git)?;
            Workspace::load(p)?.impact(&req)?
        }
        Action::Propose {
            paths,
            git,
            code_ref,
            rules,
            evidence,
            expect_snapshot,
        } => {
            if paths.is_empty() && git.base.is_none() && rules.is_empty() {
                return Err(Error::usage("Supply --path, --base or --rule."));
            }
            let p = project()?;
            request.task = Some("propose".into());
            request.paths = paths;
            request.expect_snapshot = expect_snapshot;
            let req = resolve(&p, request, &git)?.with_policies(&p.config);
            let input = evidence
                .map(|path| read(&cwd, path, MAX_BYTES))
                .transpose()?;
            crate::review::proposal::propose(
                &Workspace::load(p)?.index,
                &req,
                code_ref.as_deref(),
                rules,
                input.as_deref(),
            )?
        }
        Action::Drift {
            base,
            head,
            repository,
            repos,
            expect_snapshot,
            gate,
        } => {
            use crate::review::drift;
            let p = project()?;
            request.task = Some("drift".into());
            request.expect_snapshot = expect_snapshot;
            let comparison = crate::adapters::git::compare(&p.root, &base, &head)?;
            let histories =
                drift::Repositories::open(&p.root, &comparison.head, &cwd, repository, repos)?;
            let req = request
                .resolve(&p.config, now, Some(comparison))?
                .with_policies(&p.config);
            drift::report(&Workspace::load(p)?.index, &req, histories, gate)?
        }
        Action::Wiki { action } => wiki::run(
            action,
            project()?,
            &cwd,
            parse_time(cli.as_of.as_deref(), now)?,
        )?,
        Action::Eval {
            cases,
            strategy,
            compare,
            gate,
        } => {
            if cli.as_of.is_some() {
                return Err(Error::usage("Set as_of inside each evaluation case."));
            }
            let corpus = read(&cwd, cases, 16 << 20)?;
            let ws = Workspace::load(project()?)?;
            ws.complete()?;
            eval::evaluate(&ws.index, &corpus, strategy, compare, gate)?
        }
    };
    Ok(Output::report(value, json))
}

/// Write a diagnostic to stderr and return the error's assigned exit status.
fn fail(error: Error, json: bool) -> ExitCode {
    let data = if json {
        json_line(&error)
    } else {
        let mut data = format!("openctx: {error}\n");
        if let Some(details) = &error.details {
            data.push_str(&text::report(details))
        }
        render::safe(&data)
    };
    let _ = io::stderr().lock().write_all(data.as_bytes());
    ExitCode::from(error.exit)
}

/// Run the CLI with the program name as the first argument.
///
/// Commands use the current working directory and process streams. Results go
/// to stdout and errors to stderr. The caller receives the exit code and
/// decides when to terminate the process. Use [`Workspace::pack`] to receive a
/// packet directly as a string.
///
/// ```no_run
/// fn main() -> std::process::ExitCode {
///     openctx::run(std::env::args_os())
/// }
/// ```
pub fn run(args: impl IntoIterator<Item = OsString>) -> ExitCode {
    let now = OffsetDateTime::now_utc();
    let started = Instant::now();
    let args: Vec<_> = args.into_iter().collect();
    let mut json = args.iter().any(|a| a == "--format=json")
        || args
            .windows(2)
            .any(|p| p[0] == "--format" && p[1] == "json");
    // Help and parse errors can be emitted before a Cli exists.
    let mut command = command();
    if args
        .iter()
        .take_while(|a| *a != "--")
        .any(|a| a == "--no-color")
    {
        command = command.color(ColorChoice::Never);
    }
    let parsed = command
        .try_get_matches_from(args)
        .and_then(|mut matches| Cli::from_arg_matches_mut(&mut matches));
    let cli = match parsed {
        Ok(cli) => cli,
        Err(e) if !e.use_stderr() => {
            let _ = e.print();
            return ExitCode::SUCCESS;
        }
        Err(e) => {
            return fail(
                Error::usage(if json {
                    "Invalid arguments. Run openctx --help or the command's --help.".into()
                } else {
                    e.to_string().trim_end().to_owned()
                }),
                json,
            );
        }
    };
    let stats = cli.stats;
    match dispatch(cli, now, &mut json) {
        Err(error) => fail(error, json),
        Ok(output) => {
            if let Err(e) = io::stdout().lock().write_all(output.bytes.as_bytes()) {
                return fail(Error::io("Cannot write output", e), json);
            }
            if stats {
                let _ = writeln!(
                    io::stderr().lock(),
                    "{} {} · {} bytes · {} µs",
                    output.size,
                    output.unit,
                    output.bytes.len(),
                    started.elapsed().as_micros()
                );
            }
            ExitCode::SUCCESS
        }
    }
}
