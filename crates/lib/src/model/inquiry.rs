use crate::{Fault, Lease, Outcome, Precedent, error::required};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

const MINIMUM: usize = 2;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Choice {
    pub key: String,
    pub text: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Question {
    pub summary: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub topic: Option<String>,
    pub options: Vec<Choice>,
    pub recommend: String,
    pub evidence: Vec<String>,
}

impl Question {
    pub(crate) fn validate(&self) -> Outcome<()> {
        required(&self.summary, "summary")?;
        if let Some(topic) = &self.topic {
            required(topic, "topic")?;
        }
        let mut keys = BTreeSet::new();
        let mut texts = BTreeSet::new();
        for option in &self.options {
            required(&option.key, "option key")?;
            required(&option.text, "option text")?;
            if !keys.insert(option.key.trim()) || !texts.insert(option.text.trim()) {
                return Err(Fault::new("option keys and descriptions must be distinct"));
            }
        }
        if keys.len() < MINIMUM {
            return Err(Fault::new("at least two distinct options are required"));
        }
        if !keys.contains(self.recommend.as_str()) {
            return Err(Fault::new("recommendation must select an option key"));
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Progress {
    Pending,
    Settled,
    Superseded,
    Cancelled,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Inquiry {
    pub id: u64,
    pub lease: Lease,
    #[serde(flatten)]
    pub question: Question,
    pub state: Progress,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase", tag = "by", content = "precedent")]
pub enum Authority {
    Canon(Box<Precedent>),
    Human,
    Override,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    Canon,
    Human,
    Override,
}

impl Authority {
    pub fn source(&self) -> Source {
        match self {
            Self::Canon(_) => Source::Canon,
            Self::Human => Source::Human,
            Self::Override => Source::Override,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Ruling {
    pub id: u64,
    pub inquiry: u64,
    pub choice: String,
    pub directive: Option<String>,
    #[serde(flatten)]
    pub authority: Authority,
    pub supersedes: Option<u64>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Delivery {
    #[default]
    Unsent,
    Delivered,
    Unknown,
    Failed,
}

#[derive(Serialize)]
pub struct Report<T> {
    #[serde(flatten)]
    pub record: T,
    pub delivery: Delivery,
}

#[derive(Serialize)]
pub struct Triage {
    #[serde(flatten)]
    pub inquiry: Report<Inquiry>,
    pub matches: Vec<Precedent>,
    pub escalate: bool,
}

#[derive(Serialize)]
pub struct Settlement {
    #[serde(flatten)]
    pub report: Report<Ruling>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub promoted: Option<Precedent>,
}

#[derive(Serialize)]
pub struct Receipt {
    pub id: u64,
    pub inquiry: u64,
    pub choice: String,
    pub directive: Option<String>,
    pub by: Source,
    pub supersedes: Option<u64>,
}

impl From<&Ruling> for Receipt {
    fn from(ruling: &Ruling) -> Self {
        Self {
            id: ruling.id,
            inquiry: ruling.inquiry,
            choice: ruling.choice.clone(),
            directive: ruling.directive.clone(),
            by: ruling.authority.source(),
            supersedes: ruling.supersedes,
        }
    }
}
