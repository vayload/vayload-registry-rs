use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::prelude::FromRow;

#[derive(Debug, Serialize, Deserialize, FromRow, Clone)]
pub struct UserModel {
    pub id: String,
    pub username: String,
    pub password_hash: Option<String>,
    pub email: String,
    pub avatar_url: Option<String>,
    pub provider: String,
    pub provider_id: String,
    pub is_active: i32,
    pub role: String,
    pub verified_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub last_login_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Serialize, Deserialize, FromRow, Clone)]
pub struct RefreshTokenModel {
    pub id: String,
    pub token_hash: String,
    pub user_id: String,
    pub expires_at: DateTime<Utc>,
    pub created_at: DateTime<Utc>,
    pub revoked_at: Option<DateTime<Utc>>,
    pub revoked_reason: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, FromRow, Clone)]
pub struct PluginModel {
    pub id: String,
    pub owner_id: String,
    pub name: String,
    pub display_name: String,
    pub description: Option<String>,
    pub homepage_url: Option<String>,
    pub repo_url: Option<String>,
    pub documentation_url: Option<String>,
    pub readme: Option<String>,
    pub license: Option<String>,
    pub license_type: Option<String>,
    pub visibility: String,
    pub tags: Option<String>, // JSON string
    pub status: String,
    pub pricing_type: String,
    pub total_downloads: i64,
    pub latest_stable_version: Option<String>,
    pub latest_beta_version: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Serialize, Deserialize, FromRow, Clone)]
pub struct PluginWithWithOwnerModel {
    pub id: String,
    pub owner_id: String,
    pub owner_username: String,
    pub owner_avatar_url: Option<String>,
    pub name: String,
    pub display_name: String,
    pub description: Option<String>,
    pub homepage_url: Option<String>,
    pub repo_url: Option<String>,
    pub documentation_url: Option<String>,
    pub readme: Option<String>,
    pub license: Option<String>,
    pub license_type: Option<String>,
    pub visibility: String,
    pub tags: Option<String>,
    pub status: String,
    pub pricing_type: String,
    pub total_downloads: i64,
    pub latest_stable_version: Option<String>,
    pub latest_beta_version: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, Deserialize, FromRow, Clone)]
pub struct PluginVersionModel {
    pub id: String,
    pub plugin_id: String,
    pub version: String,
    pub published_at: DateTime<Utc>,
    pub yanked: i32,
    pub yank_reason: Option<String>,
    pub status: String,
    pub manifest_json: String,
    pub sha256: String,
    pub filename: String,
    pub size_bytes: i64,
    pub total_files: i32,
    pub downloads_count: i32,
    pub min_app_version: Option<String>,
    pub max_app_version: Option<String>,
    pub changelog: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, Deserialize, FromRow, Clone)]
pub struct ApiTokenModel {
    pub id: String,
    pub user_id: String,
    pub key_hash: String,
    pub plugin_id: Option<String>,
    pub key_mask: String,
    pub name: String,
    pub scope: String,
    pub description: String,
    pub enabled: i32,
    pub created_at: DateTime<Utc>,
    pub last_used_at: Option<DateTime<Utc>>,
    pub expires_at: Option<DateTime<Utc>>,
    pub revoked_at: Option<DateTime<Utc>>,
    pub revoked_reason: Option<String>,
}
