//! Storage errors. The UI only ever sees the short code, never the detail (privacy: details may hold names).

use std::io;

#[derive(Debug)]
pub enum Error {
    NotFound,
    /// An existing file that cannot be read as text: it is never saved over.
    Unreadable,
    /// A name or path that is invalid, escapes the storage folders or is reserved.
    BadName,
    DiskFull,
    /// The database is unreadable or from a newer app. Nothing is overwritten until the user chooses Repair.
    NeedsRepair,
    /// Delete forever and Empty Trash must be confirmed by the user.
    ConfirmRequired,
    Io(io::Error),
    Db(String),
}

pub type Result<T> = std::result::Result<T, Error>;

impl Error {
    pub fn code(&self) -> &'static str {
        match self {
            Error::NotFound => "not_found",
            Error::Unreadable => "unreadable",
            Error::BadName => "bad_name",
            Error::DiskFull => "disk_full",
            Error::NeedsRepair => "needs_repair",
            Error::ConfirmRequired => "confirm_required",
            Error::Io(_) => "io",
            Error::Db(_) => "db",
        }
    }
}

impl From<io::Error> for Error {
    fn from(error: io::Error) -> Self {
        if error.kind() == io::ErrorKind::StorageFull {
            Error::DiskFull
        } else {
            Error::Io(error)
        }
    }
}

impl From<rusqlite::Error> for Error {
    fn from(error: rusqlite::Error) -> Self {
        use rusqlite::ErrorCode::{DatabaseCorrupt, DiskFull, NotADatabase};
        match error.sqlite_error_code() {
            Some(DiskFull) => Error::DiskFull,
            Some(DatabaseCorrupt | NotADatabase) => Error::NeedsRepair,
            // The message is dropped on purpose: it can quote row content.
            _ => Error::Db(format!("{:?}", error.sqlite_error_code())),
        }
    }
}
