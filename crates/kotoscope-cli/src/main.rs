//! `kotoscope` — KotoScope command line interface.

mod cli;
mod commands;
mod config;
mod output;
mod paths;
mod state;

use clap::Parser;
use cli::{Cli, Command};
use output::OutputOpts;
use paths::DataPaths;

fn main() {
    let cli = match Cli::try_parse() {
        Ok(c) => c,
        Err(e) => {
            // clap prints help/version itself; usage errors exit with 2.
            let code = match e.kind() {
                clap::error::ErrorKind::DisplayHelp
                | clap::error::ErrorKind::DisplayVersion
                | clap::error::ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand => 0,
                _ => 2,
            };
            let _ = e.print();
            std::process::exit(code);
        }
    };
    let o = OutputOpts {
        json: cli.json,
        verbose: cli.verbose,
        quiet: cli.quiet,
    };
    let result = DataPaths::resolve(cli.data_dir.as_deref()).and_then(|p| run(cli.command, &p, o));
    if let Err(e) = result {
        output::emit_error(o, &e);
        std::process::exit(e.code.exit_code());
    }
}

fn run(cmd: Command, p: &DataPaths, o: OutputOpts) -> kotoscope_core::Result<()> {
    match cmd {
        Command::Init(a) => commands::init::run(p, o, a),
        Command::Scan(a) => commands::scan::run(p, o, a),
        Command::Dictionary(c) => commands::dictionary::run(p, o, c),
        Command::Context(c) => commands::context::run(p, o, c),
        Command::Lookup(a) => commands::lookup::run(p, o, a),
        Command::Learning(c) => commands::learning::run(p, o, c),
        Command::Benchmark(c) => commands::benchmark::run(p, o, c),
        Command::Doctor => commands::doctor::run(p, o),
        Command::Purge(a) => commands::purge::run(p, o, a),
    }
}
