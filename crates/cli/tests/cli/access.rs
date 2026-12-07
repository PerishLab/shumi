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
