use super::Domain;
use clap::{Args, ValueEnum};
use shumi::{Choice, Decision, Entry, Fault, Outcome, Question, Source, Terms, Verdict, expiry};

#[derive(Args)]
#[group(id = "authority", required = true, multiple = false)]
pub struct Authority {
    #[arg(long = "by-canon")]
    pub canon: Option<u64>,
    #[arg(long = "by-human")]
    pub human: bool,
}

#[derive(Args)]
pub struct Draft {
    #[arg(long)]
    pub promote: Option<Domain>,
    #[arg(long)]
    pub topic: Option<String>,
    #[arg(long)]
    pub when: Option<String>,
    #[arg(long)]
    pub prefer: Option<String>,
    #[arg(long)]
    pub unless: Option<String>,
    #[arg(long)]
    pub ttl: Option<String>,
    #[arg(long)]
    pub origin: Option<String>,
}

impl Draft {
    fn build(self, canon: bool) -> Outcome<Option<Entry>> {
        let Some(domain) = self.promote else {
            let fields = [
                &self.topic,
                &self.when,
                &self.prefer,
                &self.unless,
                &self.ttl,
                &self.origin,
            ];
            if fields.iter().any(|field| field.is_some()) {
                return Err(Fault::new("promotion fields require --promote"));
            }
            return Ok(None);
        };
        if canon {
            return Err(Fault::new("--promote requires --by-human"));
        }
        let entry = Entry {
            scope: domain.into(),
            topic: self.topic,
            terms: Terms {
                when: self.when.unwrap_or_default(),
                prefer: self.prefer.unwrap_or_default(),
                unless: self.unless.unwrap_or_default(),
            },
            origin: self.origin,
            expiry: self.ttl.as_deref().map(expiry).transpose()?,
        };
        entry.validate()?;
        Ok(Some(entry))
    }
}

#[derive(Args)]
pub struct Decide {
    pub inquiry: u64,
    #[arg(long)]
    pub choice: String,
    #[command(flatten)]
    pub authority: Authority,
    #[arg(long)]
    pub directive: Option<String>,
    #[command(flatten)]
    pub draft: Draft,
}

impl TryFrom<Decide> for Decision {
    type Error = Fault;

    fn try_from(decide: Decide) -> Outcome<Self> {
        let promote = decide.draft.build(decide.authority.canon.is_some())?;
        Ok(Self {
            inquiry: decide.inquiry,
            choice: decide.choice,
            directive: decide.directive,
            verdict: decide
                .authority
                .canon
                .map_or(Verdict::Human, Verdict::Canon),
            promote,
        })
    }
}

#[derive(Args)]
pub struct Override {
    pub inquiry: u64,
    #[arg(long)]
    pub choice: String,
    #[arg(long)]
    pub directive: String,
}

impl From<Override> for Decision {
    fn from(replace: Override) -> Self {
        Self {
            inquiry: replace.inquiry,
            choice: replace.choice,
            directive: Some(replace.directive),
            verdict: Verdict::Override,
            promote: None,
        }
    }
}

#[derive(Args)]
pub struct Rulings {
    #[arg(long)]
    pub by: Option<Attribution>,
    #[arg(long)]
    pub limit: Option<usize>,
}

#[derive(Clone, Copy, ValueEnum)]
pub enum Attribution {
    Canon,
    Human,
    Override,
}

impl From<Attribution> for Source {
    fn from(kind: Attribution) -> Self {
        match kind {
            Attribution::Canon => Self::Canon,
            Attribution::Human => Self::Human,
            Attribution::Override => Self::Override,
        }
    }
}

#[derive(Args)]
pub struct Ask {
    #[arg(long)]
    pub summary: String,
    #[arg(long)]
    pub topic: Option<String>,
    #[arg(long = "option", required = true)]
    pub options: Vec<String>,
    #[arg(long)]
    pub recommend: String,
    #[arg(long)]
    pub evidence: Vec<String>,
}

impl From<Ask> for Question {
    fn from(ask: Ask) -> Self {
        let options = ask
            .options
            .iter()
            .map(|option| {
                let (key, text) = option.split_once('=').unwrap_or((option, option));
                Choice {
                    key: key.trim().to_owned(),
                    text: text.trim().to_owned(),
                }
            })
            .collect();
        Self {
            summary: ask.summary,
            topic: ask.topic.map(|topic| topic.trim().to_owned()),
            options,
            recommend: ask.recommend.trim().to_owned(),
            evidence: ask.evidence,
        }
    }
}
