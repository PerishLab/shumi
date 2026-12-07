use plumb::skill::{
    Kit,
    command::{Command, Deed},
};
use std::{
    path::{Path, PathBuf},
    process::ExitCode,
};

const RELEASES: &str = concat!("https:", "/", "/releases.shumi.perish.uk");
const DEPOT: &str = concat!("https:", "/", "/depot.shumi.perish.uk");

pub fn run(home: &Path, action: Deed) -> ExitCode {
    let kit = Kit {
        name: "shumi".to_owned(),
        home: plumb::config::home().unwrap_or_else(|| PathBuf::from(".")),
        state: home.join("state").join("skills.json"),
        url: RELEASES.to_owned(),
    };
    let depot = kit.depot(DEPOT, "shumi", plumb::version!("SHUMI"));
    if Command("shumi").run(&depot, action) == 0 {
        return ExitCode::SUCCESS;
    }
    ExitCode::FAILURE
}
