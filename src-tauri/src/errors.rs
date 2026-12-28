use serde::Serialize;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum AppError {
    #[error("Invalid amount: {0}")]
    InvalidAmount(String),
    #[error("Invalid exchange rate: {0}")]
    InvalidRate(String),
    #[error("Invalid denomination scale: {0}")]
    InvalidScale(String),
    #[error("Calculation overflow")]
    Overflow,
    #[error("Rate request failed: {0}")]
    Http(String),
    #[error("Rate request timed out")]
    Timeout,
    #[error("The bank returned HTTP status {0}")]
    HttpStatus(u16),
    #[error("StatusBank response exceeded the 8 MiB limit")]
    ResponseTooLarge,
    #[error("StatusBank rate data assignment was not found")]
    MissingAssignment,
    #[error("StatusBank rate data is malformed JSON")]
    MalformedJson,
    #[error("StatusBank rate data is missing field: {0}")]
    MissingField(String),
    #[error("StatusBank rate data has invalid field: {0}")]
    InvalidField(String),
    #[error("Local state could not be read or written: {0}")]
    Persistence(String),
    #[error("Could not open StatusBank rates page: {0}")]
    ExternalOpen(String),
    #[error("A rate refresh is already in progress")]
    RefreshInProgress,
    #[error("Internal application error: {0}")]
    Internal(String),
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct AppErrorPayload {
    pub code: String,
    pub message: String,
}

impl AppError {
    pub fn payload(&self) -> AppErrorPayload {
        let code = match self {
            Self::InvalidAmount(_) => "invalid_amount",
            Self::InvalidRate(_) => "invalid_rate",
            Self::InvalidScale(_) => "invalid_scale",
            Self::Overflow => "overflow",
            Self::Http(_) => "http_error",
            Self::Timeout => "timeout",
            Self::HttpStatus(_) => "http_status",
            Self::ResponseTooLarge => "response_too_large",
            Self::MissingAssignment => "missing_assignment",
            Self::MalformedJson => "malformed_json",
            Self::MissingField(_) => "missing_field",
            Self::InvalidField(_) => "invalid_field",
            Self::Persistence(_) => "persistence_error",
            Self::ExternalOpen(_) => "external_open_error",
            Self::RefreshInProgress => "refresh_in_progress",
            Self::Internal(_) => "internal_error",
        };
        AppErrorPayload {
            code: code.to_owned(),
            message: self.to_string(),
        }
    }
}
