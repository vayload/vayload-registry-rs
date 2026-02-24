use thiserror::Error;

use crate::domain::DomainError;

#[allow(unused)]
#[derive(Error, Debug)]
pub enum AppError {
    #[error("Transaction failed")]
    Transaction,

    // ===== Resources =====
    #[error("Not found: {0}")]
    NotFound(String),

    #[error("Conflict: {0}")]
    Conflict(String),

    #[error("Already exists: {0}")]
    AlreadyExists(String),

    // ===== Auth / Security =====
    #[error("Unauthorized: {0}")]
    Unauthorized(String),

    #[error("Forbidden")]
    Forbidden,

    #[error("Invalid credentials")]
    InvalidCredentials,

    #[error("JWT error: {0}")]
    JwtError(#[from] jsonwebtoken::errors::Error),

    #[error("Token expired")]
    TokenExpired,

    // ===== Validation =====
    #[error("Validation error: {0}")]
    Validation(String),

    #[error("Invalid input: {0}")]
    InvalidInput(String),

    #[error("Missing required field: {0}")]
    MissingField(String),

    // ===== External / Infra =====
    #[error("External service error: {0}")]
    ExternalService(String),

    #[error("Timeout")]
    Timeout,

    #[error("Rate limit exceeded")]
    RateLimited,

    // ===== Internal =====
    #[error("{0}")]
    Internal(String),
}

impl AppError {
    pub fn from_domain_error(err: DomainError) -> Self {
        match err {
            DomainError::Internal(err) => Self::Internal(err),
            DomainError::AlreadyExists(err) => Self::AlreadyExists(err),
            DomainError::Conflict(err) => Self::Conflict(err),
            DomainError::Jwt(err) => Self::Unauthorized(err),
            DomainError::Validation(err) => Self::Validation(err),
            DomainError::Unauthorized(err) => Self::Unauthorized(err),
            DomainError::NotFound(err) => Self::NotFound(err),
            DomainError::Forbidden => Self::Forbidden,
        }
    }
}

impl actix_web::ResponseError for AppError {
    fn error_response(&self) -> actix_web::HttpResponse {
        use crate::transports::http::model::{ApiError, ApiErrorMeta, ErrorResponse};
        use actix_web::http::StatusCode;

        let (status, error_code) = match self {
            // Database
            AppError::Transaction => (StatusCode::INTERNAL_SERVER_ERROR, "DB_ERROR"),

            // Resources
            AppError::NotFound(_) => (StatusCode::NOT_FOUND, "NOT_FOUND"),
            AppError::Conflict(_) | AppError::AlreadyExists(_) => (StatusCode::CONFLICT, "CONFLICT"),

            // Auth
            AppError::Unauthorized(_)
            | AppError::InvalidCredentials
            | AppError::JwtError(_)
            | AppError::TokenExpired => (StatusCode::UNAUTHORIZED, "UNAUTHORIZED"),

            AppError::Forbidden => (StatusCode::FORBIDDEN, "FORBIDDEN"),

            // Validation
            AppError::Validation(_) | AppError::InvalidInput(_) | AppError::MissingField(_) => {
                (StatusCode::BAD_REQUEST, "VALIDATION_ERROR")
            },

            // External
            AppError::Timeout => (StatusCode::GATEWAY_TIMEOUT, "TIMEOUT"),
            AppError::RateLimited => (StatusCode::TOO_MANY_REQUESTS, "RATE_LIMITED"),
            AppError::ExternalService(_) => (StatusCode::BAD_GATEWAY, "EXTERNAL_SERVICE_ERROR"),

            // Internal
            AppError::Internal(_) => (StatusCode::INTERNAL_SERVER_ERROR, "INTERNAL_ERROR"),
        };

        println!("error: {:#?}", self);

        let error_response = ErrorResponse {
            status: "error",
            status_code: status,
            error: ApiError {
                message: self.to_string(),
                code: error_code.to_string(),
                sub_code: None,
                details: None,
            },
            meta: Some(ApiErrorMeta { request_id: ulid::Ulid::new().to_string().to_lowercase() }),
        };

        actix_web::HttpResponse::build(status).json(error_response)
    }
}
