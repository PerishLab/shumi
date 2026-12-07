use crate::{Fault, Outcome, mux::Handle};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Role {
    Steward,
    Peer(Lease),
}

impl Role {
    pub fn resolve() -> Outcome<Self> {
        match std::env::var("SHUMI_ROLE") {
            Err(std::env::VarError::NotPresent) => Ok(Self::Steward),
            Ok(role) if role == "steward" => Ok(Self::Steward),
            Ok(role) if role == "peer" => Ok(Self::Peer(Lease::resolve()?)),
            _ => Err(Fault::new("invalid SHUMI_ROLE")),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lease {
    pub seat: String,
    pub token: u64,
}

impl Lease {
    fn resolve() -> Outcome<Self> {
        let seat =
            std::env::var("SHUMI_SEAT").map_err(|_| Fault::new("peer requires SHUMI_SEAT"))?;
        let token = std::env::var("SHUMI_LEASE")
            .ok()
            .and_then(|value| value.parse().ok())
            .ok_or_else(|| Fault::new("peer requires a valid SHUMI_LEASE"))?;
        Ok(Self { seat, token })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Runtime {
    Agy,
    Codex,
    Claude,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Session {
    pub runtime: Runtime,
    pub session: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub address: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub token: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Brief {
    pub directory: PathBuf,
    pub text: String,
    pub model: Option<String>,
    pub effort: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Seat {
    pub lease: Lease,
    pub brief: Brief,
    pub handle: Handle,
    pub runtime: Runtime,
    pub session: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub address: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub token: Option<String>,
    pub active: bool,
}

impl Seat {
    pub(crate) fn target(&self) -> Option<Session> {
        let session = self.session.clone().filter(|_| self.active)?;
        Some(Session {
            runtime: self.runtime,
            session,
            address: self.address.clone(),
            token: self.token.clone(),
        })
    }
}
