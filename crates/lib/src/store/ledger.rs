use crate::{Delivery, Fault, Inquiry, Lease, Outcome, Precedent, Progress, Ruling, Seat, Session};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const SCHEMA: u64 = 1;

#[derive(Deserialize, Serialize)]
pub(super) struct Ledger {
    version: u64,
    counter: u64,
    pub steward: Option<Session>,
    pub seats: BTreeMap<String, Seat>,
    pub canon: BTreeMap<u64, Precedent>,
    pub docket: Docket,
}

#[derive(Default, Deserialize, Serialize)]
pub(super) struct Docket {
    pub inquiries: BTreeMap<u64, Inquiry>,
    pub rulings: BTreeMap<u64, Ruling>,
    pub deliveries: BTreeMap<u64, Delivery>,
    pub wakes: BTreeMap<u64, Wake>,
}

#[derive(Clone, Deserialize, Serialize)]
pub struct Wake {
    pub id: u64,
    pub lease: Lease,
    pub message: String,
}

impl Default for Ledger {
    fn default() -> Self {
        Self {
            version: SCHEMA,
            counter: 0,
            steward: None,
            seats: BTreeMap::new(),
            canon: BTreeMap::new(),
            docket: Docket::default(),
        }
    }
}

impl Ledger {
    pub fn decode(bytes: &[u8]) -> Outcome<Self> {
        let ledger: Self = serde_json::from_slice(bytes)?;
        if ledger.version != SCHEMA {
            return Err(Fault::new(format!(
                "unsupported ledger schema {}",
                ledger.version
            )));
        }
        Ok(ledger)
    }

    pub fn allocate(&mut self) -> Outcome<u64> {
        self.counter = self
            .counter
            .checked_add(1)
            .ok_or_else(|| Fault::new("ledger counter exhausted"))?;
        Ok(self.counter)
    }

    pub fn authorize(&self, lease: &Lease) -> Outcome<()> {
        if self
            .seats
            .get(&lease.seat)
            .is_some_and(|seat| seat.active && seat.lease == *lease)
        {
            return Ok(());
        }
        Err(Fault::new("peer lease is invalid, expired, or retired"))
    }

    pub fn seat(&self, name: &str) -> Outcome<&Seat> {
        self.seats
            .get(name)
            .ok_or_else(|| Fault::new("unknown seat"))
    }

    pub fn target(&self, lease: &Lease) -> Option<Session> {
        self.authorize(lease).ok()?;
        self.seats.get(&lease.seat)?.target()
    }

    pub fn retire(&mut self, name: &str) -> Outcome<Seat> {
        let seat = self
            .seats
            .get_mut(name)
            .ok_or_else(|| Fault::new("unknown seat"))?;
        seat.active = false;
        for inquiry in self.docket.inquiries.values_mut() {
            if inquiry.lease == seat.lease && inquiry.state == Progress::Pending {
                inquiry.state = Progress::Cancelled;
            }
        }
        Ok(seat.clone())
    }
}

impl Docket {
    pub fn latest(&self, inquiry: u64) -> Option<&Ruling> {
        self.rulings
            .values()
            .rev()
            .find(|ruling| ruling.inquiry == inquiry)
    }

    pub fn delivery(&self, id: u64) -> Delivery {
        self.deliveries.get(&id).copied().unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exhaustion() {
        let mut ledger = Ledger {
            counter: u64::MAX,
            ..Ledger::default()
        };
        assert!(ledger.allocate().is_err());
        assert_eq!(ledger.counter, u64::MAX);
    }

    #[test]
    fn schema() {
        let mut ledger = Ledger::default();
        let bytes = serde_json::to_vec(&ledger).unwrap();
        assert_eq!(Ledger::decode(&bytes).unwrap().version, SCHEMA);
        ledger.version += 1;
        let bytes = serde_json::to_vec(&ledger).unwrap();
        assert!(Ledger::decode(&bytes).is_err());
    }
}
