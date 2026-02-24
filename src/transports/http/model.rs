use std::fmt;

use actix_web::http::StatusCode;
use actix_web::{HttpResponse, ResponseError};
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct JsonResponse<T: Serialize> {
    pub status: &'static str,
    pub data: T,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub meta: Option<JsonResponseMeta>,
}

#[derive(Debug, Serialize)]
pub struct JsonResponseMeta {
    pub request_id: Option<String>,
}

impl JsonResponseMeta {
    #[allow(unused)]
    pub fn new() -> Self {
        Self { request_id: None }
    }

    #[allow(dead_code)]
    pub fn with_request_id(request_id: String) -> Self {
        Self { request_id: Some(request_id) }
    }
}

impl<T: Serialize> JsonResponse<T> {
    pub fn new(data: T) -> Self {
        Self { status: "success", data, meta: None }
    }

    pub fn success(data: T) -> Self {
        Self { status: "success", data, meta: None }
    }
}

#[derive(Debug, Serialize)]
pub struct ErrorResponse {
    pub status: &'static str,
    pub error: ApiError,
    #[serde(skip)]
    pub status_code: StatusCode,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub meta: Option<ApiErrorMeta>,
}

impl ErrorResponse {
    pub fn new(message: &str, code: &str) -> Self {
        Self {
            status: "error",
            error: ApiError {
                message: message.to_string(),
                code: code.to_string(),
                sub_code: None,
                details: None,
            },
            meta: None,
            status_code: StatusCode::INTERNAL_SERVER_ERROR,
        }
    }

    pub fn with_status_code(mut self, status_code: StatusCode) -> Self {
        self.status_code = status_code;
        self
    }

    #[allow(unused)]
    pub fn with_meta(mut self, meta: ApiErrorMeta) -> Self {
        self.meta = Some(meta);
        self
    }

    #[allow(unused)]
    pub fn with_sub_code(mut self, sub_code: String) -> Self {
        self.error.sub_code = Some(sub_code);
        self
    }

    #[allow(unused)]
    pub fn with_details(mut self, details: serde_json::Value) -> Self {
        self.error.details = Some(details);
        self
    }
}

impl fmt::Display for ErrorResponse {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}", serde_json::to_string(self).unwrap())
    }
}

impl ResponseError for ErrorResponse {
    fn status_code(&self) -> StatusCode {
        self.status_code
    }

    fn error_response(&self) -> HttpResponse {
        HttpResponse::build(self.status_code()).json(self)
    }
}

#[derive(Debug, Serialize)]
pub struct ApiError {
    pub message: String,
    pub code: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sub_code: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<serde_json::Value>,
}

#[derive(Debug, Serialize)]
pub struct ApiErrorMeta {
    pub request_id: String,
}
