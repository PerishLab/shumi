use super::support::{Fixture, decode, reject};

const AGENT: &str = r#"#!/bin/sh
test "$1" = send-message && test "$2" = --title && test "$3" = Shumi || exit 8
grep -q '"state": "pending"' "$SHUMI_HOME/ledger.json" || exit 9
grep -q '"unknown"' "$SHUMI_HOME/ledger.json" || exit 9
case "$4" in
steward) exit 0 ;;
ambiguous) echo 'broken pipe' >&2; exit 1 ;;
refusal) echo 'recipient rejected' >&2; exit 1 ;;
esac
exit 8
"#;

const AGY: &str = r#"#!/bin/sh
test "$1" = agentapi && test "$2" = send-message && test "$5" = steward || exit 8
exit 0
"#;

const CODEX: &str = r#"#!/bin/sh
test "$1" = queue && test "$2" = --thread && test "$3" = confirmed && test "$4" = --message && test "$6" = --resume || exit 8
grep -q '"state": "settled"' "$SHUMI_HOME/ledger.json" || exit 9
grep -q '"unknown"' "$SHUMI_HOME/ledger.json" || exit 9
case "$5" in
manual) echo 'recipient rejected' >&2; exit 1 ;;
uncertain) echo 'warning: resume failed' >&2; exit 0 ;;
slow) exec sleep 6 ;;
*) exit 0 ;;
esac
"#;

#[test]
fn threshold() {
    let fixture = Fixture::new();
    let lease = fixture.spawn("alpha", "agy", None);
    let invalid: &[(&[&str], &str)] = &[
        (
            &[
                "--summary",
                " ",
                "--option",
                "left",
                "--option",
                "right",
                "--recommend",
                "left",
            ],
            "summary",
        ),
        (
            &[
                "--summary",
                "choose",
                "--option",
                "left",
                "--recommend",
                "left",
            ],
            "at least two",
        ),
        (
            &[
                "--summary",
                "choose",
                "--option",
                "left",
                "--option",
                "left=other",
                "--recommend",
                "left",
            ],
            "distinct",
        ),
        (
            &[
                "--summary",
                "choose",
                "--option",
                "left",
                "--option",
                "right",
                "--recommend",
                "missing",
            ],
            "recommendation",
        ),
        (
            &[
                "--summary",
                "choose",
                "--option",
                "left=same",
                "--option",
                "right=same",
                "--recommend",
                "left",
            ],
            "distinct",
        ),
    ];
    for (args, error) in invalid {
        reject(fixture.peer("alpha", &lease).arg("ask").args(*args), error);
    }
    assert_eq!(fixture.run(&["pending"]), serde_json::json!([]));
    let inquiry = fixture.ask("alpha", &lease);
    assert_eq!(inquiry["delivery"], "unsent");
    assert_eq!(inquiry["evidence"][0], "issue#1");
    assert_eq!(fixture.run(&["pending"])[0], inquiry);
}

#[test]
fn agent() {
    let fixture = Fixture::new();
    fixture.executable("agentapi", AGENT);
    let lease = fixture.spawn("alpha", "agy", None);
    for (target, delivery) in [
        ("steward", "delivered"),
        ("ambiguous", "unknown"),
        ("refusal", "failed"),
    ] {
        fixture.run(&[
            "--mux",
            "tmux",
            "--runtime",
            "agy",
            "--bind",
            "--resume",
            target,
        ]);
        assert_eq!(fixture.ask("alpha", &lease)["delivery"], delivery);
    }
    let pending = fixture.run(&["pending"]);
    assert_eq!(pending[0]["delivery"], "delivered");
    assert_eq!(pending[1]["delivery"], "unknown");
    assert_eq!(pending[2]["delivery"], "failed");
}

#[test]
fn fallback() {
    let fixture = Fixture::new();
    fixture.executable("agy", AGY);
    fixture.run(&["--mux", "tmux", "--bind", "--resume", "steward"]);
    let lease = fixture.spawn("alpha", "agy", None);
    assert_eq!(fixture.ask("alpha", &lease)["delivery"], "delivered");
}

#[test]
fn correction() {
    let fixture = Fixture::new();
    fixture.executable("codex", CODEX);
    let lease = fixture.spawn("alpha", "codex", Some("confirmed"));
    let inquiry = fixture.ask("alpha", &lease)["id"].to_string();
    reject(
        fixture
            .command()
            .args(["decide", &inquiry, "--choice", "missing", "--by-human"]),
        "choice does not match",
    );
    reject(
        fixture
            .command()
            .args(["decide", &inquiry, "--choice", "left"]),
        "required",
    );
    reject(
        fixture.command().args([
            "decide",
            &inquiry,
            "--choice",
            "left",
            "--by-human",
            "--by-canon",
            "1",
        ]),
        "cannot be used",
    );
    let ruling = fixture.run(&["decide", &inquiry, "--choice", "left", "--by-human"]);
    assert_eq!(ruling["delivery"], "delivered");
    let replaced = fixture.run(&[
        "override",
        &inquiry,
        "--choice",
        "right",
        "--directive",
        "corrected",
    ]);
    assert_eq!(replaced["supersedes"], ruling["id"]);
    assert_eq!(replaced["delivery"], "delivered");
    let receipt = decode(
        fixture
            .peer("alpha", &lease)
            .args(["receipt", &inquiry])
            .output()
            .unwrap(),
    );
    assert_eq!(receipt.as_array().unwrap().len(), 1);
    assert_eq!(receipt[0]["choice"], "right");
    assert_eq!(receipt[0]["directive"], "corrected");
    assert_eq!(receipt[0]["by"], "override");
    assert_eq!(fixture.run(&["rulings", "--limit", "1"])[0], replaced);
    assert_eq!(fixture.run(&["rulings", "--by", "human"])[0], ruling);
    assert_eq!(
        fixture.run(&["wake", "alpha", "--message", "manual"])["delivery"],
        "failed"
    );
    assert_eq!(
        fixture.run(&["wake", "alpha", "--message", "uncertain"])["delivery"],
        "unknown"
    );
    assert_eq!(
        fixture.run(&["wake", "alpha", "--message", "slow"])["delivery"],
        "unknown"
    );
}

const PROBE: &str = r#"#!/bin/sh
printf '%s\n' "$ANTIGRAVITY_LS_ADDRESS" "$ANTIGRAVITY_CSRF_TOKEN" "$@" > "$FIXTURE/probe"
case " $* " in
*" send-message "*) ;;
*) exit 8 ;;
esac
test "$ANTIGRAVITY_LS_ADDRESS" = "ls.example:9" || exit 8
test "$ANTIGRAVITY_CSRF_TOKEN" = "csrf-secret" || exit 8
exit 0
"#;

#[test]
fn forward() {
    let fixture = Fixture::new();
    fixture.executable("agentapi", PROBE);
    fixture.connect();
    let lease = fixture.spawn("alpha", "agy", None);
    assert_eq!(fixture.request("alpha", &lease)["delivery"], "delivered");
    let probe = std::fs::read_to_string(fixture.directory.path().join("probe")).unwrap();
    assert!(probe.starts_with("ls.example:9\ncsrf-secret\n"));
}

#[test]
fn install() {
    let fixture = Fixture::new();
    let path = fixture
        .directory
        .path()
        .join(".gemini/antigravity-cli/bin/agentapi");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    plumb::testing::executable(&path, PROBE);
    fixture.connect();
    let lease = fixture.spawn("alpha", "agy", None);
    assert_eq!(fixture.request("alpha", &lease)["delivery"], "delivered");
}

#[test]
fn wrapper() {
    let fixture = Fixture::new();
    fixture.executable("runner", PROBE);
    fixture.connect();
    let lease = fixture.spawn("alpha", "agy", None);
    let runner = fixture.directory.path().join("runner");
    assert_eq!(
        decode(
            fixture
                .peer("alpha", &lease)
                .env("ANTIGRAVITY_AGENTAPI_EXE", &runner)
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
        )["delivery"],
        "delivered"
    );
    let probe = std::fs::read_to_string(fixture.directory.path().join("probe")).unwrap();
    assert!(probe.contains("agentapi\nsend-message\n"));
}

#[test]
fn unsent() {
    let fixture = Fixture::new();
    let lease = fixture.spawn("alpha", "claude", None);
    decode(
        fixture
            .peer("alpha", &lease)
            .env("CLAUDE_SESSION_ID", "session")
            .arg("checkin")
            .output()
            .unwrap(),
    );
    let inquiry = fixture.ask("alpha", &lease);
    assert_eq!(inquiry["delivery"], "unsent");
    let ruling = fixture.run(&[
        "decide",
        &inquiry["id"].to_string(),
        "--choice",
        "left",
        "--by-human",
    ]);
    assert_eq!(ruling["delivery"], "unsent");
    let receipt = decode(
        fixture
            .peer("alpha", &lease)
            .args(["receipt", &inquiry["id"].to_string()])
            .output()
            .unwrap(),
    );
    assert_eq!(receipt[0]["choice"], "left");
}
