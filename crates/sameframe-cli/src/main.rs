//! `sameframe` — entry point. Parsing lives in [`cli`], each subcommand in
//! its own file under [`commands`]. This file only wires them together.

mod cli;
mod commands;

use clap::Parser;
use tracing_subscriber::EnvFilter;

fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .with_writer(std::io::stderr)
        .init();

    let args = cli::Cli::parse();
    match args.command {
        cli::Command::Render(a) => commands::render::run(&a),
        cli::Command::Audit(a) => commands::audit::run(&a),
        cli::Command::Hash(a) => commands::hash::run(&a),
        cli::Command::Bisect(a) => commands::bisect::run(&a),
        cli::Command::Report(a) => commands::report::run(&a),
    }
}
