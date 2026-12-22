//! Process entry point for the `openctx` CLI.

fn main() -> std::process::ExitCode {
    openctx::run(std::env::args_os())
}
