use crate::errors::AppError;
use actix_web::Error as ActixError;
use actix_web::{HttpResponse, Result};

pub async fn not_found() -> Result<HttpResponse> {
    Err(ActixError::from(AppError::NotFound("Not found".to_string())))
}
