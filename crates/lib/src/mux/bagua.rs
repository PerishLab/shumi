use super::{Handle, Host, Identifier, Launch, output};
use crate::{Fault, Outcome};
use serde_json::Value;
use std::{env, ffi::OsString};

const ENVIRONMENT: &[&str] = &[
    "PATH",
    "HOME",
    "USERPROFILE",
    "APPDATA",
    "LOCALAPPDATA",
    "SYSTEMROOT",
    "WINDIR",
    "PATHEXT",
    "COMSPEC",
    "XDG_CONFIG_HOME",
    "XDG_DATA_HOME",
    "XDG_RUNTIME_DIR",
    "XDG_STATE_HOME",
    "CODEX_HOME",
    "LANG",
    "LC_ALL",
    "LC_CTYPE",
    "TZ",
    "TMPDIR",
    "TEMP",
    "TMP",
];
const CHANGE: &str = "/Reply/result/Ok/Applied/Workspace/Changed/created";
const INSTANCE: &str = "/Status/state/instance";

fn environment(key: &str) -> Option<OsString> {
    let value = env::var_os(key)?;
    let mut pair = OsString::from(format!("{key}="));
    pair.push(value);
    Some(pair)
}

fn created(reply: &str) -> Outcome<(u64, u64)> {
    let messages = messages(reply)?;
    for message in messages {
        if let Some(pair) = identifiers(&message) {
            return Ok(pair);
        }
    }
    Err(format())
}

fn identifiers(message: &Value) -> Option<(u64, u64)> {
    let window = message.get("window").and_then(Value::as_u64);
    let pane = message.get("pane").and_then(Value::as_u64);
    let (window, pane) = match (window, pane) {
        (Some(window), Some(pane)) => (window, pane),
        _ => {
            let changes = message.pointer(CHANGE)?.as_array()?;
            (find(changes, "Window")?, find(changes, "Pane")?)
        }
    };
    (window > 0 && pane > 0).then_some((window, pane))
}

fn find(changes: &[Value], key: &str) -> Option<u64> {
    changes.iter().find_map(|change| change.get(key)?.as_u64())
}

fn running(entry: &Value, handle: &Handle) -> bool {
    let (Ok(window), Ok(pane)) = (handle.window.number(), handle.pane.number()) else {
        return false;
    };
    entry
        .get("windows")
        .and_then(|windows| lookup(windows, &window))
        .and_then(|window| window.get("panes"))
        .and_then(|panes| lookup(panes, &pane))
        .and_then(|pane| pane.get("state"))
        .and_then(Value::as_str)
        .is_some_and(|state| state.eq_ignore_ascii_case("running"))
}

fn lookup<'a>(entries: &'a Value, id: &str) -> Option<&'a Value> {
    entries.get(id).or_else(|| {
        let id = id.parse::<u64>().ok()?;
        entries
            .as_array()?
            .iter()
            .find(|entry| entry.get("id").and_then(Value::as_u64) == Some(id))
    })
}

fn messages(reply: &str) -> Outcome<Vec<Value>> {
    serde_json::Deserializer::from_str(reply)
        .into_iter()
        .collect::<Result<_, _>>()
        .map_err(Into::into)
}

fn format() -> Fault {
    Fault::new("Bagua returned invalid workspace identities or catalog")
}

impl Handle {
    fn prepare(&self, session: &str, launch: Launch<'_>) -> Outcome<()> {
        self.host.guard()?;
        let executable = launch.program.locate()?;
        output(self.host.command().args([
            "rename",
            "window",
            &self.window.number()?,
            &launch.lease.seat,
            "--control",
            session,
            "--json",
        ]))?;
        let mut command = self.host.command();
        command
            .args(["start", &self.pane.number()?, "--control", session, "--cwd"])
            .arg(&launch.brief.directory)
            .arg("--executable")
            .arg(executable)
            .arg("--json");
        for value in launch
            .environment()
            .into_iter()
            .chain(ENVIRONMENT.iter().filter_map(|key| environment(key)))
        {
            command.arg("--env").arg(value);
        }
        for argument in launch.program.arguments {
            command.arg("--arg").arg(argument);
        }
        command.args(["--env", "TERM=xterm-256color"]);
        output(&mut command)?;
        Ok(())
    }

    pub(super) fn observe(&self, session: u64) -> Outcome<bool> {
        self.host.guard()?;
        let reply = output(self.host.command().args(["list", "--json"]))?;
        for message in messages(&reply)? {
            let catalog = message
                .pointer("/Reply/result/Ok/Applied/Workspace/Snapshot")
                .unwrap_or(&message);
            if let Some(sessions) = catalog.get("sessions").and_then(Value::as_array) {
                let current = sessions
                    .iter()
                    .find(|entry| entry.get("id").and_then(Value::as_u64) == Some(session));
                return Ok(current.is_some_and(|entry| running(entry, self)));
            }
        }
        Err(format())
    }

    pub(super) fn screen(&self, session: u64, lines: usize) -> Outcome<String> {
        self.host.guard()?;
        let pane = self.pane.number()?;
        let text = output(self.host.command().args([
            "inspect",
            &pane,
            "--session",
            &session.to_string(),
            "--text",
        ]))?;
        let count = text.lines().count().saturating_sub(lines);
        Ok(text.lines().skip(count).collect::<Vec<_>>().join("\n"))
    }

    pub(super) fn shut(&self, session: u64) -> Outcome<()> {
        self.host.guard()?;
        output(self.host.command().args([
            "close",
            "window",
            &self.window.number()?,
            "--control",
            &session.to_string(),
            "--json",
        ]))?;
        Ok(())
    }
}

impl Host {
    pub(super) fn bagua(&self, session: u64, launch: Launch<'_>) -> Outcome<Handle> {
        let Host::Bagua { socket, .. } = self else {
            return Err(format());
        };
        let host = Host::Bagua {
            socket: socket.clone(),
            session,
            instance: Some(self.instance()?),
        };
        let (handle, session) = match host.window(session) {
            Ok(handle) => (handle, session),
            Err(error) if error.to_string().contains(r#""error":"busy""#) => host.background()?,
            Err(error) => return Err(error),
        };
        if let Err(error) = handle.prepare(&session.to_string(), launch) {
            return match handle.shut(session) {
                Ok(()) => Err(error),
                Err(cleanup) => Err(Fault::new(format!(
                    "{error}; Bagua cleanup failed: {cleanup}"
                ))),
            };
        }
        Ok(handle)
    }

    fn window(&self, session: u64) -> Outcome<Handle> {
        let session = session.to_string();
        let reply =
            output(
                self.command()
                    .args(["window", &session, "--control", &session, "--json"]),
            )?;
        let (window, pane) = created(&reply)?;
        Ok(Handle {
            host: self.clone(),
            window: Identifier::Number(window),
            pane: Identifier::Number(pane),
        })
    }

    fn background(self) -> Outcome<(Handle, u64)> {
        let reply = output(self.command().args(["new", "--json"]))?;
        let session = messages(&reply)?
            .iter()
            .find_map(|message| find(message.pointer(CHANGE)?.as_array()?, "Session"))
            .ok_or_else(format)?;
        let (window, pane) = created(&reply)?;
        let Host::Bagua {
            socket, instance, ..
        } = self
        else {
            return Err(format());
        };
        let host = Host::Bagua {
            socket,
            session,
            instance,
        };
        Ok((
            Handle {
                host,
                window: Identifier::Number(window),
                pane: Identifier::Number(pane),
            },
            session,
        ))
    }

    fn instance(&self) -> Outcome<String> {
        let reply = output(self.command().args(["status", "--json"]))?;
        messages(&reply)?
            .iter()
            .find_map(|message| {
                let value = message.pointer(INSTANCE)?;
                serde_json::from_value::<[u8; 16]>(value.clone()).ok()?;
                Some(value.to_string())
            })
            .ok_or_else(format)
    }

    fn guard(&self) -> Outcome<()> {
        if let Host::Bagua {
            instance: Some(expected),
            ..
        } = self
            && self.instance()? == *expected
        {
            return Ok(());
        }
        Err(Fault::new("Bagua host identity changed"))
    }
}
