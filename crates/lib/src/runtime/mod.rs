mod agent;
mod delivery;
mod detect;

use crate::{Brief, Fault, Outcome, Runtime, error::required};
use std::{
    env,
    path::{Path, PathBuf},
    process::Command,
};

pub(crate) const CONVERSATION: &str = "ANTIGRAVITY_CONVERSATION_ID";
pub(crate) const THREAD: &str = "CODEX_THREAD_ID";
pub(crate) const CLAUDE: &str = "CLAUDE_SESSION_ID";
pub(crate) const DEPTH: &str = "HANLIN_DEPTH";
pub(crate) const HOME: &str = "SHUMI_HOME";
pub(crate) const ROLE: &str = "SHUMI_ROLE";
pub(crate) const BINDING: &str = "SHUMI_RUNTIME";
pub(crate) const ADDRESS: &str = "ANTIGRAVITY_LS_ADDRESS";
pub(crate) const TOKEN: &str = "ANTIGRAVITY_CSRF_TOKEN";
pub(crate) const AGENT: &str = "ANTIGRAVITY_AGENT";
pub(crate) const CODEX: &str = "CODEX_HOME";
pub(crate) const AGENTAPI: &str = "ANTIGRAVITY_AGENTAPI_EXE";
pub(crate) const TITLE: &str = "Shumi";
pub(crate) const ISOLATE: [&str; 8] = [
    DEPTH,
    CONVERSATION,
    ADDRESS,
    TOKEN,
    AGENT,
    THREAD,
    CLAUDE,
    BINDING,
];

pub(crate) struct Program {
    pub executable: &'static str,
    pub arguments: Vec<String>,
}

impl Runtime {
    pub(crate) fn launch(self, home: &Path, session: Option<&str>) -> Outcome<()> {
        let program = self.program(session, None)?;
        let status = Command::new(program.executable)
            .args(program.arguments)
            .env(HOME, home)
            .env(ROLE, "steward")
            .env(BINDING, self.name())
            .status()?;
        if !status.success() {
            return Err(Fault::new(format!(
                "{} exited with {status}",
                program.executable
            )));
        }
        Ok(())
    }

    pub(crate) fn program(self, session: Option<&str>, brief: Option<&Brief>) -> Outcome<Program> {
        let mut arguments = Vec::new();
        if let Some(session) = session {
            identifier(session)?;
            let flag = match self {
                Self::Agy => "--conversation",
                Self::Codex => "resume",
                Self::Claude => "--resume",
            };
            arguments.extend([flag.to_owned(), session.to_owned()]);
        }
        if let Some(brief) = brief {
            self.prompt(brief, &mut arguments)?;
        }
        Ok(Program {
            executable: self.executable(),
            arguments,
        })
    }

    fn executable(self) -> &'static str {
        match self {
            Self::Agy => "agy",
            Self::Codex => "codex",
            Self::Claude => "claude",
        }
    }

    fn prompt(self, brief: &Brief, arguments: &mut Vec<String>) -> Outcome<()> {
        if let Some(model) = &brief.model {
            arguments.extend(["--model".to_owned(), model.clone()]);
        }
        if let Some(effort) = &brief.effort {
            match self {
                Self::Agy | Self::Claude => {
                    arguments.extend(["--effort".to_owned(), effort.clone()])
                }
                Self::Codex => arguments.extend([
                    "-c".to_owned(),
                    format!("model_reasoning_effort={}", serde_json::to_string(effort)?),
                ]),
            }
        }
        let prompt = format!(
            "You are a Shumi peer. Run shumi checkin to confirm your runtime session ID. Use shumi ask for decisions that need the steward, and shumi receipt to read your rulings.\n\n{}",
            brief.text
        );
        let separator = match self {
            Self::Agy => "--prompt-interactive",
            Self::Codex | Self::Claude => "--",
        };
        arguments.extend([separator.to_owned(), prompt]);
        Ok(())
    }
}

impl Program {
    pub(crate) fn locate(&self) -> Outcome<PathBuf> {
        let name = format!("{}{}", self.executable, env::consts::EXE_SUFFIX);
        let search = env::var_os("PATH").unwrap_or_default();
        let path = env::split_paths(&search)
            .map(|directory| directory.join(&name))
            .find(|path| executable(path))
            .ok_or_else(|| Fault::new(format!("{} is missing from PATH", self.executable)))?;
        Ok(std::path::absolute(path)?)
    }
}

fn executable(path: &Path) -> bool {
    let Ok(metadata) = path.metadata() else {
        return false;
    };
    if !metadata.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;

        const EXECUTE: u32 = 0o111;
        metadata.permissions().mode() & EXECUTE != 0
    }
    #[cfg(not(unix))]
    true
}

pub(crate) fn identifier(session: &str) -> Outcome<()> {
    required(session, "session ID")?;
    if session.starts_with('-') || session.chars().any(char::is_control) {
        return Err(Fault::new("invalid runtime session ID"));
    }
    Ok(())
}
