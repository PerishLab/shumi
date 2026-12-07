use crate::{Fault, Outcome, error::required};
use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};

const MINUTE: u64 = 60;
const HOUR: u64 = 60 * MINUTE;
const DAY: u64 = 24 * HOUR;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Scope {
    Global,
    Stage,
    Topic,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Terms {
    pub when: String,
    pub prefer: String,
    pub unless: String,
}

impl Terms {
    pub(crate) fn validate(&self) -> Outcome<()> {
        required(&self.when, "when")?;
        required(&self.prefer, "prefer")?;
        required(&self.unless, "unless")
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Entry {
    pub scope: Scope,
    pub topic: Option<String>,
    #[serde(flatten)]
    pub terms: Terms,
    pub origin: Option<String>,
    pub expiry: Option<u64>,
}

impl Entry {
    pub fn validate(&self) -> Outcome<()> {
        self.terms.validate()?;
        if self.scope == Scope::Topic {
            required(self.topic.as_deref().unwrap_or_default(), "topic")?;
        }
        if let Some(origin) = &self.origin {
            required(origin, "origin")?;
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase", tag = "state", content = "reference")]
pub enum Standing {
    Active,
    Retired,
    Sunk(String),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Precedent {
    pub id: u64,
    #[serde(flatten)]
    pub entry: Entry,
    #[serde(flatten)]
    pub standing: Standing,
}

impl Precedent {
    pub(crate) fn active(&self, now: u64) -> bool {
        matches!(self.standing, Standing::Active)
            && self.entry.expiry.is_none_or(|expiry| expiry > now)
    }
}

#[derive(Default)]
pub struct Amendment {
    pub when: Option<String>,
    pub prefer: Option<String>,
    pub unless: Option<String>,
    pub expiry: Option<u64>,
}

impl Amendment {
    pub(crate) fn apply(self, entry: &mut Entry) -> Outcome<()> {
        entry.terms.when = self.when.unwrap_or_else(|| entry.terms.when.clone());
        entry.terms.prefer = self.prefer.unwrap_or_else(|| entry.terms.prefer.clone());
        entry.terms.unless = self.unless.unwrap_or_else(|| entry.terms.unless.clone());
        entry.expiry = self.expiry.or(entry.expiry);
        entry.validate()
    }
}

pub fn seconds() -> Outcome<u64> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .map_err(|error| Fault::new(format!("system clock: {error}")))
}

pub fn expiry(value: &str) -> Outcome<u64> {
    let (number, unit) = value
        .split_at_checked(value.len().saturating_sub(1))
        .ok_or_else(|| Fault::new("TTL requires a number followed by s, m, h, or d"))?;
    let scale = match unit {
        "s" => 1,
        "m" => MINUTE,
        "h" => HOUR,
        "d" => DAY,
        _ => {
            return Err(Fault::new(
                "TTL requires a number followed by s, m, h, or d",
            ));
        }
    };
    let now = seconds()?;
    number
        .parse::<u64>()
        .ok()
        .and_then(|number| number.checked_mul(scale))
        .and_then(|duration| now.checked_add(duration))
        .ok_or_else(|| Fault::new("invalid or overflowing TTL"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expiry() {
        let before = seconds().unwrap();
        let after = super::expiry("24h").unwrap();
        assert!(after >= before + DAY);
        assert!(super::expiry("bad").is_err());
        assert!(super::expiry("🚀").is_err());
        assert!(super::expiry("18446744073709551615d").is_err());
    }

    #[test]
    fn standing() {
        let now = seconds().unwrap();
        let mut rule = Precedent {
            id: 1,
            entry: Entry {
                scope: Scope::Global,
                topic: None,
                terms: Terms {
                    when: "when".into(),
                    prefer: "prefer".into(),
                    unless: "unless".into(),
                },
                origin: None,
                expiry: Some(now + HOUR),
            },
            standing: Standing::Active,
        };
        assert!(rule.active(now));
        assert!(!rule.active(now + HOUR));
        rule.standing = Standing::Retired;
        assert!(!rule.active(now));
        rule.standing = Standing::Sunk("issue#1".into());
        assert!(!rule.active(now));
    }
}
