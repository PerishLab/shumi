use super::{Store, ledger::Ledger};
use crate::{
    Authority, Delivery, Fault, Inquiry, Outcome, Progress, Report, Ruling, Session, Source,
    error::required, seconds,
};

#[derive(Clone, Copy)]
pub enum Verdict {
    Canon(u64),
    Human,
    Override,
}

pub struct Decision {
    pub inquiry: u64,
    pub choice: String,
    pub directive: Option<String>,
    pub verdict: Verdict,
}

impl Store {
    pub fn pending(&self) -> Outcome<Vec<Report<Inquiry>>> {
        self.steward()?;
        self.locked(|ledger| {
            Ok(ledger
                .docket
                .inquiries
                .values()
                .filter(|inquiry| inquiry.state == Progress::Pending)
                .map(|inquiry| Report {
                    record: inquiry.clone(),
                    delivery: ledger.docket.delivery(inquiry.id),
                })
                .collect())
        })
    }

    pub fn decide(&self, decision: Decision) -> Outcome<Report<Ruling>> {
        self.steward()?;
        let (ruling, lease, target) = self.mutate(|ledger| {
            let inquiry = ledger
                .docket
                .inquiries
                .get(&decision.inquiry)
                .ok_or_else(|| Fault::new("unknown inquiry"))?;
            decision.validate(inquiry)?;
            let lease = inquiry.lease.clone();
            let prior = ledger.docket.latest(inquiry.id).map(|prior| prior.id);
            let authority = decision.authority(ledger)?;
            let id = ledger.allocate()?;
            let ruling = Ruling {
                id,
                inquiry: decision.inquiry,
                choice: decision.choice,
                directive: decision.directive,
                authority,
                supersedes: prior,
            };
            ledger
                .docket
                .inquiries
                .get_mut(&ruling.inquiry)
                .ok_or_else(|| Fault::new("unknown inquiry"))?
                .state = Progress::Settled;
            ledger.docket.rulings.insert(id, ruling.clone());
            ledger.docket.deliveries.insert(id, Delivery::Unsent);
            let target = ledger.target(&lease);
            Ok((ruling, lease, target))
        })?;
        let message = format!(
            "Shumi ruling for inquiry {}. Run shumi receipt {} to read it.",
            ruling.inquiry, ruling.inquiry
        );
        let delivery = self.deliver(ruling.id, target, &message, |ledger| {
            let latest = ledger.docket.latest(ruling.inquiry)?;
            (latest.id == ruling.id)
                .then(|| ledger.target(&lease))
                .flatten()
        })?;
        Ok(Report {
            record: ruling,
            delivery,
        })
    }

    pub fn rulings(
        &self,
        source: Option<Source>,
        limit: Option<usize>,
    ) -> Outcome<Vec<Report<Ruling>>> {
        self.steward()?;
        self.locked(|ledger| {
            Ok(ledger
                .docket
                .rulings
                .values()
                .rev()
                .filter(|ruling| source.is_none_or(|source| ruling.authority.source() == source))
                .take(limit.unwrap_or(usize::MAX))
                .map(|ruling| Report {
                    record: ruling.clone(),
                    delivery: ledger.docket.delivery(ruling.id),
                })
                .collect())
        })
    }

    pub(super) fn deliver(
        &self,
        id: u64,
        target: Option<Session>,
        message: &str,
        current: impl FnOnce(&Ledger) -> Option<Session>,
    ) -> Outcome<Delivery> {
        let Some(target) = target else {
            return Ok(Delivery::Unsent);
        };
        let ready = self.mutate(|ledger| {
            if ledger.docket.delivery(id) != Delivery::Unsent
                || current(ledger).as_ref() != Some(&target)
            {
                return Ok(false);
            }
            ledger.docket.deliveries.insert(id, Delivery::Unknown);
            Ok(true)
        })?;
        if !ready {
            return Ok(Delivery::Unsent);
        }
        let delivery = target.deliver(message);
        self.mutate(|ledger| {
            ledger.docket.deliveries.insert(id, delivery);
            Ok(delivery)
        })
    }
}

impl Decision {
    fn validate(&self, inquiry: &Inquiry) -> Outcome<()> {
        match (self.verdict, inquiry.state) {
            (Verdict::Override, Progress::Settled) => {
                required(self.directive.as_deref().unwrap_or_default(), "directive")?;
            }
            (Verdict::Canon(_) | Verdict::Human, Progress::Pending) => (),
            (Verdict::Override, _) => {
                return Err(Fault::new("override requires a settled inquiry"));
            }
            _ => return Err(Fault::new("decision requires a pending inquiry")),
        }
        if !inquiry
            .question
            .options
            .iter()
            .any(|option| option.key == self.choice)
        {
            return Err(Fault::new("choice does not match an inquiry option"));
        }
        Ok(())
    }

    fn authority(&self, ledger: &Ledger) -> Outcome<Authority> {
        match self.verdict {
            Verdict::Human => Ok(Authority::Human),
            Verdict::Override => Ok(Authority::Override),
            Verdict::Canon(id) => {
                let now = seconds()?;
                let rule = ledger
                    .canon
                    .get(&id)
                    .filter(|rule| rule.active(now))
                    .ok_or_else(|| Fault::new("precedent is missing, expired, retired, or sunk"))?;
                Ok(Authority::Canon(Box::new(rule.clone())))
            }
        }
    }
}
