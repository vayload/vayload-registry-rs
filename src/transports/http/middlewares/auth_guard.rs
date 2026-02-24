use crate::config::AppState;
use crate::domain::entities::api_token::API_TOKEN_PREFIX;
use crate::domain::security::AuthType;
use crate::domain::{JwtManager, KeyScope, SESSION_KEY};
use crate::transports::http::model::ErrorResponse;
use actix_web::dev::Payload;
use actix_web::http::StatusCode;
use actix_web::{http, web, FromRequest, HttpRequest};
use futures_util::future::{ready, Ready};

pub struct AuthGuard {
    pub user_id: String,
    pub email: String,
}

impl FromRequest for AuthGuard {
    type Error = actix_web::Error;
    type Future = Ready<Result<Self, Self::Error>>;

    fn from_request(req: &HttpRequest, _: &mut Payload) -> Self::Future {
        let token = req
            .cookie(SESSION_KEY)
            .map(|c| c.value().to_string())
            .or_else(|| {
                req.headers().get(http::header::AUTHORIZATION).and_then(|h| h.to_str().ok()).map(|h| h.to_string())
            })
            .and_then(|h| {
                if h.starts_with("Bearer ") {
                    Some(h[7..].to_string())
                } else {
                    None
                }
            });

        if token.is_none() {
            return ready(Err(ErrorResponse::new(
                "You are not logged in, please provide access token",
                "MISSING_ACCESS_TOKEN",
            )
            .with_status_code(StatusCode::UNAUTHORIZED)
            .into()));
        }

        let data = match req.app_data::<web::Data<AppState>>() {
            Some(data) => data,
            None => {
                return ready(Err(ErrorResponse::new(
                    "Internal configuration error",
                    "INTERNAL_ERROR",
                )
                .with_status_code(StatusCode::UNAUTHORIZED)
                .into()))
            },
        };

        let jwt_manager = data.jwt_manager.clone();

        match jwt_manager.verify_token(token.as_deref().unwrap()) {
            Ok(decoded) => ready(Ok(AuthGuard {
                user_id: decoded.sub.clone(),
                email: decoded.sub.clone(),
            })),
            Err(_) => ready(Err(ErrorResponse::new("Invalid token", "INVALID_ACCESS_TOKEN")
                .with_status_code(StatusCode::UNAUTHORIZED)
                .into())),
        }
    }
}

pub struct AuthContext {
    pub auth_type: AuthType,
    pub user_id: String,
    pub scope: Option<KeyScope>,
}

use futures_util::future::LocalBoxFuture;

impl FromRequest for AuthContext {
    type Error = actix_web::Error;
    type Future = LocalBoxFuture<'static, Result<Self, Self::Error>>;

    fn from_request(req: &HttpRequest, _: &mut Payload) -> Self::Future {
        let req = req.clone();

        Box::pin(async move {
            let token = req
                .cookie(SESSION_KEY)
                .map(|c| c.value().to_string())
                .or_else(|| {
                    req.headers().get(http::header::AUTHORIZATION).and_then(|h| h.to_str().ok()).map(|h| h.to_string())
                })
                .and_then(|h| {
                    if h.starts_with("Bearer ") {
                        Some(h[7..].to_string())
                    } else {
                        None
                    }
                });

            let access_token = token.ok_or_else(|| {
                ErrorResponse::new(
                    "You are not logged in, please provide access token",
                    "MISSING_ACCESS_TOKEN",
                )
                .with_status_code(StatusCode::UNAUTHORIZED)
            })?;

            let state = req
                .app_data::<web::Data<AppState>>()
                .ok_or_else(|| {
                    ErrorResponse::new("Internal configuration error", "INTERNAL_ERROR")
                        .with_status_code(StatusCode::UNAUTHORIZED)
                })?
                .clone();

            if access_token.starts_with(API_TOKEN_PREFIX) {
                let api_token = state.auth_service.validate_api_token(&access_token).await.map_err(|_| {
                    ErrorResponse::new("Invalid token", "INVALID_ACCESS_TOKEN")
                        .with_status_code(StatusCode::UNAUTHORIZED)
                })?;

                if let Err(e) = state.auth_service.mark_api_token_as_used(api_token.id.as_str().to_string()).await {
                    tracing::error!("Failed to mark API token as used: {}", e);
                }

                return Ok(AuthContext {
                    auth_type: AuthType::ApiToken,
                    user_id: api_token.user_id.as_str().to_string(),
                    scope: Some(api_token.scope.clone()),
                });
            }

            let decoded = state.jwt_manager.verify_token(&access_token).map_err(|_| {
                ErrorResponse::new("Invalid token", "INVALID_ACCESS_TOKEN").with_status_code(StatusCode::UNAUTHORIZED)
            })?;

            Ok(AuthContext {
                auth_type: AuthType::User,
                user_id: decoded.sub.clone(),
                scope: None,
            })
        })
    }
}
