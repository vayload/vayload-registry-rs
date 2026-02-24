use crate::domain::{
    entities::plugin::{Plugin, PluginId, PluginName, PluginStatus, PluginVersion},
    DomainError,
};
use async_trait::async_trait;

#[async_trait]
pub trait PluginRepository: Send + Sync {
    async fn create(&self, plugin: Plugin) -> Result<Plugin, DomainError>;

    async fn get_by_id(&self, id: &PluginId) -> Result<Option<Plugin>, DomainError>;

    async fn get_by_name(&self, name: &PluginName) -> Result<Option<Plugin>, DomainError>;

    async fn get_by_name_and_version(&self, name: &PluginName, version: &str) -> Result<Option<Plugin>, DomainError>;

    async fn has_version_uploaded(&self, name: &PluginName, version: &str) -> Result<bool, DomainError>;

    async fn list_by_owner(&self, owner_id: &str) -> Result<Vec<Plugin>, DomainError>;

    async fn update_status(&self, id: &PluginId, status: PluginStatus) -> Result<(), DomainError>;

    async fn delete(&self, id: &PluginId) -> Result<(), DomainError>;

    async fn search(&self, query: &str) -> Result<Vec<Plugin>, DomainError>;

    async fn create_version(&self, version: PluginVersion) -> Result<PluginVersion, DomainError>;

    async fn get_version(&self, plugin_id: &PluginId, version: &str) -> Result<Option<PluginVersion>, DomainError>;

    async fn search_with_filters(&self, filter: PluginFilter) -> Result<Vec<Plugin>, DomainError>;

    async fn update_downloads(&self, plugin_id: &PluginId, version: &str, downloads: u32) -> Result<(), DomainError>;

    async fn update_latest_versions(&self, plugin_id: &PluginId, latest_versions: String) -> Result<(), DomainError>;
}

pub struct PluginFilter {
    pub query: Option<String>,
    pub category: Option<String>,
    pub plugin_type: Option<String>, // "free" or "paid"
    pub limit: u32,
    pub offset: u32,
}
