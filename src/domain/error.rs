use core::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DomainError {
    NotFound(String),
    AlreadyExists(String),
    Conflict(String),
    Unauthorized(String),
    Forbidden,
    Validation(String),
    Internal(String),
    Jwt(String),
}

impl fmt::Display for DomainError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DomainError::NotFound(s) => write!(f, "{}", s),
            DomainError::AlreadyExists(s) => write!(f, "{}", s),
            DomainError::Conflict(s) => write!(f, "{}", s),
            DomainError::Unauthorized(s) => write!(f, "{}", s),
            DomainError::Forbidden => write!(f, "Forbidden"),
            DomainError::Validation(s) => write!(f, "{}", s),
            DomainError::Internal(s) => write!(f, "{}", s),
            DomainError::Jwt(s) => write!(f, "{}", s),
        }
    }
}

impl std::error::Error for DomainError {}
