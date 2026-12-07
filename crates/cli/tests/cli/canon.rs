use super::support::{Fixture, decode, reject};
use serde_json::Value;

struct Case(Fixture);

impl Case {
    fn new() -> Self {
        Self(Fixture::new())
    }

    fn add(&self, scope: &str, terms: [&str; 3], extra: &[&str]) -> Value {
        let mut args = vec![
            "canon", "add", "--scope", scope, "--when", terms[0], "--prefer", terms[1], "--unless",
            terms[2],
        ];
        args.extend_from_slice(extra);
        self.0.run(&args)
    }

    fn rule(&self, ttl: &str) -> String {
        self.add("global", ["same", "left", "different"], &["--ttl", ttl])["id"].to_string()
    }

    fn ask(&self, lease: &str, summary: &str, topic: Option<&str>) -> Value {
        let mut command = self.0.peer("alpha", lease);
        command.args([
            "ask",
            "--summary",
            summary,
            "--option",
            "left=Use left",
            "--option",
            "right=Use right",
            "--recommend",
            "left",
            "--evidence",
            "issue#1",
        ]);
        if let Some(topic) = topic {
            command.args(["--topic", topic]);
        }
        decode(command.output().unwrap())
    }

    fn decide(&self, inquiry: &str, choice: &str, extra: &[&str]) -> std::process::Command {
        let mut command = self.0.command();
        command
            .args(["decide", inquiry, "--choice", choice])
            .args(extra);
        command
    }

    fn settle(&self, inquiry: &str, choice: &str, extra: &[&str]) -> Value {
        decode(self.decide(inquiry, choice, extra).output().unwrap())
    }
}

fn count(value: &Value) -> usize {
    value.as_array().unwrap().len()
}

#[test]
fn completeness() {
    let case = Case::new();
    for field in ["when", "prefer", "unless"] {
        let flag = format!("--{field}");
        let mut command = case.0.command();
        command.args(["canon", "add", "--scope", "global"]);
        for name in ["--when", "--prefer", "--unless"] {
            command.args([name, if name == flag { " " } else { "content" }]);
        }
        reject(&mut command, field);
    }
    let missing = [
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
    ];
    reject(case.0.command().args(missing), "topic must not be blank");
    let rule = case.add(
        "topic",
        ["same", "left", "different"],
        &["--topic", "layout", "--ttl", "24h", "--origin", "issue#1"],
    );
    let id = rule["id"].to_string();
    reject(
        case.0
            .command()
            .args(["canon", "amend", &id, "--unless", " "]),
        "unless",
    );
    assert_eq!(
        case.0.run(&["canon", "list", "--scope", "topic"])[0]["unless"],
        "different"
    );
    assert_eq!(
        case.0.run(&["canon", "amend", &id, "--prefer", "right"])["prefer"],
        "right"
    );
    assert_eq!(
        case.0.run(&["canon", "list", "--scope", "global"]),
        serde_json::json!([])
    );
}

#[test]
fn standing() {
    let case = Case::new();
    let lease = case.0.spawn("alpha", "agy", None);
    let inquiry = case.0.ask("alpha", &lease)["id"].to_string();
    let retired = case.rule("24h");
    let sunk = case.rule("7d");
    let expired = case.rule("0s");
    case.0.run(&["canon", "retire", &retired]);
    case.0
        .run(&["canon", "retire", &sunk, "--sunk", "repository#contract"]);
    for id in [retired, sunk, expired] {
        reject(
            &mut case.decide(&inquiry, "left", &["--by-canon", &id]),
            "precedent is missing, expired, retired, or sunk",
        );
    }
    assert_eq!(case.0.run(&["canon", "list"]), serde_json::json!([]));
    assert_eq!(count(&case.0.run(&["canon", "list", "--all"])), 3);
    assert_eq!(case.0.run(&["pending"])[0]["id"].to_string(), inquiry);
    let active = case.rule("3600s");
    let ruling = case.settle(&inquiry, "left", &["--by-canon", &active]);
    assert_eq!(ruling["by"], "canon");
    assert_eq!(ruling["delivery"], "unsent");
    assert_eq!(ruling["precedent"]["prefer"], "left");
    case.0
        .run(&["canon", "amend", &active, "--prefer", "right"]);
    assert_eq!(
        case.0.run(&["rulings", "--by", "canon"])[0]["precedent"]["prefer"],
        "left"
    );
    let receipt = decode(
        case.0
            .peer("alpha", &lease)
            .args(["receipt", &inquiry])
            .output()
            .unwrap(),
    );
    assert_eq!(receipt[0]["by"], "canon");
    assert!(receipt[0].get("precedent").is_none());
}

#[test]
fn triage() {
    let case = Case::new();
    let lease = case.0.spawn("alpha", "agy", None);
    let blank = [
        "ask",
        "--summary",
        "choose",
        "--topic",
        " ",
        "--option",
        "left=L",
        "--option",
        "right=R",
        "--recommend",
        "left",
    ];
    reject(
        case.0.peer("alpha", &lease).args(blank),
        "topic must not be blank",
    );
    case.ask(&lease, "choose cache layout", Some("layout"));
    case.ask(&lease, "security cache layout", Some("layout"));
    case.ask(&lease, "layout tuning", None);
    let global = case.add(
        "global",
        ["cache strategy", "left", "security or billing"],
        &["--ttl", "24h"],
    )["id"]
        .clone();
    let stage = case.add(
        "stage",
        ["release", "left", "breaking"],
        &["--topic", "layout", "--ttl", "24h"],
    )["id"]
        .clone();
    let topic = case.add(
        "topic",
        ["panels", "left", "migration"],
        &["--topic", "Layout", "--ttl", "24h"],
    )["id"]
        .clone();
    let retired =
        case.add("topic", ["panels", "left", "never"], &["--topic", "layout"])["id"].to_string();
    let sunk = case.add("global", ["cache", "left", "never"], &[])["id"].to_string();
    case.add(
        "topic",
        ["panels", "left", "never"],
        &["--topic", "layout", "--ttl", "0s"],
    );
    case.0.run(&["canon", "retire", &retired]);
    case.0
        .run(&["canon", "retire", &sunk, "--sunk", "repo#contract"]);
    let plain = case.0.run(&["pending"]);
    assert_eq!(plain.as_array().unwrap().len(), 3);
    assert_eq!(plain[0]["topic"], "layout");
    assert!(plain[2].get("topic").is_none());
    assert!(plain[0].get("matches").is_none());
    assert!(plain[0].get("escalate").is_none());
    let items = case.0.run(&["pending", "--triage"]);
    assert_eq!(items[0]["escalate"], false);
    assert_eq!(items[0]["matches"][0]["id"], topic);
    assert_eq!(items[0]["matches"][1]["id"], stage);
    assert_eq!(items[0]["matches"][2]["id"], global);
    assert_eq!(items[0]["matches"].as_array().unwrap().len(), 3);
    assert_eq!(items[1]["escalate"], true);
    assert_eq!(items[1]["matches"].as_array().unwrap().len(), 3);
    assert_eq!(items[2]["escalate"], false);
    assert_eq!(items[2]["matches"][0]["id"], topic);
    assert_eq!(items[2]["matches"][1]["id"], stage);
    assert_eq!(items[2]["matches"].as_array().unwrap().len(), 2);
}

#[test]
fn promote() {
    let case = Case::new();
    let lease = case.0.spawn("alpha", "agy", None);
    let existing = case.rule("24h");
    let first = case.ask(&lease, "cache layout", Some("layout"))["id"].to_string();
    let second = case.ask(&lease, "canary deploy", Some("deploy"))["id"].to_string();
    let third = case.ask(&lease, "plain choice", None)["id"].to_string();
    let draft = [
        "--promote",
        "global",
        "--when",
        "cache",
        "--prefer",
        "left",
        "--unless",
        "security",
    ];
    reject(
        &mut case.decide(&first, "left", &["--by-human", "--when", "cache"]),
        "promotion fields require --promote",
    );
    reject(
        case.decide(&first, "left", &["--by-canon", &existing])
            .args(draft),
        "--promote requires --by-human",
    );
    reject(
        case.decide(&first, "left", &["--by-human", "--promote", "topic"])
            .args(&draft[2..]),
        "topic must not be blank",
    );
    reject(
        case.decide(&first, "nope", &["--by-human"]).args(draft),
        "choice does not match an inquiry option",
    );
    assert_eq!(count(&case.0.run(&["canon", "list", "--all"])), 1);
    assert_eq!(case.0.run(&["pending"])[0]["id"].to_string(), first);
    let settled = decode(
        case.decide(&first, "left", &["--by-human"])
            .args(draft)
            .output()
            .unwrap(),
    );
    assert_eq!(settled["by"], "human");
    assert_eq!(settled["promoted"]["scope"], "global");
    assert_eq!(settled["promoted"]["origin"], format!("inquiry#{first}"));
    assert_eq!(settled["promoted"]["state"], "active");
    let custom = decode(
        case.decide(&second, "right", &["--by-human", "--promote", "topic"])
            .args(["--topic", "deploy", "--when", "canary", "--prefer", "right"])
            .args(["--unless", "outage", "--ttl", "24h", "--origin", "issue#42"])
            .output()
            .unwrap(),
    );
    assert_eq!(custom["promoted"]["scope"], "topic");
    assert_eq!(custom["promoted"]["topic"], "deploy");
    assert_eq!(custom["promoted"]["origin"], "issue#42");
    assert!(custom["promoted"]["expiry"].is_u64());
    assert_eq!(count(&case.0.run(&["canon", "list"])), 3);
    let plain = case.settle(&third, "left", &["--by-human"]);
    assert!(plain.get("promoted").is_none());
}
