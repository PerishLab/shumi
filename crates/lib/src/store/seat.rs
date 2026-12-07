use super::{Store, ledger::Wake};
use crate::{
    Brief, Delivery, Fault, Host, Lease, Outcome, Report, Runtime, Seat, Session, error::required,
    mux::Launch, runtime::identifier,
};
use serde::Serialize;

pub struct Spawn {
    pub seat: String,
    pub brief: Brief,
    pub runtime: Runtime,
    pub session: Option<String>,
}

#[derive(Serialize)]
pub struct Status {
    #[serde(flatten)]
    seat: Seat,
    live: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

impl Store {
    pub fn launch(&self, runtime: Runtime, session: Option<String>, bind: bool) -> Outcome<()> {
        self.steward()?;
        let session = session.or_else(|| runtime.identity());
        if let Some(session) = &session {
            identifier(session)?;
        }
        if bind && session.is_none() {
            return Err(Fault::new(
                "--bind requires an explicit or current runtime session ID",
            ));
        }
        self.mutate(|ledger| {
            ledger.steward = session.clone().map(|session| Session {
                runtime,
                session,
                address: runtime.address(),
                token: runtime.token(),
            });
            Ok(())
        })?;
        if bind {
            return Ok(());
        }
        runtime.launch(&self.home, session.as_deref())
    }

    pub fn spawn(&self, host: Host, mut spawn: Spawn) -> Outcome<Seat> {
        self.steward()?;
        required(&spawn.seat, "seat name")?;
        required(&spawn.brief.text, "brief")?;
        if spawn.seat.trim() != spawn.seat || spawn.seat.chars().any(char::is_control) {
            return Err(Fault::new(
                "seat name contains control characters or surrounding whitespace",
            ));
        }
        spawn.brief.directory = std::path::absolute(&spawn.brief.directory)?;
        if !spawn.brief.directory.is_dir() {
            return Err(Fault::new("seat working directory does not exist"));
        }
        let program = spawn
            .runtime
            .program(spawn.session.as_deref(), Some(&spawn.brief))?;
        self.locked(|mut ledger| {
            if ledger
                .seats
                .get(&spawn.seat)
                .is_some_and(|seat| seat.active)
            {
                return Err(Fault::new("seat already active"));
            }
            let lease = Lease {
                seat: spawn.seat,
                token: ledger.allocate()?,
            };
            self.save(&ledger)?;
            let handle = host.spawn(Launch {
                brief: &spawn.brief,
                program,
                lease: &lease,
                home: &self.home,
            })?;
            let seat = Seat {
                lease,
                brief: spawn.brief,
                handle,
                runtime: spawn.runtime,
                session: spawn.session,
                address: None,
                token: None,
                active: true,
            };
            ledger.seats.insert(seat.lease.seat.clone(), seat.clone());
            if let Err(error) = self.save(&ledger) {
                if let Err(cleanup) = seat.handle.close() {
                    return Err(Fault::new(format!(
                        "{error}; window cleanup failed: {cleanup}"
                    )));
                }
                return Err(error);
            }
            Ok(seat)
        })
    }

    pub fn status(&self) -> Outcome<Vec<Status>> {
        self.steward()?;
        let seats = self.locked(|ledger| Ok(ledger.seats.into_values().collect::<Vec<_>>()))?;
        Ok(seats.into_iter().map(Status::probe).collect())
    }

    pub fn inspect(&self, name: &str, lines: usize) -> Outcome<String> {
        self.steward()?;
        if lines == 0 {
            return Err(Fault::new("lines must be greater than zero"));
        }
        let handle = self.locked(|ledger| Ok(ledger.seat(name)?.handle.clone()))?;
        handle.inspect(lines)
    }

    pub fn wake(&self, name: &str, message: String) -> Outcome<Report<Wake>> {
        self.steward()?;
        required(&message, "message")?;
        let (wake, target) = self.mutate(|ledger| {
            let seat = ledger.seat(name)?;
            let lease = seat.lease.clone();
            let target = seat
                .target()
                .ok_or_else(|| Fault::new("seat has no confirmed runtime session"))?;
            let id = ledger.allocate()?;
            let wake = Wake { id, lease, message };
            ledger.docket.wakes.insert(id, wake.clone());
            ledger.docket.deliveries.insert(id, Delivery::Unsent);
            Ok((wake, target))
        })?;
        let delivery = self.deliver(wake.id, Some(target), &wake.message, |ledger| {
            ledger.target(&wake.lease)
        })?;
        Ok(Report {
            record: wake,
            delivery,
        })
    }

    pub fn retire(&self, name: &str, retain: bool) -> Outcome<Seat> {
        self.steward()?;
        let seat = self.mutate(|ledger| ledger.retire(name))?;
        if !retain {
            seat.handle.close()?;
        }
        Ok(seat)
    }
}

impl Status {
    fn probe(seat: Seat) -> Self {
        match seat.handle.live() {
            Ok(live) => Self {
                seat,
                live: Some(live),
                error: None,
            },
            Err(error) => Self {
                seat,
                live: None,
                error: Some(error.to_string()),
            },
        }
    }
}
