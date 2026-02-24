use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct RegisterUserRequest {
    pub email: String,
    pub password: String,
    pub username: String,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct RegisterUserResponse {
    pub id: String,
    pub email: String,
    pub username: String,
    pub avatar_url: Option<String>,
    pub provider: String,
    pub access_token: String,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct UpdatePasswordRequest {
    pub email: String,
    pub old_password: String,
    pub new_password: String,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct LoginRequest {
    pub email: String,
    pub password: String,
}

#[derive(Serialize, Deserialize)]
pub struct OAuthParams {
    pub state: String,
    pub redirect_uri: Option<String>,
    pub origin_uri: String,
    pub code_challenge: String,
    pub client_type: String,
}

#[derive(Serialize, Deserialize)]
pub struct OAuthResponse {
    pub authorization_uri: String,
}

#[derive(Serialize, Deserialize)]
pub struct OAuthExchangeParams {
    pub code: String,
    pub state: String,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct OAuthDataResponse {
    pub access_token: String,
    pub refresh_token: String,
    pub token_type: String,
    pub expires_in: u64,
}

#[derive(Debug, Deserialize)]
pub struct RefreshTokenRequest {
    pub refresh_token: Option<String>,
}
