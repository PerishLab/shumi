use serde_json::Value;
use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
};
use tempfile::TempDir;

const TMUX: &str = r#"#!/bin/sh
test "$1" = -S && shift 2
printf '%s\n' "$@" >> "$FIXTURE/log"
test -z "${HANLIN_DEPTH+x}" || exit 9
case "$1" in
display-message)
case "$3" in
*socket_path*) printf '/fixture/tmux\n123\n' ;;
*) printf '123\n' ;;
esac
;;
new-window) printf '@12:%%34\n' ;;
list-panes) printf '@12:%%34:0\n@18:%%35:1\n' ;;
capture-pane) printf 'window snapshot\n' ;;
kill-window) test "$2" = -t && test "$3" = @12 ;;
*) exit 8 ;;
esac
"#;

pub struct Fixture {
    pub directory: TempDir,
}

impl Fixture {
    pub fn new() -> Self {
        let directory = tempfile::tempdir().unwrap();
        let fixture = Self { directory };
        fixture.executable("tmux", TMUX);
        fixture
    }

    pub fn executable(&self, name: &str, script: &str) {
        plumb::testing::executable(&self.directory.path().join(name), script);
    }

    pub fn command(&self) -> Command {
        let path = self.directory.path();
        let mut command = Command::new(env!("CARGO_BIN_EXE_shumi"));
        command
            .env("PATH", format!("{}:/usr/bin:/bin", path.display()))
            .env("FIXTURE", path)
            .env("SHUMI_HOME", self.home())
            .env_remove("SHUMI_ROLE")
            .env_remove("SHUMI_SEAT")
            .env_remove("SHUMI_LEASE")
            .env_remove("ANTIGRAVITY_CONVERSATION_ID")
            .env_remove("CODEX_THREAD_ID")
            .env_remove("TMUX")
            .env_remove("BAGUA_SOCKET")
            .env_remove("BAGUA_SESSION")
            .arg("--json");
        command
    }

    pub fn home(&self) -> PathBuf {
        self.directory.path().join("home")
    }

    pub fn run(&self, args: &[&str]) -> Value {
        decode(self.command().args(args).output().unwrap())
    }

    pub fn spawn(&self, seat: &str, runtime: &str, session: Option<&str>) -> String {
        let mut command = self.command();
        command
            .args([
                "spawn",
                "--mux",
                "tmux",
                "--seat",
                seat,
                "--runtime",
                runtime,
                "--cwd",
            ])
            .arg(self.directory.path())
            .args(["--brief", "review the draft"]);
        if let Some(session) = session {
            command.args(["--session", session]);
        }
        decode(command.output().unwrap())["lease"]["token"].to_string()
    }

    pub fn peer(&self, seat: &str, lease: &str) -> Command {
        let mut command = self.command();
        command
            .env("SHUMI_ROLE", "peer")
            .env("SHUMI_SEAT", seat)
            .env("SHUMI_LEASE", lease);
        command
    }

    pub fn ask(&self, seat: &str, lease: &str) -> Value {
        decode(
            self.peer(seat, lease)
                .args([
                    "ask",
                    "--summary",
                    "choose",
                    "--option",
                    "left=Use left",
                    "--option",
                    "right=Use right",
                    "--recommend",
                    "left",
                    "--evidence",
                    "issue#1",
                ])
                .output()
                .unwrap(),
        )
    }

    pub fn log(&self) -> String {
        fs::read_to_string(self.directory.path().join("log")).unwrap()
    }
}

pub fn decode(output: Output) -> Value {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

pub fn reject(command: &mut Command, expected: &str) {
    let output = command.output().unwrap();
    assert!(
        !output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stdout)
    );
    assert!(
        String::from_utf8_lossy(&output.stderr).contains(expected),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}
