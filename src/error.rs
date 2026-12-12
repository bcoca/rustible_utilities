//! Error type shared by the argument-loading helpers.

use std::fmt;

/// Errors that can happen while obtaining or parsing module arguments.
#[derive(Debug)]
pub enum Error {
    /// The arguments could not be read (arg file missing, stdin closed, ...).
    Io(std::io::Error),
    /// The arguments were read but are not valid JSON for the target type
    /// (malformed JSON, missing required parameter, wrong type, ...).
    Json(serde_json::Error),
    /// The JSON was valid but did not follow the Ansible module arguments
    /// envelope, e.g. `ANSIBLE_MODULE_ARGS` was not an object.
    InvalidArgs(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Io(e) => write!(f, "unable to read module arguments: {e}"),
            Error::Json(e) => write!(f, "unable to parse module arguments as JSON: {e}"),
            Error::InvalidArgs(msg) => write!(f, "invalid module arguments: {msg}"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Error::Io(e) => Some(e),
            Error::Json(e) => Some(e),
            Error::InvalidArgs(_) => None,
        }
    }
}

impl From<std::io::Error> for Error {
    fn from(err: std::io::Error) -> Self {
        Error::Io(err)
    }
}

impl From<serde_json::Error> for Error {
    fn from(err: serde_json::Error) -> Self {
        Error::Json(err)
    }
}

/// Convenience alias for results using [`Error`].
pub type Result<T> = std::result::Result<T, Error>;
