use serde_json::Value;
use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
};
#[cfg(unix)]
use std::{path::Path, thread, time::Duration};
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
            .env("HOME", path)
            .env("USERPROFILE", path)
            .env("SHUMI_HOME", self.home())
            .env_remove("SHUMI_ROLE")
            .env_remove("SHUMI_SEAT")
            .env_remove("SHUMI_LEASE")
            .env_remove("HANLIN_DEPTH")
            .env_remove("ANTIGRAVITY_CONVERSATION_ID")
            .env_remove("ANTIGRAVITY_LS_ADDRESS")
            .env_remove("ANTIGRAVITY_CSRF_TOKEN")
            .env_remove("ANTIGRAVITY_AGENTAPI_EXE")
            .env_remove("ANTIGRAVITY_AGENT")
            .env_remove("CODEX_THREAD_ID")
            .env_remove("CLAUDE_SESSION_ID")
            .env_remove("SHUMI_RUNTIME")
            .env_remove("CODEX_HOME")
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

    pub fn connect(&self) {
        decode(
            self.command()
                .env("ANTIGRAVITY_CONVERSATION_ID", "steward")
                .env("ANTIGRAVITY_LS_ADDRESS", "ls.example:9")
                .env("ANTIGRAVITY_CSRF_TOKEN", "csrf-secret")
                .arg("checkin")
                .output()
                .unwrap(),
        );
    }

    pub fn request(&self, seat: &str, lease: &str) -> Value {
        decode(
            self.peer(seat, lease)
                .env("ANTIGRAVITY_LS_ADDRESS", "peer.example:1")
                .env("ANTIGRAVITY_CSRF_TOKEN", "peer-token")
                .args([
                    "ask",
                    "--summary",
                    "choose",
                    "--option",
                    "left",
                    "--option",
                    "right",
                    "--recommend",
                    "left",
                ])
                .output()
                .unwrap(),
        )
    }

    #[cfg(unix)]
    pub fn server(&self) -> Option<Server> {
        let binary = locate()?;
        let dest = self.directory.path().join("tmux");
        fs::remove_file(&dest).unwrap();
        std::os::unix::fs::symlink(&binary, &dest).unwrap();
        let socket = self.directory.path().join("socket");
        let path = format!("{}:/usr/bin:/bin", self.directory.path().display());
        let mut command = leak(Command::new(&binary));
        let status = command
            .env("PATH", path)
            .env("HOME", self.directory.path())
            .env_remove("TMUX")
            .env_remove("ANTIGRAVITY_AGENTAPI_EXE")
            .arg("-S")
            .arg(&socket)
            .args([
                "-f",
                "/dev/null",
                "new-session",
                "-d",
                "-s",
                "shumi",
                "sleep",
                "60",
            ])
            .status()
            .unwrap();
        assert!(status.success());
        Some(Server {
            process: pid(&binary, &socket),
            binary,
            socket,
        })
    }

    #[cfg(unix)]
    pub fn attach(&self, host: &Server) -> String {
        decode(
            leak(self.command())
                .env(
                    "TMUX",
                    format!("{},{},0", host.socket.display(), host.process),
                )
                .args([
                    "spawn",
                    "--mux",
                    "tmux",
                    "--seat",
                    "alpha",
                    "--runtime",
                    "codex",
                    "--cwd",
                ])
                .arg(self.directory.path())
                .args(["--brief", "review"])
                .output()
                .unwrap(),
        )["lease"]["token"]
            .to_string()
    }

    #[cfg(unix)]
    pub fn until(&self, path: &Path) {
        for _ in 0..100 {
            if path.exists() {
                return;
            }
            thread::sleep(Duration::from_millis(100));
        }
        panic!("{}", self.run(&["inspect", "alpha"]));
    }
}

#[cfg(unix)]
pub struct Server {
    binary: PathBuf,
    socket: PathBuf,
    process: String,
}

#[cfg(unix)]
impl Drop for Server {
    fn drop(&mut self) {
        let _ = Command::new(&self.binary)
            .arg("-S")
            .arg(&self.socket)
            .arg("kill-server")
            .output();
    }
}

#[cfg(unix)]
fn locate() -> Option<PathBuf> {
    let name = format!("tmux{}", std::env::consts::EXE_SUFFIX);
    let search = std::env::var_os("PATH")?;
    std::env::split_paths(&search)
        .map(|directory| directory.join(&name))
        .find(|path| path.is_file())
}

#[cfg(unix)]
fn pid(binary: &Path, socket: &Path) -> String {
    let output = Command::new(binary)
        .arg("-S")
        .arg(socket)
        .args(["display-message", "-p", "#{pid}"])
        .output()
        .unwrap();
    assert!(output.status.success());
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}

#[cfg(unix)]
fn leak(mut command: Command) -> Command {
    command
        .env("HANLIN_DEPTH", "9")
        .env("ANTIGRAVITY_CONVERSATION_ID", "steward")
        .env("ANTIGRAVITY_LS_ADDRESS", "ls.example:9")
        .env("ANTIGRAVITY_CSRF_TOKEN", "csrf-secret")
        .env("ANTIGRAVITY_AGENT", "1")
        .env("CODEX_THREAD_ID", "leaked")
        .env("CLAUDE_SESSION_ID", "leaked")
        .env("SHUMI_RUNTIME", "agy");
    command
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
