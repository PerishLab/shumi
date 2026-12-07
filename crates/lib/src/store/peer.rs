use super::Store;
use crate::{
    Delivery, Fault, Inquiry, Lease, Outcome, Progress, Question, Receipt, Report, Role, Runtime,
    Session, runtime::identifier,
};

impl Store {
    pub fn confirm(&self, session: Option<String>) -> Outcome<()> {
        match Role::resolve()? {
            Role::Peer(lease) => self.attach(lease, session),
            Role::Steward => self.bind(session),
        }
    }

    fn attach(&self, lease: Lease, session: Option<String>) -> Outcome<()> {
        self.mutate(|ledger| {
            ledger.authorize(&lease)?;
            let seat = ledger
                .seats
                .get_mut(&lease.seat)
                .ok_or_else(|| Fault::new("unknown seat"))?;
            let session = session
                .or_else(|| seat.runtime.identity())
                .ok_or_else(|| Fault::new("checkin requires a runtime session ID"))?;
            identifier(&session)?;
            seat.session = Some(session);
            seat.address = seat.runtime.address();
            seat.token = seat.runtime.token();
            Ok(())
        })
    }

    fn bind(&self, session: Option<String>) -> Outcome<()> {
        self.mutate(|ledger| {
            let runtime = Runtime::binding()?
                .or_else(Runtime::detect)
                .or_else(|| ledger.steward.as_ref().map(|entry| entry.runtime))
                .ok_or_else(|| {
                    Fault::new("checkin requires an active runtime or prior steward binding")
                })?;
            let session = session
                .or_else(|| runtime.identity())
                .ok_or_else(|| Fault::new("checkin requires a runtime session ID"))?;
            identifier(&session)?;
            ledger.steward = Some(Session {
                runtime,
                session,
                address: runtime.address(),
                token: runtime.token(),
            });
            Ok(())
        })
    }

    pub fn ask(&self, question: Question) -> Outcome<Report<Inquiry>> {
        let lease = self.peer()?;
        let (inquiry, target) = self.mutate(|ledger| {
            ledger.authorize(lease)?;
            question.validate()?;
            let id = ledger.allocate()?;
            let inquiry = Inquiry {
                id,
                lease: lease.clone(),
                question,
                state: Progress::Pending,
            };
            ledger.docket.inquiries.insert(id, inquiry.clone());
            ledger.docket.deliveries.insert(id, Delivery::Unsent);
            Ok((inquiry, ledger.steward.clone()))
        })?;
        let message = format!(
            "Shumi inquiry {} is ready. Run shumi pending to review.",
            inquiry.id
        );
        let delivery = self.deliver(inquiry.id, target, &message, |ledger| {
            ledger.authorize(lease).ok()?;
            let current = ledger.docket.inquiries.get(&inquiry.id)?;
            if current.state != Progress::Pending {
                return None;
            }
            ledger.steward.clone()
        })?;
        Ok(Report {
            record: inquiry,
            delivery,
        })
    }

    pub fn receipt(&self, id: Option<u64>) -> Outcome<Vec<Receipt>> {
        let lease = self.peer()?;
        self.locked(|ledger| {
            ledger.authorize(lease)?;
            if let Some(id) = id {
                let inquiry = ledger
                    .docket
                    .inquiries
                    .get(&id)
                    .filter(|inquiry| inquiry.lease == *lease)
                    .ok_or_else(|| Fault::new("inquiry is unavailable to this seat"))?;
                return Ok(ledger
                    .docket
                    .latest(inquiry.id)
                    .map(Receipt::from)
                    .into_iter()
                    .collect());
            }
            Ok(ledger
                .docket
                .inquiries
                .values()
                .rev()
                .filter(|inquiry| inquiry.lease == *lease)
                .filter_map(|inquiry| ledger.docket.latest(inquiry.id))
                .map(Receipt::from)
                .collect())
        })
    }
}
