use super::support::{Fixture, decode, reject};

const BAGUA: &str = r#"#!/bin/sh
test "$1" = --socket && shift 2
printf '%s\n' "$@" >> "$FIXTURE/log"
test -z "${HANLIN_DEPTH+x}" || exit 9
case "$1" in
status) printf '%s\n' '{"Status":{"request":1,"state":{"instance":[1,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0]}}}' ;;
window)
test "$2" = 11 || exit 5
if test -f "$FIXTURE/busy"; then
    echo '{"error":"busy"}' >&2
    exit 1
fi
printf '%s\n' '{"Reply":{"request":4,"result":{"Ok":{"Applied":{"Workspace":{"Changed":{"created":[{"Window":22},{"Pane":33}]}}}}}}}'
printf '%s\n' '{"Finished":{"request":4,"result":{"Ok":null}}}'
;;
new)
printf '%s\n' '{"Reply":{"request":1,"result":{"Ok":{"Applied":{"Workspace":{"Changed":{"created":[{"Session":44},{"Window":22},{"Pane":33}]}}}}}}}'
;;
rename) test "$2" = window && test "$3" = 22 ;;
start) test "$2" = 33 ;;
list)
printf '%s\n' '{"Reply":{"request":1,"result":{"Ok":{"Applied":{"Workspace":{"Snapshot":{"sessions":[{"id":11,"windows":{"22":{"id":22,"panes":{"33":{"id":33,"state":"Running"}}}}}]}}}}}}}'
;;
inspect) printf 'bagua snapshot\n' ;;
close) test "$2" = window && test "$3" = 22 ;;
*) exit 8 ;;
esac
"#;

#[test]
fn detection() {
    let fixture = Fixture::new();
    reject(
        fixture.command().args(["--bind", "--resume", "steward"]),
        "select --mux",
    );
    reject(
        fixture
            .command()
            .env("TMUX", "socket")
            .env("BAGUA_SOCKET", "/bagua")
            .args(["--bind", "--resume", "steward"]),
        "select --mux",
    );
    decode(
        fixture
            .command()
            .env("TMUX", "socket")
            .args(["--bind", "--resume", "steward"])
            .output()
            .unwrap(),
    );
    decode(
        fixture
            .command()
            .env("TMUX", "socket")
            .env("BAGUA_SOCKET", "/bagua")
            .args(["--mux", "tmux", "--bind", "--resume", "steward"])
            .output()
            .unwrap(),
    );
}

#[test]
fn window() {
    let fixture = Fixture::new();
    let output = fixture
        .command()
        .env("HANLIN_DEPTH", "9")
        .args([
            "spawn",
            "--seat",
            "alpha",
            "--runtime",
            "agy",
            "--cwd",
            ".",
            "--mux",
            "tmux",
            "--brief",
            "question; `echo literal`",
        ])
        .output()
        .unwrap();
    let seat = decode(output);
    assert_eq!(seat["handle"]["window"], "@12");
    assert_eq!(seat["handle"]["pane"], "%34");
    assert_eq!(fixture.run(&["status"])[0]["live"], true);
    assert_eq!(
        fixture.run(&["inspect", "alpha", "--lines", "3"])["screen"],
        "window snapshot\n"
    );
    fixture.run(&["retire", "alpha"]);
    let log = fixture.log();
    assert!(log.contains("new-window\n-d\n-P\n-F\n#{window_id}:#{pane_id}\n"));
    assert!(log.contains("--\nenv\n-u\nHANLIN_DEPTH\n-u\nANTIGRAVITY_CONVERSATION_ID\n-u\nANTIGRAVITY_LS_ADDRESS\n-u\nANTIGRAVITY_CSRF_TOKEN\n-u\nANTIGRAVITY_AGENT\n-u\nCODEX_THREAD_ID\n-u\nCLAUDE_SESSION_ID\n-u\nSHUMI_RUNTIME\nagy\n--prompt-interactive\n"));
    assert!(log.contains("SHUMI_ROLE=peer\n"));
    assert!(log.contains("SHUMI_SEAT=alpha\n"));
    assert!(log.contains("SHUMI_LEASE=1\n"));
    assert!(log.contains("SHUMI_HOME="));
    assert!(log.contains("question; `echo literal`"));
    assert!(log.contains("list-panes\n-a\n-F\n#{window_id}:#{pane_id}:#{pane_dead}\n"));
    assert!(log.contains("capture-pane\n-p\n-t\n%34\n-S\n-3\n"));
    assert!(log.contains("kill-window\n-t\n@12\n"));
    assert!(!log.contains("send-keys"));
}

#[test]
fn workspace() {
    let fixture = Fixture::new();
    fixture.executable("bagua", BAGUA);
    fixture.executable("codex", "#!/bin/sh\nexit 0\n");
    let output = fixture
        .command()
        .env("BAGUA_SOCKET", "/bagua")
        .env("BAGUA_SESSION", "11")
        .env("HANLIN_DEPTH", "9")
        .args([
            "spawn",
            "--seat",
            "alpha",
            "--runtime",
            "codex",
            "--cwd",
            ".",
            "--brief",
            "draft",
        ])
        .output()
        .unwrap();
    let seat = decode(output);
    assert_eq!(seat["handle"]["window"], 22);
    assert_eq!(seat["handle"]["pane"], 33);
    assert_eq!(seat["handle"]["session"], 11);
    assert_eq!(fixture.run(&["status"])[0]["live"], true);
    assert_eq!(
        fixture.run(&["inspect", "alpha"])["screen"],
        "bagua snapshot"
    );
    fixture.run(&["retire", "alpha"]);
    let log = fixture.log();
    assert!(log.contains("window\n11\n--control\n11\n--json\n"));
    assert!(log.contains("rename\nwindow\n22\nalpha\n"));
    assert!(log.contains("start\n33\n--control\n11\n--cwd\n"));
    let executable = fixture.directory.path().join("codex");
    assert!(log.contains(&format!("--executable\n{}\n", executable.display())));
    assert!(log.contains("--env\nSHUMI_ROLE=peer\n"));
    assert!(!log.contains("HANLIN_DEPTH"));
    assert!(log.contains("inspect\n33\n--session\n11\n--text\n"));
    assert!(log.contains("close\nwindow\n22\n--control\n11\n--json\n"));
}

#[test]
fn background() {
    let fixture = Fixture::new();
    fixture.executable("bagua", BAGUA);
    fixture.executable("codex", "#!/bin/sh\nexit 0\n");
    std::fs::write(fixture.directory.path().join("busy"), "").unwrap();
    let output = fixture
        .command()
        .env("BAGUA_SOCKET", "/bagua")
        .env("BAGUA_SESSION", "11")
        .args([
            "spawn",
            "--seat",
            "alpha",
            "--runtime",
            "codex",
            "--cwd",
            ".",
            "--brief",
            "draft",
        ])
        .output()
        .unwrap();
    let seat = decode(output);
    assert_eq!(seat["handle"]["session"], 44);
    fixture.run(&["retire", "alpha"]);
    let log = fixture.log();
    assert!(log.contains("new\n--json\n"));
    assert!(log.contains("start\n33\n--control\n44\n"));
    assert!(log.contains("close\nwindow\n22\n--control\n44\n"));
    assert!(!log.contains("--take"));
}

const RELAY: &str = r#"#!/bin/sh
test "$ANTIGRAVITY_LS_ADDRESS" = "ls.example:9" || exit 8
test "$ANTIGRAVITY_CSRF_TOKEN" = "csrf-secret" || exit 8
exit 0
"#;

const PEER: &str = r#"#!/bin/sh
if test "$1" = queue; then
test "$3" = confirmed || exit 8
exit 0
fi
for key in HANLIN_DEPTH ANTIGRAVITY_CONVERSATION_ID ANTIGRAVITY_LS_ADDRESS ANTIGRAVITY_CSRF_TOKEN ANTIGRAVITY_AGENT CODEX_THREAD_ID CLAUDE_SESSION_ID SHUMI_RUNTIME; do
eval "test -z \"\${$key+x}\"" || exit 9
done
unset ANTIGRAVITY_AGENTAPI_EXE
"__BIN__" --json checkin --session confirmed || exit 11
"__BIN__" --json ask --summary choose --option left --option right --recommend left || exit 12
echo peer-ready
touch "$SHUMI_HOME/ready"
sleep 60
"#;

#[cfg(unix)]
#[test]
fn lifecycle() {
    let fixture = Fixture::new();
    let Some(host) = fixture.server() else {
        return;
    };
    fixture.executable("agentapi", RELAY);
    fixture.executable(
        "codex",
        &PEER.replace("__BIN__", env!("CARGO_BIN_EXE_shumi")),
    );
    fixture.connect();
    let lease = fixture.attach(&host);
    assert_eq!(fixture.run(&["status"])[0]["live"], true);
    fixture.until(&fixture.home().join("ready"));
    assert!(
        fixture.run(&["inspect", "alpha"])["screen"]
            .as_str()
            .unwrap()
            .contains("peer-ready")
    );
    let inquiry = fixture.run(&["pending"])[0]["id"].to_string();
    assert_eq!(fixture.run(&["pending"])[0]["delivery"], "delivered");
    assert_eq!(
        fixture.run(&["decide", &inquiry, "--choice", "left", "--by-human"])["delivery"],
        "delivered"
    );
    let receipt = decode(
        fixture
            .peer("alpha", &lease)
            .args(["receipt", &inquiry])
            .output()
            .unwrap(),
    );
    assert_eq!(receipt[0]["choice"], "left");
    fixture.run(&["retire", "alpha"]);
    assert_eq!(fixture.run(&["status"])[0]["live"], false);
}
