mod parse;
mod route;
mod skill;

use clap::Parser;
use shumi::{Fault, Outcome, Store};
use std::{path::PathBuf, process::ExitCode};

fn main() -> ExitCode {
    if let Err(error) = plumb::identity!("SHUMI") {
        eprintln!("shumi: {error}");
        return ExitCode::FAILURE;
    }
    let args = parse::Invocation::parse();
    match run(args) {
        Ok(code) => code,
        Err(error) => {
            eprintln!("shumi: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: parse::Invocation) -> Outcome<ExitCode> {
    let home = args
        .output
        .home
        .or_else(|| std::env::var_os("SHUMI_HOME").map(PathBuf::from))
        .or_else(|| plumb::config::data("shumi"))
        .ok_or_else(|| Fault::new("unable to resolve home directory; use --home"))?;
    let store = Store::open(home)?;
    route::run(&store, args.command, args.launch, args.output.json)
}
