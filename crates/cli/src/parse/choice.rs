use clap::{Args, ValueEnum};
use shumi::{Choice, Decision, Question, Source, Verdict};

#[derive(Args)]
#[group(id = "authority", required = true, multiple = false)]
pub struct Authority {
    #[arg(long = "by-canon")]
    pub canon: Option<u64>,
    #[arg(long = "by-human")]
    pub human: bool,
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
}

impl From<Decide> for Decision {
    fn from(decide: Decide) -> Self {
        Self {
            inquiry: decide.inquiry,
            choice: decide.choice,
            directive: decide.directive,
            verdict: decide
                .authority
                .canon
                .map_or(Verdict::Human, Verdict::Canon),
        }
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
            options,
            recommend: ask.recommend.trim().to_owned(),
            evidence: ask.evidence,
        }
    }
}
