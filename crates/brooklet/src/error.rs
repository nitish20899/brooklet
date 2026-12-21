//! One kind of error for the whole server: what to tell the person, the HTTP status to send it with,
//! and a short code the page can act on.

use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub struct Fail {
    /// The HTTP status. `None` is something nobody planned for: it is sent as 500 and written to the log.
    pub status: Option<u16>,
    pub message: String,
    pub code: Option<String>,
}

pub type Res<T> = Result<T, Fail>;

impl Fail {
    /// An error worded for a person, with no code.
    pub fn new(status: u16, message: impl Into<String>) -> Self {
        Fail {
            status: Some(status),
            message: message.into(),
            code: None,
        }
    }

    /// An error worded for a person, with a code the page knows.
    pub fn coded(status: u16, message: impl Into<String>, code: &str) -> Self {
        Fail {
            status: Some(status),
            message: message.into(),
            code: if code.is_empty() {
                None
            } else {
                Some(code.to_string())
            },
        }
    }

    /// Something that should not happen, such as a file that cannot be read.
    pub fn internal(message: impl Into<String>) -> Self {
        Fail {
            status: None,
            message: message.into(),
            code: None,
        }
    }

    pub fn is(&self, code: &str) -> bool {
        self.code.as_deref() == Some(code)
    }
}

impl fmt::Display for Fail {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for Fail {}
