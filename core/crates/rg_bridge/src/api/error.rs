//! The error Dart receives.

/// What a failed call asks the interface to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BridgeErrorKind {
    /// An id or a field reference sent by Dart is not well formed.
    InvalidArgument,
    /// The core refused the call: a missing or damaged file, an edit that does not apply.
    Core,
    /// The check has errors, so the PDF is refused; the message names them.
    NotReady,
    /// A session was used after a call on it panicked; open the resume again.
    SessionPoisoned,
    /// The PDF has pages but no text layer: it is a scan, and reading pictures is not supported.
    ImportNoTextLayer,
    /// The file cannot be read or is not a kind that can be imported; the message says why.
    ImportUnreadable,
    /// The source holds no text to build a resume from.
    ImportEmpty,
}

/// Why a call failed. The message is for display; the kind says what to do about it.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{message}")]
pub struct BridgeError {
    /// What kind of failure.
    pub kind: BridgeErrorKind,
    /// A sentence for the user or the log.
    pub message: String,
}

impl BridgeError {
    pub(crate) fn invalid_argument(message: String) -> Self {
        Self {
            kind: BridgeErrorKind::InvalidArgument,
            message,
        }
    }

    pub(crate) fn core(message: String) -> Self {
        Self {
            kind: BridgeErrorKind::Core,
            message,
        }
    }

    pub(crate) fn import_unreadable(message: String) -> Self {
        Self {
            kind: BridgeErrorKind::ImportUnreadable,
            message,
        }
    }

    pub(crate) fn session_poisoned() -> Self {
        Self {
            kind: BridgeErrorKind::SessionPoisoned,
            message: "the session is no longer usable".to_owned(),
        }
    }
}

impl From<rg_session::SessionError> for BridgeError {
    fn from(error: rg_session::SessionError) -> Self {
        use rg_import::ImportError;
        let kind = match &error {
            rg_session::SessionError::NotReady(_) => BridgeErrorKind::NotReady,
            rg_session::SessionError::Import(ImportError::NoTextLayer) => {
                BridgeErrorKind::ImportNoTextLayer
            }
            rg_session::SessionError::Import(ImportError::EmptyText) => {
                BridgeErrorKind::ImportEmpty
            }
            rg_session::SessionError::Import(_) => BridgeErrorKind::ImportUnreadable,
            _ => BridgeErrorKind::Core,
        };
        Self {
            kind,
            message: error.to_string(),
        }
    }
}

impl From<rg_model::ParseError> for BridgeError {
    fn from(error: rg_model::ParseError) -> Self {
        Self::invalid_argument(error.to_string())
    }
}
