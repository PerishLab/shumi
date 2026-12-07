use super::{ADDRESS, AGENTAPI, TITLE, TOKEN, delivery::send, detect::capture};
use crate::{Delivery, Session};
use std::{
    ffi::OsStr,
    path::{Path, PathBuf},
    process::Command,
};

impl Session {
    pub(super) fn agy(&self, message: &str) -> Delivery {
        self.candidates(message)
            .into_iter()
            .find_map(|mut command| send(&mut command).ok())
            .unwrap_or(Delivery::Failed)
    }

    fn candidates(&self, message: &str) -> Vec<Command> {
        let mut commands = Vec::new();
        if let Some(path) = capture(AGENTAPI) {
            commands.push(self.invoke(&path, nested(&path), message));
        }
        commands.push(self.invoke("agentapi", false, message));
        commands.push(self.invoke("agy", true, message));
        if let Some(path) = home(&[".gemini", "antigravity-cli", "bin"], "agentapi") {
            commands.push(self.invoke(&path, false, message));
        }
        if let Some(path) = home(&[".local", "bin"], "agy") {
            commands.push(self.invoke(&path, true, message));
        }
        commands
    }

    fn invoke(&self, program: impl AsRef<OsStr>, nested: bool, message: &str) -> Command {
        let mut command = Command::new(program);
        if nested {
            command.arg("agentapi");
        }
        command.args(["send-message", "--title", TITLE, &self.session, message]);
        command.env_remove(ADDRESS).env_remove(TOKEN);
        if let Some(address) = &self.address {
            command.env(ADDRESS, address);
        }
        if let Some(token) = &self.token {
            command.env(TOKEN, token);
        }
        command
    }
}

fn nested(path: &str) -> bool {
    Path::new(path)
        .file_stem()
        .and_then(|stem| stem.to_str())
        .is_none_or(|stem| !stem.eq_ignore_ascii_case("agentapi"))
}

fn home(parts: &[&str], name: &str) -> Option<PathBuf> {
    let mut path =
        PathBuf::from(std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"))?);
    path.extend(parts);
    path.push(format!("{name}{}", std::env::consts::EXE_SUFFIX));
    Some(path)
}
