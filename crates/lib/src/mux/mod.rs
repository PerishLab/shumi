mod bagua;
mod tmux;

use crate::{
    Brief, Fault, Lease, Outcome,
    runtime::{DEPTH, HOME, Program, ROLE},
};
use serde::{Deserialize, Serialize};
use std::{
    env,
    ffi::OsString,
    path::{Path, PathBuf},
    process::Command,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mux {
    Auto,
    Tmux,
    Bagua,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase", tag = "mux")]
pub enum Host {
    Tmux {
        socket: Option<PathBuf>,
        server: Option<u64>,
    },
    Bagua {
        socket: Option<PathBuf>,
        session: u64,
        instance: Option<String>,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Handle {
    #[serde(flatten)]
    pub host: Host,
    pub window: Identifier,
    pub pane: Identifier,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Identifier {
    Token(String),
    Number(u64),
}

impl Identifier {
    fn token(&self, prefix: char) -> Outcome<&str> {
        if let Self::Token(token) = self
            && token
                .strip_prefix(prefix)
                .is_some_and(|id| id.parse::<u64>().is_ok())
        {
            return Ok(token);
        }
        Err(Fault::new("invalid tmux object ID"))
    }

    fn number(&self) -> Outcome<String> {
        if let Self::Number(number) = self
            && *number > 0
        {
            return Ok(number.to_string());
        }
        Err(Fault::new("invalid Bagua object ID"))
    }
}

pub(crate) struct Launch<'a> {
    pub brief: &'a Brief,
    pub program: Program,
    pub home: &'a Path,
    pub lease: &'a Lease,
}

impl Mux {
    pub fn select(self) -> Outcome<Self> {
        match (
            self,
            env::var_os("TMUX").is_some(),
            env::var_os("BAGUA_SOCKET").is_some(),
        ) {
            (Self::Auto, true, false) => Ok(Self::Tmux),
            (Self::Auto, false, true) => Ok(Self::Bagua),
            (Self::Auto, _, _) => Err(Fault::new(
                "select --mux when both or neither terminal host is present",
            )),
            (selected, _, _) => Ok(selected),
        }
    }

    pub fn detect(self) -> Outcome<Host> {
        let selected = self.select()?;
        if selected == Self::Tmux {
            let tmux = env::var("TMUX").ok();
            let location = tmux
                .as_deref()
                .and_then(|text| text.rsplit_once(','))
                .and_then(|(text, _)| text.rsplit_once(','));
            let socket = location.map(|(path, _)| PathBuf::from(path));
            let server = location.and_then(|(_, server)| server.parse().ok());
            return Ok(Host::Tmux { socket, server });
        }
        let session = env::var("BAGUA_SESSION")
            .ok()
            .and_then(|value| value.parse().ok())
            .filter(|session| *session > 0)
            .ok_or_else(|| Fault::new("Bagua requires the immutable BAGUA_SESSION ID"))?;
        Ok(Host::Bagua {
            socket: env::var_os("BAGUA_SOCKET")
                .filter(|value| !value.is_empty())
                .map(PathBuf::from),
            session,
            instance: None,
        })
    }
}

impl Host {
    pub(crate) fn spawn(&self, launch: Launch<'_>) -> Outcome<Handle> {
        match self {
            Self::Tmux { .. } => tmux::spawn(self, launch),
            Self::Bagua { session, .. } => self.bagua(*session, launch),
        }
    }

    fn command(&self) -> Command {
        match self {
            Self::Tmux { socket, .. } => command("tmux", "-S", socket.as_deref()),
            Self::Bagua { socket, .. } => command("bagua", "--socket", socket.as_deref()),
        }
    }
}

impl Handle {
    pub(crate) fn live(&self) -> Outcome<bool> {
        match self.host {
            Host::Tmux { .. } => tmux::live(self),
            Host::Bagua { session, .. } => self.observe(session),
        }
    }

    pub(crate) fn inspect(&self, lines: usize) -> Outcome<String> {
        match self.host {
            Host::Tmux { .. } => tmux::inspect(self, lines),
            Host::Bagua { session, .. } => self.screen(session, lines),
        }
    }

    pub(crate) fn close(&self) -> Outcome<()> {
        match self.host {
            Host::Tmux { .. } => tmux::close(self),
            Host::Bagua { session, .. } => self.shut(session),
        }
    }
}

impl Launch<'_> {
    fn environment(&self) -> [OsString; 4] {
        let mut home = OsString::from(format!("{HOME}="));
        home.push(self.home);
        [
            home,
            format!("{ROLE}=peer").into(),
            format!("SHUMI_SEAT={}", self.lease.seat).into(),
            format!("SHUMI_LEASE={}", self.lease.token).into(),
        ]
    }
}

fn command(executable: &str, flag: &str, socket: Option<&Path>) -> Command {
    let mut command = Command::new(executable);
    command.env_remove(DEPTH);
    if let Some(socket) = socket {
        command.arg(flag).arg(socket);
    }
    command
}

fn output(command: &mut Command) -> Outcome<String> {
    let result = command.output()?;
    if !result.status.success() {
        return Err(Fault::new(format!(
            "{} exited with {}: {}",
            command.get_program().to_string_lossy(),
            result.status,
            String::from_utf8_lossy(&result.stderr).trim()
        )));
    }
    Ok(String::from_utf8_lossy(&result.stdout).into_owned())
}
