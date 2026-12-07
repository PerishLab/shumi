use crate::{
    parse::{Canon, Command, Host, Launch},
    skill,
};
use serde::Serialize;
use shumi::{Mux, Outcome, Store};
use std::process::ExitCode;

pub fn run(
    store: &Store,
    command: Option<Command>,
    launch: Launch,
    json: bool,
) -> Outcome<ExitCode> {
    match command {
        Some(Command::Ask(ask)) => show(store.ask(ask.into())?, json),
        Some(Command::Receipt { inquiry }) => show(store.receipt(inquiry)?, json),
        Some(Command::Checkin(checkin)) => {
            store.confirm(checkin.session)?;
            written(json)
        }
        command => {
            store.steward()?;
            steward(store, command, launch, json)
        }
    }
}

fn steward(
    store: &Store,
    command: Option<Command>,
    launch: Launch,
    json: bool,
) -> Outcome<ExitCode> {
    match command {
        None => {
            let runtime = launch.runtime();
            Mux::from(launch.mux.unwrap_or(Host::Auto)).select()?;
            store.launch(runtime, launch.resume, launch.bind)?;
            written(json)
        }
        Some(Command::Spawn(peer)) => {
            let host = Mux::from(peer.target.mux).detect()?;
            show(store.spawn(host, peer.into())?, json)
        }
        Some(Command::Status) => show(store.status()?, json),
        Some(Command::Inspect(inspect)) => {
            let screen = store.inspect(&inspect.seat, inspect.lines)?;
            if json {
                return show(serde_json::json!({ "screen": screen }), json);
            }
            print!("{screen}");
            Ok(ExitCode::SUCCESS)
        }
        Some(Command::Wake(wake)) => show(store.wake(&wake.seat, wake.message)?, json),
        Some(Command::Retire(retire)) => show(store.retire(&retire.seat, retire.retain)?, json),
        Some(Command::Canon(action)) => canon(store, action, json),
        Some(Command::Pending { triage: false }) => show(store.pending()?, json),
        Some(Command::Pending { triage: true }) => show(store.triage()?, json),
        Some(Command::Decide(decide)) => show(store.decide(decide.try_into()?)?, json),
        Some(Command::Rulings(rulings)) => show(
            store.rulings(rulings.by.map(Into::into), rulings.limit)?,
            json,
        ),
        Some(Command::Override(replace)) => show(store.decide(replace.into())?, json),
        Some(Command::Skill(action)) => Ok(skill::run(store.home(), action)),
        Some(Command::Ask(_) | Command::Receipt { .. } | Command::Checkin(_)) => unreachable!(),
    }
}

fn canon(store: &Store, action: Canon, json: bool) -> Outcome<ExitCode> {
    match action {
        Canon::Add(add) => show(store.add(add.try_into()?)?, json),
        Canon::List { scope, all } => show(store.canon(scope.map(Into::into), all)?, json),
        Canon::Amend(amend) => show(store.amend(amend.rule, amend.try_into()?)?, json),
        Canon::Retire { rule, sunk } => show(store.withdraw(rule, sunk)?, json),
    }
}

fn written(json: bool) -> Outcome<ExitCode> {
    if json {
        return show(serde_json::json!({ "ok": true }), json);
    }
    Ok(ExitCode::SUCCESS)
}

fn show(value: impl Serialize, json: bool) -> Outcome<ExitCode> {
    let output = if json {
        serde_json::to_string(&value)?
    } else {
        serde_json::to_string_pretty(&value)?
    };
    println!("{output}");
    Ok(ExitCode::SUCCESS)
}
