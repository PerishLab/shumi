mod canon;
mod ledger;
mod peer;
mod ruling;
mod seat;

use crate::{Fault, Lease, Outcome, Role};
use ledger::Ledger;
pub use ledger::Wake;
use radicula_lock::{Policy, Wait, file::Gate};
pub use ruling::{Decision, Verdict};
pub use seat::{Spawn, Status};
use std::{
    fs::{self, DirBuilder, OpenOptions},
    io::{ErrorKind, Write},
    path::{Path, PathBuf},
};

#[cfg(unix)]
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};

#[cfg(unix)]
const DIRECTORY: u32 = 0o700;
#[cfg(unix)]
const PRIVATE: u32 = 0o600;

pub struct Store {
    home: PathBuf,
    role: Role,
}

impl Store {
    pub fn open(home: PathBuf) -> Outcome<Self> {
        if home.as_os_str().is_empty() {
            return Err(Fault::new("home directory must not be empty"));
        }
        Ok(Self {
            home: std::path::absolute(home)?,
            role: Role::resolve()?,
        })
    }

    pub fn home(&self) -> &Path {
        &self.home
    }

    pub fn steward(&self) -> Outcome<()> {
        match self.role {
            Role::Steward => Ok(()),
            Role::Peer(_) => Err(Fault::new("command requires the steward role")),
        }
    }

    fn peer(&self) -> Outcome<&Lease> {
        match &self.role {
            Role::Peer(lease) => Ok(lease),
            Role::Steward => Err(Fault::new("command requires the peer role")),
        }
    }

    fn locked<T>(&self, action: impl FnOnce(Ledger) -> Outcome<T>) -> Outcome<T> {
        let mut directory = DirBuilder::new();
        directory.recursive(true);
        #[cfg(unix)]
        directory.mode(DIRECTORY);
        directory.create(&self.home)?;
        let file = options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(self.home.join("ledger.lock"))?;
        let gate = Gate::new(file, Policy::EXCLUSIVE)
            .map_err(|error| Fault::new(format!("open ledger gate: {error}")))?;
        gate.with(Wait::forever(), || action(self.read()?))
            .map_err(|error| Fault::new(format!("lock ledger: {error}")))?
    }

    fn mutate<T>(&self, action: impl FnOnce(&mut Ledger) -> Outcome<T>) -> Outcome<T> {
        self.locked(|mut ledger| {
            let value = action(&mut ledger)?;
            self.save(&ledger)?;
            Ok(value)
        })
    }

    fn read(&self) -> Outcome<Ledger> {
        match fs::read(self.home.join("ledger.json")) {
            Ok(bytes) => Ledger::decode(&bytes),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(Ledger::default()),
            Err(error) => Err(error.into()),
        }
    }

    fn save(&self, ledger: &Ledger) -> Outcome<()> {
        let temporary = self.home.join("ledger.tmp");
        match fs::remove_file(&temporary) {
            Ok(()) => (),
            Err(error) if error.kind() == ErrorKind::NotFound => (),
            Err(error) => return Err(error.into()),
        }
        let mut file = options().write(true).create_new(true).open(&temporary)?;
        file.write_all(&serde_json::to_vec_pretty(ledger)?)?;
        file.sync_all()?;
        drop(file);
        fs::rename(temporary, self.home.join("ledger.json"))?;
        Ok(())
    }
}

#[cfg(unix)]
fn options() -> OpenOptions {
    let mut options = OpenOptions::new();
    options.mode(PRIVATE);
    options
}

#[cfg(not(unix))]
fn options() -> OpenOptions {
    OpenOptions::new()
}
