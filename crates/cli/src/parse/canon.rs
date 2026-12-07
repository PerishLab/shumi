use clap::{Args, Subcommand, ValueEnum};
use shumi::{Amendment, Entry, Outcome, Scope, Terms, expiry};

#[derive(Subcommand)]
pub enum Canon {
    Add(Add),
    List {
        #[arg(long)]
        scope: Option<Domain>,
        #[arg(long)]
        all: bool,
    },
    Amend(Amend),
    Retire {
        rule: u64,
        #[arg(long)]
        sunk: Option<String>,
    },
}

#[derive(Args)]
pub struct Add {
    #[arg(long)]
    pub scope: Domain,
    #[arg(long)]
    pub topic: Option<String>,
    #[arg(long)]
    pub ttl: Option<String>,
    #[arg(long)]
    pub origin: Option<String>,
    #[command(flatten)]
    pub terms: Content,
}

#[derive(Args)]
pub struct Content {
    #[arg(long)]
    pub when: String,
    #[arg(long)]
    pub prefer: String,
    #[arg(long)]
    pub unless: String,
}

impl TryFrom<Add> for Entry {
    type Error = shumi::Fault;

    fn try_from(add: Add) -> Outcome<Self> {
        Ok(Self {
            scope: add.scope.into(),
            topic: add.topic,
            origin: add.origin,
            expiry: add.ttl.as_deref().map(expiry).transpose()?,
            terms: Terms {
                when: add.terms.when,
                prefer: add.terms.prefer,
                unless: add.terms.unless,
            },
        })
    }
}

#[derive(Args)]
pub struct Amend {
    pub rule: u64,
    #[arg(long)]
    pub when: Option<String>,
    #[arg(long)]
    pub prefer: Option<String>,
    #[arg(long)]
    pub unless: Option<String>,
    #[arg(long)]
    pub ttl: Option<String>,
}

impl TryFrom<Amend> for Amendment {
    type Error = shumi::Fault;

    fn try_from(amend: Amend) -> Outcome<Self> {
        Ok(Self {
            when: amend.when,
            prefer: amend.prefer,
            unless: amend.unless,
            expiry: amend.ttl.as_deref().map(expiry).transpose()?,
        })
    }
}

#[derive(Clone, Copy, ValueEnum)]
pub enum Domain {
    Global,
    Stage,
    Topic,
}

impl From<Domain> for Scope {
    fn from(domain: Domain) -> Self {
        match domain {
            Domain::Global => Self::Global,
            Domain::Stage => Self::Stage,
            Domain::Topic => Self::Topic,
        }
    }
}
