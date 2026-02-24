use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize)]
pub struct UpdatePluginStatusRequest {
    pub status: String,
}

#[derive(Debug, Serialize)]
pub struct PluginResponse {
    pub id: String,
    pub owner_id: String,
    pub owner_username: String,
    pub name: String,
    pub description: Option<String>,
    pub homepage_url: Option<String>,
    pub repo_url: Option<String>,
    pub license: Option<String>,
    pub tags: Option<Vec<String>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Serialize)]
pub struct PublicPluginListItem {
    pub id: String,
    pub name: String,
    pub display_name: String,
    pub description: Option<String>,
    pub owner: OwnerSummary,
    pub pricing_type: String,
    pub total_downloads: i64,
    pub latest_stable_version: Option<String>,
    pub tags: Vec<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize)]
pub struct OwnerSummary {
    pub id: String,
    pub username: String,
    pub avatar_url: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct PublicPluginDetail {
    pub id: String,
    pub name: String,
    pub display_name: String,
    pub description: Option<String>,
    pub readme: Option<String>,
    pub license: Option<String>,
    pub license_type: Option<String>,
    pub homepage_url: Option<String>,
    pub repo_url: Option<String>,
    pub documentation_url: Option<String>,
    pub pricing_type: String,
    pub total_downloads: i64,
    pub owner: OwnerSummary,
    pub versions_count: usize,
    pub average_rating: Option<f32>,
    pub reviews_count: usize,
    pub tags: Vec<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[allow(unused)]
#[derive(Debug, Serialize)]
pub struct VersionSummary {
    pub version: String,
    pub published_at: DateTime<Utc>,
    pub yanked: bool,
    pub downloads_count: i64,
}
