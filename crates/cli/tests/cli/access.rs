use super::support::{Fixture, decode, reject};

#[test]
fn isolation() {
    let fixture = Fixture::new();
    let lease = fixture.spawn("alpha", "agy", None);
    let commands: &[&[&str]] = &[
        &[],
        &["canon", "list"],
        &["canon", "amend", "1"],
        &[
            "spawn",
            "--seat",
            "other",
            "--mux",
            "tmux",
            "--runtime",
            "agy",
            "--cwd",
            ".",
            "--brief",
            "brief",
        ],
        &["decide", "1", "--choice", "left", "--by-human"],
        &["status"],
        &["rulings"],
        &["retire", "alpha"],
        &["inspect", "alpha"],
        &["pending"],
        &["wake", "alpha", "--message", "hello"],
        &["skill", "status"],
        &["override", "1", "--choice", "left", "--directive", "change"],
    ];
    for command in commands {
        reject(
            fixture.peer("alpha", &lease).args(*command),
            "requires the steward role",
        );
    }
    reject(
        fixture.command().env("SHUMI_ROLE", "other").arg("status"),
        "invalid SHUMI_ROLE",
    );
    reject(
        fixture.command().env("SHUMI_ROLE", "peer").arg("receipt"),
        "requires SHUMI_SEAT",
    );
    reject(fixture.command().arg("receipt"), "requires the peer role");
}

#[test]
fn leases() {
    let fixture = Fixture::new();
    let alpha = fixture.spawn("alpha", "agy", None);
    let beta = fixture.spawn("beta", "agy", None);
    let inquiry = fixture.ask("alpha", &alpha)["id"].to_string();
    reject(
        fixture.peer("beta", &beta).args(["receipt", &inquiry]),
        "unavailable to this seat",
    );
    reject(
        fixture.peer("alpha", &beta).arg("receipt"),
        "peer lease is invalid",
    );
    fixture.run(&["retire", "alpha", "--keep-window"]);
    assert_eq!(fixture.run(&["pending"]), serde_json::json!([]));
    reject(
        fixture.peer("alpha", &alpha).args(["receipt", &inquiry]),
        "peer lease is invalid",
    );
    reject(
        fixture
            .command()
            .args(["decide", &inquiry, "--choice", "left", "--by-human"]),
        "requires a pending inquiry",
    );
    let lease = fixture.spawn("alpha", "agy", None);
    assert!(lease.parse::<u64>().unwrap() > beta.parse::<u64>().unwrap());
    reject(
        fixture.peer("alpha", &alpha).arg("receipt"),
        "peer lease is invalid",
    );
    reject(
        fixture.peer("alpha", &lease).args(["receipt", &inquiry]),
        "unavailable to this seat",
    );
}

#[test]
fn confirmation() {
    let fixture = Fixture::new();
    let lease = fixture.spawn("alpha", "codex", None);
    reject(
        fixture
            .command()
            .args(["wake", "alpha", "--message", "hello"]),
        "no confirmed runtime session",
    );
    reject(
        fixture.peer("alpha", &lease).arg("checkin"),
        "requires a runtime session ID",
    );
    decode(
        fixture
            .peer("alpha", &lease)
            .env("CODEX_THREAD_ID", "confirmed")
            .arg("checkin")
            .output()
            .unwrap(),
    );
    assert_eq!(fixture.run(&["status"])[0]["session"], "confirmed");
}

#[test]
fn steward() {
    let fixture = Fixture::new();
    decode(
        fixture
            .command()
            .env("ANTIGRAVITY_CONVERSATION_ID", "convo")
            .env("ANTIGRAVITY_LS_ADDRESS", "ls.example:9")
            .env("ANTIGRAVITY_CSRF_TOKEN", "csrf-secret")
            .arg("checkin")
            .output()
            .unwrap(),
    );
    let ledger = record(&fixture);
    assert_eq!(ledger["steward"]["runtime"], "agy");
    assert_eq!(ledger["steward"]["session"], "convo");
    assert_eq!(ledger["steward"]["address"], "ls.example:9");
    assert_eq!(ledger["steward"]["token"], "csrf-secret");
}

#[test]
fn binding() {
    let fixture = Fixture::new();
    decode(
        fixture
            .command()
            .env("SHUMI_RUNTIME", "codex")
            .env("CODEX_THREAD_ID", "thread")
            .env("CODEX_HOME", "/tmp/codex")
            .arg("checkin")
            .output()
            .unwrap(),
    );
    let ledger = record(&fixture);
    assert_eq!(ledger["steward"]["runtime"], "codex");
    assert_eq!(ledger["steward"]["session"], "thread");
    assert_eq!(ledger["steward"]["address"], "/tmp/codex");
    reject(
        fixture
            .command()
            .env("SHUMI_RUNTIME", "other")
            .arg("checkin"),
        "invalid SHUMI_RUNTIME",
    );
}

#[test]
fn claude() {
    let fixture = Fixture::new();
    decode(
        fixture
            .command()
            .env("CLAUDE_SESSION_ID", "claude-steward")
            .arg("checkin")
            .output()
            .unwrap(),
    );
    assert_eq!(record(&fixture)["steward"]["runtime"], "claude");
    assert_eq!(record(&fixture)["steward"]["session"], "claude-steward");
    let lease = fixture.spawn("alpha", "claude", None);
    decode(
        fixture
            .peer("alpha", &lease)
            .env("CLAUDE_SESSION_ID", "claude-peer")
            .arg("checkin")
            .output()
            .unwrap(),
    );
    assert_eq!(fixture.run(&["status"])[0]["session"], "claude-peer");
}

#[test]
fn absence() {
    let fixture = Fixture::new();
    let version = fixture.command().arg("--version").output().unwrap();
    assert!(version.status.success());
    assert_eq!(String::from_utf8_lossy(&version.stdout), "shumi v0.0.0\n");
    reject(
        fixture.command().arg("checkin"),
        "checkin requires an active runtime or prior steward binding",
    );
    reject(
        fixture.command().env("SHUMI_RUNTIME", "agy").arg("checkin"),
        "checkin requires a runtime session ID",
    );
}

fn record(fixture: &Fixture) -> serde_json::Value {
    serde_json::from_slice(&std::fs::read(fixture.home().join("ledger.json")).unwrap()).unwrap()
}

#[test]
fn concurrency() {
    let fixture = Fixture::new();
    let lease = fixture.spawn("alpha", "agy", None);
    let workers: Vec<_> = (0..8)
        .map(|index| {
            fixture
                .peer("alpha", &lease)
                .args([
                    "ask",
                    "--summary",
                    &format!("inquiry {index}"),
                    "--option",
                    "left",
                    "--option",
                    "right",
                    "--recommend",
                    "left",
                ])
                .stdout(std::process::Stdio::piped())
                .spawn()
                .unwrap()
        })
        .collect();
    let ids: std::collections::BTreeSet<_> = workers
        .into_iter()
        .map(|worker| {
            let inquiry = decode(worker.wait_with_output().unwrap());
            inquiry["id"].as_u64().unwrap()
        })
        .collect();
    let pending = fixture.run(&["pending"]);
    assert_eq!(ids.len(), 8);
    assert_eq!(pending.as_array().unwrap().len(), ids.len());
}
