use super::Store;
use crate::{
    Amendment, Delivery, Entry, Fault, Inquiry, Outcome, Precedent, Progress, Question, Report,
    Scope, Standing, Triage, error::required, seconds,
};
use std::collections::BTreeSet;

const COMMON: &[&str] = &["the", "and", "for", "with", "when", "use"];
const IGNORE: &[&str] = &[
    "when", "with", "that", "this", "from", "into", "only", "none",
];

impl Store {
    pub fn add(&self, entry: Entry) -> Outcome<Precedent> {
        self.steward()?;
        entry.validate()?;
        self.mutate(|ledger| {
            let id = ledger.allocate()?;
            let rule = Precedent {
                id,
                entry,
                standing: Standing::Active,
            };
            ledger.canon.insert(id, rule.clone());
            Ok(rule)
        })
    }

    pub fn canon(&self, scope: Option<Scope>, all: bool) -> Outcome<Vec<Precedent>> {
        self.steward()?;
        self.locked(|ledger| {
            let now = seconds()?;
            Ok(ledger
                .canon
                .into_values()
                .filter(|rule| scope.is_none_or(|scope| rule.entry.scope == scope))
                .filter(|rule| all || rule.active(now))
                .collect())
        })
    }

    pub fn amend(&self, id: u64, amendment: Amendment) -> Outcome<Precedent> {
        self.steward()?;
        self.change(id, |rule| {
            if !matches!(rule.standing, Standing::Active) {
                return Err(Fault::new("precedent has been retired or sunk"));
            }
            amendment.apply(&mut rule.entry)
        })
    }

    pub fn withdraw(&self, id: u64, sunk: Option<String>) -> Outcome<Precedent> {
        self.steward()?;
        self.change(id, |rule| {
            rule.standing = match sunk {
                Some(reference) => {
                    required(&reference, "sunk reference")?;
                    Standing::Sunk(reference)
                }
                None => Standing::Retired,
            };
            Ok(())
        })
    }

    pub fn triage(&self) -> Outcome<Vec<Triage>> {
        self.steward()?;
        self.locked(|ledger| {
            let now = seconds()?;
            let rules: Vec<Precedent> = ledger
                .canon
                .values()
                .filter(|rule| rule.active(now))
                .cloned()
                .collect();
            Ok(ledger
                .docket
                .inquiries
                .values()
                .filter(|inquiry| inquiry.state == Progress::Pending)
                .map(|inquiry| assess(inquiry, ledger.docket.delivery(inquiry.id), &rules))
                .collect())
        })
    }

    fn change(
        &self,
        id: u64,
        action: impl FnOnce(&mut Precedent) -> Outcome<()>,
    ) -> Outcome<Precedent> {
        self.mutate(|ledger| {
            let rule = ledger
                .canon
                .get_mut(&id)
                .ok_or_else(|| Fault::new("unknown precedent"))?;
            action(rule)?;
            Ok(rule.clone())
        })
    }
}

fn assess(inquiry: &Inquiry, delivery: Delivery, rules: &[Precedent]) -> Triage {
    let text = corpus(&inquiry.question);
    let words = tokens(&text, 3, COMMON);
    let mut matched: Vec<Precedent> = rules
        .iter()
        .filter(|rule| matches(rule, inquiry, &text, &words))
        .cloned()
        .collect();
    matched.sort_by_key(|rule| (rank(rule.entry.scope), rule.id));
    let escalate = matched.iter().any(|rule| triggered(rule, &text));
    Triage {
        inquiry: Report {
            record: inquiry.clone(),
            delivery,
        },
        matches: matched,
        escalate,
    }
}

fn corpus(question: &Question) -> String {
    let mut parts = vec![question.summary.as_str()];
    if let Some(topic) = &question.topic {
        parts.push(topic.as_str());
    }
    for option in &question.options {
        parts.push(option.key.as_str());
        parts.push(option.text.as_str());
    }
    for item in &question.evidence {
        parts.push(item.as_str());
    }
    parts.join(" ").to_lowercase()
}

fn matches(rule: &Precedent, inquiry: &Inquiry, text: &str, words: &BTreeSet<&str>) -> bool {
    let topic = rule
        .entry
        .topic
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    match rule.entry.scope {
        Scope::Topic => topic.is_some_and(|value| {
            same(inquiry.question.topic.as_deref(), value)
                || (inquiry.question.topic.is_none() && text.contains(&value.to_lowercase()))
        }),
        Scope::Stage | Scope::Global => match topic {
            Some(value) => {
                same(inquiry.question.topic.as_deref(), value)
                    || text.contains(&value.to_lowercase())
            }
            None => overlap(&rule.entry.terms.when, text, words),
        },
    }
}

fn same(left: Option<&str>, right: &str) -> bool {
    left.is_some_and(|value| value.trim().eq_ignore_ascii_case(right.trim()))
}

fn overlap(clause: &str, text: &str, words: &BTreeSet<&str>) -> bool {
    let lowered = clause.trim().to_lowercase();
    if lowered.is_empty() {
        return false;
    }
    if text.contains(&lowered) {
        return true;
    }
    tokens(&lowered, 3, COMMON).into_iter().any(|word| {
        if word.is_ascii() {
            words.contains(word)
        } else {
            text.contains(word)
        }
    })
}

fn triggered(rule: &Precedent, text: &str) -> bool {
    let lowered = rule.entry.terms.unless.trim().to_lowercase();
    if lowered.is_empty() {
        return false;
    }
    text.contains(&lowered)
        || tokens(&lowered, 4, IGNORE)
            .into_iter()
            .any(|word| text.contains(word))
}

fn tokens<'a>(text: &'a str, minimum: usize, stop: &[&str]) -> BTreeSet<&'a str> {
    text.split(|letter: char| !letter.is_alphanumeric())
        .filter(|piece| !piece.is_empty())
        .filter(|piece| {
            if piece.is_ascii() {
                piece.len() >= minimum && !stop.contains(piece)
            } else {
                piece.chars().count() >= 2
            }
        })
        .collect()
}

fn rank(scope: Scope) -> u8 {
    match scope {
        Scope::Topic => 0,
        Scope::Stage => 1,
        Scope::Global => 2,
    }
}
