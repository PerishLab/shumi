use super::{Handle, Host, Identifier, Launch, output};
use crate::{Fault, Outcome, runtime::ISOLATE};
use std::{path::PathBuf, process::Command};

const FORMAT: &str = "#{window_id}:#{pane_id}";

pub(super) fn spawn(host: &Host, launch: Launch<'_>) -> Outcome<Handle> {
    let host = qualify(host)?;
    let mut command = host.command();
    command
        .args([
            "new-window",
            "-d",
            "-P",
            "-F",
            FORMAT,
            "-n",
            &launch.lease.seat,
            "-c",
        ])
        .arg(&launch.brief.directory);
    for value in launch.environment() {
        command.arg("-e").arg(value);
    }
    forward(&mut command);
    isolate(&mut command, launch);
    let reply = output(&mut command)?;
    let (window, pane) = reply
        .trim()
        .split_once(':')
        .ok_or_else(|| Fault::new("tmux returned invalid window and pane IDs"))?;
    let window = Identifier::Token(window.into());
    let pane = Identifier::Token(pane.into());
    window.token('@')?;
    pane.token('%')?;
    Ok(Handle { host, window, pane })
}

pub(super) fn live(handle: &Handle) -> Outcome<bool> {
    verify(&handle.host)?;
    let panes = output(handle.host.command().args([
        "list-panes",
        "-a",
        "-F",
        "#{window_id}:#{pane_id}:#{pane_dead}",
    ]))?;
    let expected = format!(
        "{}:{}:0",
        handle.window.token('@')?,
        handle.pane.token('%')?
    );
    Ok(panes.lines().any(|line| line == expected))
}

pub(super) fn inspect(handle: &Handle, lines: usize) -> Outcome<String> {
    verify(&handle.host)?;
    let pane = handle.pane.token('%')?;
    output(handle.host.command().args([
        "capture-pane",
        "-p",
        "-t",
        pane,
        "-S",
        &format!("-{lines}"),
    ]))
}

pub(super) fn close(handle: &Handle) -> Outcome<()> {
    verify(&handle.host)?;
    let window = handle.window.token('@')?;
    output(handle.host.command().args(["kill-window", "-t", window]))?;
    Ok(())
}

fn forward(command: &mut Command) {
    for key in ["PATH", "HOME"] {
        if let Ok(value) = std::env::var(key) {
            command.arg("-e").arg(format!("{key}={value}"));
        }
    }
}

fn isolate(command: &mut Command, launch: Launch<'_>) {
    command.args(["--", "env"]);
    for key in ISOLATE {
        command.arg("-u").arg(key);
    }
    command
        .arg(launch.program.executable)
        .args(launch.program.arguments);
}

fn qualify(host: &Host) -> Outcome<Host> {
    let observed =
        output(
            host.command()
                .args(["display-message", "-p", "#{socket_path}\n#{pid}"]),
        )?;
    let (socket, server) = observed
        .trim_end()
        .rsplit_once('\n')
        .ok_or_else(|| Fault::new("tmux returned invalid server identity"))?;
    let socket = PathBuf::from(socket);
    let server = server
        .parse()
        .map_err(|_| Fault::new("tmux returned invalid server PID"))?;
    if !socket.is_absolute() {
        return Err(Fault::new("tmux returned invalid socket path"));
    }
    if matches!(host, Host::Tmux { server: Some(expected), .. } if *expected != server) {
        return Err(Fault::new("tmux server identity changed"));
    }
    Ok(Host::Tmux {
        socket: Some(socket),
        server: Some(server),
    })
}

fn verify(host: &Host) -> Outcome<()> {
    if let Host::Tmux {
        server: Some(server),
        ..
    } = host
    {
        let observed = output(host.command().args(["display-message", "-p", "#{pid}"]))?;
        if observed.trim().parse::<u64>().ok() != Some(*server) {
            return Err(Fault::new("tmux server identity changed"));
        }
    }
    Ok(())
}
