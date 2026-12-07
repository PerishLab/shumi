use super::{ADDRESS, BINDING, CLAUDE, CODEX, CONVERSATION, THREAD, TOKEN};
use crate::{Fault, Outcome, Runtime};

impl Runtime {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Agy => "agy",
            Self::Codex => "codex",
            Self::Claude => "claude",
        }
    }

    pub(crate) fn identity(self) -> Option<String> {
        let key = match self {
            Self::Agy => CONVERSATION,
            Self::Codex => THREAD,
            Self::Claude => CLAUDE,
        };
        capture(key)
    }

    pub(crate) fn address(self) -> Option<String> {
        match self {
            Self::Agy => capture(ADDRESS),
            Self::Codex => capture(CODEX),
            Self::Claude => None,
        }
    }

    pub(crate) fn token(self) -> Option<String> {
        match self {
            Self::Agy => capture(TOKEN),
            Self::Codex | Self::Claude => None,
        }
    }

    pub(crate) fn binding() -> Outcome<Option<Self>> {
        match std::env::var(BINDING) {
            Err(std::env::VarError::NotPresent) => Ok(None),
            Ok(value) => match value.as_str() {
                "agy" => Ok(Some(Self::Agy)),
                "codex" => Ok(Some(Self::Codex)),
                "claude" => Ok(Some(Self::Claude)),
                _ => Err(Fault::new("invalid SHUMI_RUNTIME")),
            },
            Err(_) => Err(Fault::new("invalid SHUMI_RUNTIME")),
        }
    }

    pub(crate) fn detect() -> Option<Self> {
        if capture(CONVERSATION).is_some() {
            Some(Self::Agy)
        } else if capture(THREAD).is_some() {
            Some(Self::Codex)
        } else if capture(CLAUDE).is_some() {
            Some(Self::Claude)
        } else {
            None
        }
    }
}

pub(super) fn capture(key: &str) -> Option<String> {
    std::env::var(key)
        .ok()
        .filter(|text| !text.trim().is_empty())
}
