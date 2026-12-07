use super::support::{Fixture, decode, reject};

#[test]
fn completeness() {
    let fixture = Fixture::new();
    for field in ["when", "prefer", "unless"] {
        let flag = format!("--{field}");
        let mut command = fixture.command();
        command.args(["canon", "add", "--scope", "global"]);
        for name in ["--when", "--prefer", "--unless"] {
            command.args([name, if name == flag { " " } else { "content" }]);
        }
        reject(&mut command, field);
    }
    reject(
        fixture.command().args([
            "canon",
            "add",
            "--scope",
            "topic",
            "--when",
            "same",
            "--prefer",
            "left",
            "--unless",
            "different",
        ]),
        "topic must not be blank",
    );
    let rule = fixture.run(&[
        "canon",
        "add",
        "--scope",
        "topic",
        "--topic",
        "layout",
        "--when",
        "same",
        "--prefer",
        "left",
        "--unless",
        "different",
        "--ttl",
        "24h",
        "--origin",
        "issue#1",
    ]);
    let id = rule["id"].to_string();
    reject(
        fixture
            .command()
            .args(["canon", "amend", &id, "--unless", " "]),
        "unless",
    );
    assert_eq!(
        fixture.run(&["canon", "list", "--scope", "topic"])[0]["unless"],
        "different"
    );
    assert_eq!(
        fixture.run(&["canon", "amend", &id, "--prefer", "right"])["prefer"],
        "right"
    );
    assert_eq!(
        fixture.run(&["canon", "list", "--scope", "global"]),
        serde_json::json!([])
    );
}

#[test]
fn standing() {
    let fixture = Fixture::new();
    let lease = fixture.spawn("alpha", "agy", None);
    let inquiry = fixture.ask("alpha", &lease)["id"].to_string();
    let retired = rule(&fixture, "24h");
    let sunk = rule(&fixture, "7d");
    let expired = rule(&fixture, "0s");
    fixture.run(&["canon", "retire", &retired]);
    fixture.run(&["canon", "retire", &sunk, "--sunk", "repository#contract"]);
    for id in [retired, sunk, expired] {
        reject(
            fixture
                .command()
                .args(["decide", &inquiry, "--choice", "left", "--by-canon", &id]),
            "precedent is missing, expired, retired, or sunk",
        );
    }
    assert_eq!(fixture.run(&["canon", "list"]), serde_json::json!([]));
    assert_eq!(
        fixture
            .run(&["canon", "list", "--all"])
            .as_array()
            .unwrap()
            .len(),
        3
    );
    assert_eq!(fixture.run(&["pending"])[0]["id"].to_string(), inquiry);
    let active = rule(&fixture, "3600s");
    let ruling = fixture.run(&[
        "decide",
        &inquiry,
        "--choice",
        "left",
        "--by-canon",
        &active,
    ]);
    assert_eq!(ruling["by"], "canon");
    assert_eq!(ruling["delivery"], "unsent");
    assert_eq!(ruling["precedent"]["prefer"], "left");
    fixture.run(&["canon", "amend", &active, "--prefer", "right"]);
    assert_eq!(
        fixture.run(&["rulings", "--by", "canon"])[0]["precedent"]["prefer"],
        "left"
    );
    let receipt = decode(
        fixture
            .peer("alpha", &lease)
            .args(["receipt", &inquiry])
            .output()
            .unwrap(),
    );
    assert_eq!(receipt[0]["by"], "canon");
    assert!(receipt[0].get("precedent").is_none());
}

fn rule(fixture: &Fixture, ttl: &str) -> String {
    fixture.run(&[
        "canon",
        "add",
        "--scope",
        "global",
        "--when",
        "same",
        "--prefer",
        "left",
        "--unless",
        "different",
        "--ttl",
        ttl,
    ])["id"]
        .to_string()
}
