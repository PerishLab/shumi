use super::Store;
use crate::{
    Amendment, Entry, Fault, Outcome, Precedent, Scope, Standing, error::required, seconds,
};

impl Store {
    pub fn add(&self, entry: Entry) -> Outcome<Precedent> {
        self.steward()?;
        entry.validate()?;
        self.mutate(|ledger| {
            let id = ledger.allocate()?;
            let rule = Precedent {
                id,
                entry,
                standing: Standing::Active,
            };
            ledger.canon.insert(id, rule.clone());
            Ok(rule)
        })
    }

    pub fn canon(&self, scope: Option<Scope>, all: bool) -> Outcome<Vec<Precedent>> {
        self.steward()?;
        self.locked(|ledger| {
            let now = seconds()?;
            Ok(ledger
                .canon
                .into_values()
                .filter(|rule| scope.is_none_or(|scope| rule.entry.scope == scope))
                .filter(|rule| all || rule.active(now))
                .collect())
        })
    }

    pub fn amend(&self, id: u64, amendment: Amendment) -> Outcome<Precedent> {
        self.steward()?;
        self.change(id, |rule| {
            if !matches!(rule.standing, Standing::Active) {
                return Err(Fault::new("precedent has been retired or sunk"));
            }
            amendment.apply(&mut rule.entry)
        })
    }

    pub fn withdraw(&self, id: u64, sunk: Option<String>) -> Outcome<Precedent> {
        self.steward()?;
        self.change(id, |rule| {
            rule.standing = match sunk {
                Some(reference) => {
                    required(&reference, "sunk reference")?;
                    Standing::Sunk(reference)
                }
                None => Standing::Retired,
            };
            Ok(())
        })
    }

    fn change(
        &self,
        id: u64,
        action: impl FnOnce(&mut Precedent) -> Outcome<()>,
    ) -> Outcome<Precedent> {
        self.mutate(|ledger| {
            let rule = ledger
                .canon
                .get_mut(&id)
                .ok_or_else(|| Fault::new("unknown precedent"))?;
            action(rule)?;
            Ok(rule.clone())
        })
    }
}
