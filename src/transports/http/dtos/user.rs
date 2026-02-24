use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize)]
pub struct UserProfileResponse {
    pub id: String,
    pub username: String,
    pub email: String,
    pub avatar_url: Option<String>,
    pub provider: String,
    pub provider_id: String,
    pub created_at: DateTime<Utc>,
    pub last_login_at: Option<DateTime<Utc>>,
}

#[allow(unused)]
#[derive(Debug, Deserialize)]
pub struct CreateApiTokenRequest {
    pub name: String,
    pub description: Option<String>,
    pub scope: Option<Vec<String>>,
    pub expires_at: Option<String>,
    pub plugin_id: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct ApiTokenResponse {
    pub id: String,
    pub name: String,
    pub key_mask: String,
    pub scope: Vec<String>,
    pub plugin: Option<ApiTokenPluginResponse>,
    pub enabled: bool,
    pub created_at: DateTime<Utc>,
    pub last_used_at: Option<DateTime<Utc>>,
    pub expires_at: Option<DateTime<Utc>>,
    pub revoked_at: Option<DateTime<Utc>>,
    pub revoked_reason: Option<String>,
    pub key: Option<String>, // Only present on creation
}

#[derive(Debug, Serialize)]
pub struct ApiTokenPluginResponse {
    pub id: String,
    pub name: String,
}

#[allow(unused)]
#[derive(Debug, Deserialize)]
pub struct UpdateProfileDto {
    pub username: Option<String>,
    pub avatar_url: Option<String>,
}
