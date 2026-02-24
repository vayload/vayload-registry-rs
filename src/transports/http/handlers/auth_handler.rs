use crate::config::AppState;
use crate::domain::security::ClientType;
use crate::domain::{
    AuthUser, Email, KeyName, KeyScope, OAuthProvider, OAuthState, UserId, Username, AVATAR_URL_KEY, IS_LOGGED_IN_KEY,
    REFRESH_KEY, SESSION_KEY,
};
use crate::errors::AppError;
use crate::transports::http::dtos::auth::*;
use crate::transports::http::dtos::user::{
    ApiTokenPluginResponse, ApiTokenResponse, CreateApiTokenRequest, UserProfileResponse,
};
use crate::transports::http::middlewares::auth_guard::AuthGuard;
use crate::transports::http::model::{ErrorResponse, JsonResponse};

use actix_web::cookie::time::OffsetDateTime;
use actix_web::cookie::Cookie;
use actix_web::web::Data;
use actix_web::{http::StatusCode, web, Error, HttpRequest, HttpResponse, Result};
use std::ops::{Add, Sub};
use std::time::Duration;

#[derive(Debug, Clone, Copy)]
pub enum CookieKey {
    IsLogged,
    AvatarUrl,
    AccessToken,
    RefreshToken,
}

impl CookieKey {
    pub fn as_str(&self) -> &'static str {
        match self {
            CookieKey::IsLogged => IS_LOGGED_IN_KEY,
            CookieKey::AvatarUrl => AVATAR_URL_KEY,
            CookieKey::AccessToken => SESSION_KEY,
            CookieKey::RefreshToken => REFRESH_KEY,
        }
    }

    pub fn http_only(&self) -> bool {
        matches!(self, CookieKey::AccessToken)
    }
}

pub async fn get_user_profile(auth: AuthGuard, data: Data<AppState>) -> Result<HttpResponse> {
    let user_id = UserId::new(auth.user_id.clone());
    let auth_service = data.auth_service.clone();
    let user = auth_service
        .get_user(user_id)
        .await
        .map_err(|e| Error::from(AppError::Internal(format!("Failed to fetch profile: {}", e))))?;

    match user {
        Some(user) => {
            let user_profile = UserProfileResponse {
                id: user.id.as_str().to_string(),
                username: user.username.as_str().to_string(),
                email: user.email.as_str().to_string(),
                avatar_url: user.avatar_url,
                provider: user.provider.as_str().to_string(),
                provider_id: user.provider_id,
                created_at: user.created_at,
                last_login_at: user.last_login_at,
            };

            Ok(HttpResponse::Ok().json(JsonResponse::new(user_profile)))
        },
        _ => Ok(HttpResponse::NotFound().json(ErrorResponse::new("User not found", "USER_NOT_FOUND"))),
    }
}

pub async fn register_user(body: web::Json<RegisterUserRequest>, data: web::Data<AppState>) -> Result<HttpResponse> {
    let auth_service = data.auth_service.clone();
    let app_config = data.config.clone();

    let email = Email::new(body.email.clone()).map_err(|e| Error::from(AppError::Validation(e.to_string())))?;
    let username =
        Username::new(body.username.clone()).map_err(|e| Error::from(AppError::Validation(e.to_string())))?;
    let password_hash = body.password.clone();

    let user = auth_service
        .register_new_user(email, username, password_hash)
        .await
        .map_err(|e| Error::from(AppError::Internal(format!("Failed to register: {}", e))))?;

    send_auth_cookies(&user, &app_config.server.cookie_domain).await
}

pub async fn update_password(
    auth: AuthGuard,
    body: web::Json<UpdatePasswordRequest>,
    state: web::Data<AppState>,
) -> Result<HttpResponse> {
    let auth_service = state.auth_service.clone();
    let app_config = state.config.clone();

    let email = Email::new(auth.email.clone()).map_err(|e| Error::from(AppError::Validation(e.to_string())))?;
    let password_hash = body.new_password.clone();

    let user = auth_service
        .update_password(email, password_hash)
        .await
        .map_err(|e| Error::from(AppError::Internal(format!("Failed to update password: {}", e))))?;

    send_auth_cookies(&user, &app_config.server.cookie_domain).await
}

pub async fn login_with_password(state: web::Data<AppState>, body: web::Json<LoginRequest>) -> Result<HttpResponse> {
    let auth_service = state.auth_service.clone();
    let app_config = state.config.clone();

    let email = Email::new(body.email.clone()).map_err(|e| Error::from(AppError::Validation(e.to_string())))?;
    let password_hash = body.password.clone();

    let user = auth_service
        .login_with_password(email, password_hash)
        .await
        .map_err(|e| Error::from(AppError::Unauthorized(format!("Login failed: {}", e))))?;

    send_auth_cookies(&user, &app_config.server.cookie_domain).await
}

/// Login with oauth
pub async fn get_oauth_authorization_url(
    provider: web::Path<String>,
    body: web::Json<OAuthParams>,
    state: web::Data<AppState>,
) -> Result<HttpResponse> {
    let service = state.auth_service.clone();
    let provider = OAuthProvider::from_str(provider.into_inner().as_str())
        .map_err(|e| Error::from(AppError::Validation(e.to_string())))?;

    let raw_body = body.into_inner();
    let client_type = ClientType::from_str(raw_body.client_type.as_str())
        .map_err(|e| Error::from(AppError::Validation(e.to_string())))?;

    let state = OAuthState {
        origin_uri: raw_body.origin_uri,
        redirect_uri: raw_body.redirect_uri,
        code_challenge: raw_body.code_challenge,
        state: raw_body.state,
        client_type: client_type,
    };

    let auth_url = service
        .retrieve_oauth_authorization_uri(&provider, &state)
        .await
        .map_err(|e| Error::from(AppError::Validation(e.to_string())))?;

    Ok(HttpResponse::Ok().json(OAuthResponse { authorization_uri: auth_url.as_str().to_string() }))
}

/// Login with oauth (web)
pub async fn exchange_oauth_code(
    provider: web::Path<String>,
    params: web::Query<OAuthExchangeParams>,
    state: web::Data<AppState>,
) -> Result<HttpResponse> {
    let auth_service = state.auth_service.clone();
    let app_config = state.config.clone();

    let provider = OAuthProvider::from_str(provider.into_inner().as_str())
        .map_err(|e| Error::from(AppError::Validation(e.to_string())))?;

    let raw_params = params.into_inner();

    let oauth_state =
        OAuthState::from_base64(&raw_params.state).map_err(|e| Error::from(AppError::Validation(e.to_string())))?;

    let auth_user = auth_service
        .login_with_oauth(&provider, &raw_params.code, &oauth_state)
        .await
        .map_err(|e| Error::from(AppError::Unauthorized(format!("OAuth login failed: {}", e))))?;

    let response = send_auth_cookies(&auth_user, &app_config.server.cookie_domain).await?;

    let mut redirect = HttpResponse::Found();
    redirect.append_header((actix_web::http::header::LOCATION, oauth_state.origin_uri));

    for cookie in response.cookies() {
        redirect.cookie(cookie.clone());
    }

    Ok(redirect.finish())
}

/// Login with oauth (cli)
pub async fn exchange_oauth_code_raw(
    provider: web::Path<String>,
    params: web::Json<OAuthExchangeParams>,
    state: web::Data<AppState>,
) -> Result<HttpResponse> {
    let auth_service = state.auth_service.clone();

    let provider = OAuthProvider::from_str(provider.into_inner().as_str())
        .map_err(|e| Error::from(AppError::Validation(e.to_string())))?;

    let raw_params = params.into_inner();
    let oauth_state =
        OAuthState::from_base64(&raw_params.state).map_err(|e| Error::from(AppError::Validation(e.to_string())))?;

    let auth_user = auth_service
        .login_with_oauth(&provider, &raw_params.code, &oauth_state)
        .await
        .map_err(|e| Error::from(AppError::Unauthorized(format!("OAuth login failed: {}", e))))?;

    Ok(HttpResponse::Ok().json(OAuthDataResponse {
        access_token: auth_user.token.access_token,
        refresh_token: auth_user.token.refresh_token,
        token_type: "Bearer".to_string(),
        expires_in: auth_user.token.expires_in,
    }))
}

pub async fn refresh_token(
    req: HttpRequest,
    body: Option<web::Json<RefreshTokenRequest>>,
    state: Data<AppState>,
) -> Result<HttpResponse> {
    let token_from_cookie = req.cookie(CookieKey::RefreshToken.as_str()).map(|c| c.value().to_string());

    let (token, came_from_cookie) = if let Some(cookie_token) = token_from_cookie {
        (cookie_token, true)
    } else if let Some(body_token) = body {
        (body_token.refresh_token.clone().unwrap_or_default(), false)
    } else {
        return Ok(HttpResponse::Unauthorized().json(ErrorResponse::new(
            "Refresh token is required",
            "REFRESH_TOKEN_REQUIRED",
        )));
    };

    let auth_service = state.auth_service.clone();

    let new_token = auth_service
        .refresh_token(&token)
        .await
        .map_err(|e| AppError::Unauthorized(format!("Failed to refresh token: {}", e)))?;

    // Current request is from cookie, send new cookies
    if came_from_cookie {
        return send_refresh_cookies(&new_token, &state.config.server.cookie_domain).await;
    }

    // Current request is from header, send new token in the response body
    Ok(HttpResponse::Ok().json(OAuthDataResponse {
        access_token: new_token.token.access_token,
        refresh_token: new_token.token.refresh_token,
        token_type: "Bearer".to_string(),
        expires_in: new_token.token.expires_in,
    }))
}

pub async fn logout_user(auth: AuthGuard, state: Data<AppState>) -> Result<HttpResponse> {
    let user_id = UserId::new(auth.user_id);
    let auth_service = state.auth_service.clone();
    let app_config = state.config.clone();

    auth_service
        .logout_user(user_id)
        .await
        .map_err(|e| AppError::Internal(format!("Failed to logout user: {}", e)))?;

    remove_auth_cookies(&app_config.server.cookie_domain).await
}

async fn send_auth_cookies(user: &AuthUser, domain: &str) -> Result<HttpResponse> {
    let mut builder = HttpResponse::build(StatusCode::OK);
    let utc_now = OffsetDateTime::now_utc();

    builder.cookie(
        Cookie::build(CookieKey::IsLogged.as_str(), "true")
            .secure(true)
            .domain(domain)
            .path("/")
            .same_site(actix_web::cookie::SameSite::None)
            .expires(utc_now.clone().add(Duration::from_secs(user.token.expires_in)))
            .http_only(false)
            .finish(),
    );

    if let Some(avatar_url) = &user.user.avatar_url {
        builder.cookie(
            Cookie::build(CookieKey::AvatarUrl.as_str(), avatar_url.clone())
                .secure(true)
                .domain(domain)
                .path("/")
                .same_site(actix_web::cookie::SameSite::None)
                .expires(utc_now.clone().add(Duration::from_secs(user.token.refresh_token_expires_in)))
                .http_only(false)
                .finish(),
        );
    }

    builder.cookie(
        Cookie::build(
            CookieKey::AccessToken.as_str(),
            format!("Bearer {}", user.token.access_token),
        )
        .secure(true)
        .domain(domain)
        .path("/")
        .same_site(actix_web::cookie::SameSite::None)
        .expires(utc_now.clone().add(Duration::from_secs(user.token.expires_in)))
        .http_only(true)
        .finish(),
    );

    builder.cookie(
        Cookie::build(CookieKey::RefreshToken.as_str(), user.token.refresh_token.as_str())
            .secure(true)
            .domain(domain)
            .path("/")
            .same_site(actix_web::cookie::SameSite::None)
            .expires(utc_now.clone().add(Duration::from_secs(user.token.refresh_token_expires_in)))
            .http_only(true)
            .finish(),
    );

    let response = RegisterUserResponse {
        id: user.user.id.as_str().to_string(),
        email: user.user.email.as_str().to_string(),
        username: user.user.username.as_str().to_string(),
        access_token: user.token.access_token.clone(),
        provider: user.user.provider.as_str().to_string(),
        avatar_url: user.user.avatar_url.clone(),
    };

    Ok(builder.json(JsonResponse::new(response)))
}

async fn send_refresh_cookies(token_data: &AuthUser, domain: &str) -> Result<HttpResponse> {
    let mut builder = HttpResponse::Ok();
    let utc_now = OffsetDateTime::now_utc();

    builder.cookie(
        Cookie::build(CookieKey::IsLogged.as_str(), "true")
            .secure(true)
            .domain(domain)
            .path("/")
            .same_site(actix_web::cookie::SameSite::None)
            .expires(utc_now.clone().add(Duration::from_secs(token_data.token.expires_in)))
            .http_only(false)
            .finish(),
    );

    builder.cookie(
        Cookie::build(
            CookieKey::AccessToken.as_str(),
            format!("Bearer {}", token_data.token.access_token),
        )
        .secure(true)
        .domain(domain)
        .path("/")
        .same_site(actix_web::cookie::SameSite::None)
        .expires(utc_now + Duration::from_secs(token_data.token.expires_in))
        .http_only(true)
        .finish(),
    );

    builder.cookie(
        Cookie::build(CookieKey::RefreshToken.as_str(), token_data.token.refresh_token.clone())
            .secure(true)
            .domain(domain)
            .path("/")
            .same_site(actix_web::cookie::SameSite::None)
            .expires(utc_now + Duration::from_secs(token_data.token.refresh_token_expires_in))
            .http_only(true)
            .finish(),
    );

    Ok(builder.finish())
}

async fn remove_auth_cookies(domain: &str) -> Result<HttpResponse> {
    let mut builder = HttpResponse::build(StatusCode::OK);

    builder.cookie(expire_cookie(
        CookieKey::IsLogged.as_str().into(),
        CookieKey::IsLogged.http_only(),
        domain,
    ));
    builder.cookie(expire_cookie(
        CookieKey::AvatarUrl.as_str().into(),
        CookieKey::AvatarUrl.http_only(),
        domain,
    ));
    builder.cookie(expire_cookie(
        CookieKey::AccessToken.as_str().into(),
        CookieKey::AccessToken.http_only(),
        domain,
    ));
    builder.cookie(expire_cookie(
        CookieKey::RefreshToken.as_str().into(),
        CookieKey::RefreshToken.http_only(),
        domain,
    ));

    Ok(builder.finish())
}

fn expire_cookie(name: String, http_only: bool, domain: &str) -> Cookie<'static> {
    Cookie::build(name, "")
        .same_site(actix_web::cookie::SameSite::None)
        .expires(OffsetDateTime::now_utc().sub(Duration::from_hours(24 * 5)))
        .http_only(http_only)
        .domain(domain.to_string())
        .path("/")
        .finish()
}

/// ======================================= API TOKENS MANAGEMENT =======================================
/// List all API tokens for the authenticated user
pub async fn list_api_tokens(auth: AuthGuard, data: web::Data<AppState>) -> Result<HttpResponse> {
    let auth_service = data.auth_service.clone();
    let user_id = UserId::new(auth.user_id.clone());

    let tokens = auth_service
        .list_api_tokens(user_id)
        .await
        .map_err(|e| Error::from(AppError::Internal(format!("Failed to list API tokens: {}", e))))?;

    let responses: Vec<ApiTokenResponse> = tokens
        .into_iter()
        .map(|t| ApiTokenResponse {
            id: t.id.as_str().to_string(),
            name: t.name.as_str().to_string(),
            key_mask: "vr_**********".to_string(), // In a real app, this would be stored
            scope: vec![t.scope.as_str()],
            plugin: match t.scope.clone() {
                KeyScope::Plugin(id) => Some(ApiTokenPluginResponse { id: id.clone(), name: id }),
                _ => None,
            },
            enabled: !t.is_revoked(),
            created_at: t.created_at,
            last_used_at: t.last_used_at,
            expires_at: t.expires_at,
            revoked_at: t.revoked_at,
            revoked_reason: t.revoked_reason,
            key: None,
        })
        .collect();

    Ok(HttpResponse::Ok().json(JsonResponse::new(responses)))
}

/// Create a new API token for the authenticated user
pub async fn create_api_token(
    auth: AuthGuard,
    state: web::Data<AppState>,
    data: web::Json<CreateApiTokenRequest>,
) -> Result<HttpResponse> {
    let auth_service = state.auth_service.clone();

    let name = KeyName::new(data.name.clone());
    let name = name.map_err(|e| Error::from(AppError::Validation(e.to_string())))?;

    let scope_str = data.scope.as_ref().and_then(|s| s.first()).cloned().unwrap_or_else(|| "global".to_string());
    let scope = KeyScope::from_str(&scope_str).map_err(|e| Error::from(AppError::Validation(e.to_string())))?;

    let user_id = UserId::new(auth.user_id.clone());
    let token = auth_service
        .create_api_token(user_id.clone(), name.clone(), scope.clone())
        .await
        .map_err(|e| Error::from(AppError::Internal(format!("Failed to create API token: {}", e))))?;

    let api_token_response = ApiTokenResponse {
        id: token.id.as_str().to_string(),
        name: name.into_inner(),
        key_mask: token.key_mask,
        scope: vec![scope.as_str()],
        plugin: data.plugin_id.as_ref().map(|id| ApiTokenPluginResponse { id: id.clone(), name: id.clone() }),
        enabled: true,
        created_at: chrono::Utc::now(),
        last_used_at: None,
        expires_at: None,
        revoked_at: None,
        revoked_reason: None,
        key: Some(token.key_raw.clone()),
    };

    Ok(HttpResponse::Created().json(JsonResponse::new(api_token_response)))
}

/// Revoke an API token for the authenticated user
pub async fn revoke_api_token(
    auth: AuthGuard,
    data: web::Data<AppState>,
    token_id: web::Path<String>,
) -> Result<HttpResponse> {
    let auth_service = data.auth_service.clone();

    let user_id = UserId::new(auth.user_id.clone());
    let token_id = auth_service
        .revoke_api_token(user_id, token_id.into_inner())
        .await
        .map_err(|e| Error::from(AppError::Internal(format!("Failed to revoke API token: {}", e))))?;

    Ok(HttpResponse::Ok().json(JsonResponse::new(serde_json::json!({"id": token_id}))))
}

/// Delete an API token for the authenticated user
pub async fn delete_api_token(
    auth: AuthGuard,
    data: web::Data<AppState>,
    token_id: web::Path<String>,
) -> Result<HttpResponse> {
    let auth_service = data.auth_service.clone();

    let user_id = UserId::new(auth.user_id.clone());
    auth_service
        .delete_api_token(user_id, token_id.into_inner())
        .await
        .map_err(|e| Error::from(AppError::Internal(format!("Failed to delete API token: {}", e))))?;

    Ok(HttpResponse::NoContent().finish())
}
