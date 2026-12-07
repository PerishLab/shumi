use clap::{Args, ValueEnum};
use shumi::{Brief, Mux, Runtime, Spawn};
use std::path::PathBuf;

const LINES: usize = 40;

#[derive(Args)]
pub struct Launch {
    #[arg(long)]
    pub runtime: Option<Vendor>,
    #[arg(long)]
    pub mux: Option<Host>,
    #[arg(long)]
    pub resume: Option<String>,
    #[arg(long)]
    pub bind: bool,
}

impl Launch {
    pub fn runtime(&self) -> Runtime {
        self.runtime.map(Into::into).unwrap_or_else(infer)
    }
}

fn infer() -> Runtime {
    if std::env::var_os("ANTIGRAVITY_CONVERSATION_ID").is_some() {
        Runtime::Agy
    } else if std::env::var_os("CODEX_THREAD_ID").is_some() {
        Runtime::Codex
    } else if std::env::var_os("CLAUDE_SESSION_ID").is_some() {
        Runtime::Claude
    } else {
        Runtime::Agy
    }
}

#[derive(Args)]
pub struct Peer {
    #[command(flatten)]
    pub target: Target,
    #[command(flatten)]
    pub work: Work,
}

#[derive(Args)]
pub struct Target {
    #[arg(long)]
    pub seat: String,
    #[arg(long)]
    pub runtime: Vendor,
    #[arg(long, default_value = "auto")]
    pub mux: Host,
    #[arg(long)]
    pub session: Option<String>,
}

#[derive(Args)]
pub struct Work {
    #[arg(long)]
    pub cwd: PathBuf,
    #[arg(long)]
    pub brief: String,
    #[arg(long)]
    pub model: Option<String>,
    #[arg(long)]
    pub effort: Option<String>,
}

impl From<Peer> for Spawn {
    fn from(peer: Peer) -> Self {
        Self {
            seat: peer.target.seat,
            runtime: peer.target.runtime.into(),
            session: peer.target.session,
            brief: Brief {
                directory: peer.work.cwd,
                text: peer.work.brief,
                model: peer.work.model,
                effort: peer.work.effort,
            },
        }
    }
}

#[derive(Clone, Copy, ValueEnum)]
pub enum Vendor {
    Agy,
    Codex,
    Claude,
}

impl From<Vendor> for Runtime {
    fn from(vendor: Vendor) -> Self {
        match vendor {
            Vendor::Agy => Self::Agy,
            Vendor::Codex => Self::Codex,
            Vendor::Claude => Self::Claude,
        }
    }
}

#[derive(Clone, Copy, ValueEnum)]
pub enum Host {
    Auto,
    Tmux,
    Bagua,
}

impl From<Host> for Mux {
    fn from(host: Host) -> Self {
        match host {
            Host::Auto => Self::Auto,
            Host::Tmux => Self::Tmux,
            Host::Bagua => Self::Bagua,
        }
    }
}

#[derive(Args)]
pub struct Inspect {
    pub seat: String,
    #[arg(long, default_value_t = LINES)]
    pub lines: usize,
}

#[derive(Args)]
pub struct Wake {
    pub seat: String,
    #[arg(long)]
    pub message: String,
}

#[derive(Args)]
pub struct Retire {
    pub seat: String,
    #[arg(long = "keep-window")]
    pub retain: bool,
}
