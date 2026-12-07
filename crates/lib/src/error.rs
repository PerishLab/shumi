use std::{error::Error, fmt, io};

#[derive(Debug)]
pub struct Fault(String);

pub type Outcome<T> = Result<T, Fault>;

impl Fault {
    pub fn new(detail: impl Into<String>) -> Self {
        Self(detail.into())
    }
}

impl fmt::Display for Fault {
    fn fmt(&self, format: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(format)
    }
}

impl Error for Fault {}

impl From<io::Error> for Fault {
    fn from(error: io::Error) -> Self {
        Self::new(error.to_string())
    }
}

impl From<serde_json::Error> for Fault {
    fn from(error: serde_json::Error) -> Self {
        Self::new(error.to_string())
    }
}

pub(crate) fn required(text: &str, label: &str) -> Outcome<()> {
    if text.trim().is_empty() {
        return Err(Fault::new(format!("{label} must not be blank")));
    }
    Ok(())
}
