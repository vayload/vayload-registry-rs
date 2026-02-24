use chrono::{DateTime, Utc};

use crate::domain::error::DomainError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginId(String);

impl PluginId {
    pub fn new(id: String) -> Self {
        Self(id)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn into_inner(self) -> String {
        self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginName(String);

impl PluginName {
    pub fn new(name: String) -> Result<Self, DomainError> {
        if name.is_empty() {
            return Err(DomainError::Validation("Plugin name cannot be empty".to_string()));
        }
        if !name.chars().all(|c| c.is_alphanumeric() || c == '-' || c == '@') {
            return Err(DomainError::Validation(
                "Plugin name can only contain alphanumeric characters and hyphens".to_string(),
            ));
        }
        Ok(Self(name))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn into_inner(self) -> String {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginStatus {
    Draft,
    Published,
    Deprecated,
    Archived,
    Yanked,
}

impl PluginStatus {
    pub fn as_str(&self) -> &str {
        match self {
            PluginStatus::Draft => "draft",
            PluginStatus::Published => "published",
            PluginStatus::Deprecated => "deprecated",
            PluginStatus::Archived => "archived",
            PluginStatus::Yanked => "yanked",
        }
    }

    pub fn from_str(s: &str) -> Result<Self, DomainError> {
        match s {
            "draft" => Ok(PluginStatus::Draft),
            "published" => Ok(PluginStatus::Published),
            "deprecated" => Ok(PluginStatus::Deprecated),
            "archived" => Ok(PluginStatus::Archived),
            "yanked" => Ok(PluginStatus::Yanked),
            _ => Err(DomainError::Validation("Invalid plugin status".to_string())),
        }
    }

    pub fn can_transition_to(&self, next: PluginStatus) -> bool {
        match (self, next) {
            (PluginStatus::Draft, PluginStatus::Published) => true,
            (PluginStatus::Published, PluginStatus::Deprecated) => true,
            (PluginStatus::Published, PluginStatus::Archived) => true,
            (PluginStatus::Deprecated, PluginStatus::Archived) => true,
            (_, PluginStatus::Yanked) => true,
            (a, b) => a.eq(&b),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginVisibility {
    Public,
    Private,
}

impl PluginVisibility {
    pub fn as_str(&self) -> &str {
        match self {
            PluginVisibility::Public => "public",
            PluginVisibility::Private => "private",
        }
    }

    pub fn from_str(s: &str) -> Result<Self, DomainError> {
        match s {
            "public" => Ok(PluginVisibility::Public),
            "private" => Ok(PluginVisibility::Private),
            _ => Err(DomainError::Validation("Invalid plugin visibility".to_string())),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PluginOwner {
    pub id: String,
    pub username: String,
}

impl PluginOwner {
    pub fn new(id: String, username: String) -> Self {
        PluginOwner { id, username }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Plugin {
    pub id: PluginId,
    pub name: PluginName,
    pub owner: PluginOwner,
    pub description: Option<String>,
    pub homepage_url: Option<String>,
    pub repo_url: Option<String>,
    pub documentation_url: Option<String>,
    pub readme: Option<String>,
    pub license: Option<String>,
    pub visibility: PluginVisibility,
    pub status: PluginStatus,
    pub tags: Option<Vec<String>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,

    // for fast reading
    pub latest_stable_version: Option<String>,
    pub latest_beta_version: Option<String>,
}

impl Plugin {
    pub fn new(
        id: PluginId,
        name: PluginName,
        owner: PluginOwner,
        description: Option<String>,
        homepage_url: Option<String>,
        repo_url: Option<String>,
        documentation_url: Option<String>,
        readme: Option<String>,
        license: Option<String>,
        visibility: PluginVisibility,
        tags: Option<Vec<String>>,
    ) -> Self {
        Self {
            id,
            owner,
            name,
            description,
            homepage_url,
            repo_url,
            documentation_url,
            readme,
            license,
            visibility,
            status: PluginStatus::Draft,
            tags,
            created_at: Utc::now(),
            updated_at: Utc::now(),

            latest_stable_version: None,
            latest_beta_version: None,
        }
    }

    pub fn update_latest_versions(&mut self, stable_version: Option<String>, beta_version: Option<String>) {
        if stable_version.is_some() {
            self.latest_stable_version = stable_version;
        }
        if beta_version.is_some() {
            self.latest_beta_version = beta_version;
        }
    }

    pub fn update(
        &mut self,
        name: Option<PluginName>,
        description: Option<String>,
        homepage_url: Option<String>,
        repo_url: Option<String>,
        documentation_url: Option<String>,
        readme: Option<String>,
        license: Option<String>,
        visibility: Option<PluginVisibility>,
        status: Option<PluginStatus>,
        tags: Option<Vec<String>>,
    ) {
        if let Some(n) = name {
            self.name = n;
        }
        if description.is_some() {
            self.description = description;
        }
        if homepage_url.is_some() {
            self.homepage_url = homepage_url;
        }
        if repo_url.is_some() {
            self.repo_url = repo_url;
        }
        if documentation_url.is_some() {
            self.documentation_url = documentation_url;
        }
        if readme.is_some() {
            self.readme = readme;
        }
        if license.is_some() {
            self.license = license;
        }
        if let Some(v) = visibility {
            self.visibility = v;
        }
        if let Some(s) = status {
            self.status = s;
        }
        if tags.is_some() {
            self.tags = tags;
        }
        self.updated_at = Utc::now();
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginVersionStatus {
    Draft,
    Beta,
    Stable,
    Deprecated,
}

impl PluginVersionStatus {
    pub fn new(status: &str) -> Self {
        match status {
            "draft" => PluginVersionStatus::Draft,
            "beta" => PluginVersionStatus::Beta,
            "stable" => PluginVersionStatus::Stable,
            "deprecated" => PluginVersionStatus::Deprecated,
            _ => PluginVersionStatus::Draft,
        }
    }

    pub fn as_str(&self) -> &str {
        match self {
            PluginVersionStatus::Draft => "draft",
            PluginVersionStatus::Beta => "beta",
            PluginVersionStatus::Stable => "stable",
            PluginVersionStatus::Deprecated => "deprecated",
        }
    }
}

impl Default for PluginVersionStatus {
    fn default() -> Self {
        PluginVersionStatus::Draft
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PluginVersion {
    pub id: String, // ULID
    pub plugin_id: PluginId,
    pub version: String, // SemVer string
    pub published_at: DateTime<Utc>,
    pub yanked: bool,
    pub yank_reason: Option<String>,
    pub manifest_json: String,
    pub sha256: String,
    pub filename: String,
    pub status: PluginVersionStatus,
    pub size_bytes: i64,
    pub total_files: i32,
    pub downloads_count: i32,
    pub min_app_version: Option<String>,
    pub max_app_version: Option<String>,
    pub changelog: Option<String>,
}

impl PluginVersion {
    pub fn new(
        id: String,
        plugin_id: PluginId,
        version: String,
        manifest_json: String,
        sha256: String,
        filename: String,
        size_bytes: i64,
        total_files: i32,
        min_app_version: Option<String>,
        max_app_version: Option<String>,
        changelog: Option<String>,
    ) -> Self {
        Self {
            id,
            plugin_id,
            version,
            published_at: Utc::now(),
            yanked: false,
            yank_reason: None,
            manifest_json,
            status: PluginVersionStatus::default(),
            sha256,
            filename,
            size_bytes,
            total_files,
            downloads_count: 0,
            min_app_version,
            max_app_version,
            changelog,
        }
    }

    pub fn update_status(&mut self, status: PluginVersionStatus) {
        self.status = status;
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PluginMeta {
    pub id: PluginId,
    pub version: String,
    pub sha256: String,
    pub size_bytes: i64,
}

use std::str::FromStr;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VersionMatcher {
    // Alpha,
    Beta,
    // Rc,
    // Latest,
    Stable,
    ExactVersion(String),
}

#[derive(Debug)]
pub enum VersionParseError {
    InvalidFormat,
}

impl VersionMatcher {
    pub fn from_option(version: Option<&str>) -> Self {
        version.map_or(VersionMatcher::Stable, |v| {
            VersionMatcher::from_str(v).unwrap_or(VersionMatcher::Stable)
        })
    }
}

impl FromStr for VersionMatcher {
    type Err = VersionParseError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let lower = s.to_lowercase();
        match lower.as_str() {
            // "alpha" => Ok(VersionMatcher::Alpha),
            "beta" => Ok(VersionMatcher::Beta),
            // "rc" => Ok(VersionMatcher::Rc),
            // "latest" => Ok(VersionMatcher::Latest),
            "stable" => Ok(VersionMatcher::Stable),
            _ => {
                if s.chars().all(|c| c.is_digit(10) || c == '.') && s.matches('.').count() == 2 {
                    Ok(VersionMatcher::ExactVersion(s.to_string()))
                } else {
                    Err(VersionParseError::InvalidFormat)
                }
            },
        }
    }
}
