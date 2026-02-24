use async_trait::async_trait;
use chrono::Utc;
use libsql::{Connection, Value, de, params};

use crate::{
    domain::{
        DomainError, Plugin, PluginId, PluginName, PluginOwner, PluginRepository, PluginStatus, PluginVersion,
        PluginVersionStatus, PluginVisibility,
    },
    infrastructure::repositories::libsql::models::{PluginModel, PluginVersionModel, PluginWithWithOwnerModel},
};

impl PluginVersionModel {
    pub fn try_into_version(self) -> Result<PluginVersion, DomainError> {
        Ok(PluginVersion {
            id: self.id,
            plugin_id: PluginId::new(self.plugin_id),
            version: self.version,
            published_at: self.published_at,
            yanked: self.yanked != 0,
            yank_reason: self.yank_reason,
            manifest_json: self.manifest_json,
            status: PluginVersionStatus::new(&self.status),
            sha256: self.sha256,
            filename: self.filename,
            size_bytes: self.size_bytes,
            total_files: self.total_files,
            downloads_count: self.downloads_count,
            min_app_version: self.min_app_version,
            max_app_version: self.max_app_version,
            changelog: self.changelog,
        })
    }
}

impl PluginModel {
    #[allow(dead_code)]
    pub fn try_into_plugin(self) -> Result<Plugin, DomainError> {
        Ok(Plugin {
            id: PluginId::new(self.id),
            owner: PluginOwner::new(self.owner_id, "placeholder".to_string()),
            name: PluginName::new(self.name)?,
            description: self.description,
            homepage_url: self.homepage_url,
            repo_url: self.repo_url,
            documentation_url: self.documentation_url,
            readme: self.readme,
            license: self.license,
            visibility: PluginVisibility::from_str(&self.visibility)?,
            status: PluginStatus::from_str(&self.status)?,
            tags: self.tags.as_ref().map(|t| t.split(',').map(String::from).collect()),
            latest_stable_version: self.latest_stable_version,
            latest_beta_version: self.latest_beta_version,
            created_at: self.created_at,
            updated_at: self.updated_at,
        })
    }
}

impl PluginWithWithOwnerModel {
    pub fn try_into_plugin(self) -> Result<Plugin, DomainError> {
        Ok(Plugin {
            id: PluginId::new(self.id),
            owner: PluginOwner::new(self.owner_id, self.owner_username),
            name: PluginName::new(self.name)?,
            description: self.description,
            homepage_url: self.homepage_url,
            repo_url: self.repo_url,
            documentation_url: self.documentation_url,
            readme: self.readme,
            license: self.license,
            visibility: PluginVisibility::from_str(&self.visibility)?,
            status: PluginStatus::from_str(&self.status)?,
            tags: self.tags.as_ref().map(|t| t.split(',').map(String::from).collect()),
            latest_stable_version: self.latest_stable_version,
            latest_beta_version: self.latest_beta_version,
            created_at: self.created_at,
            updated_at: self.updated_at,
        })
    }
}

#[derive(Clone, Debug)]
pub struct LibSqlPluginRepository {
    conn: Connection,
}

impl LibSqlPluginRepository {
    pub fn new(conn: Connection) -> Self {
        Self { conn }
    }
}

fn unwrap_or_null<T>(value: Option<T>) -> Value 
where 
    T: Into<Value>,
{
    value.map(|v| v.into()).unwrap_or(Value::Null)
}

#[async_trait]
impl PluginRepository for LibSqlPluginRepository {
    async fn create(&self, plugin: Plugin) -> Result<Plugin, DomainError> {

        self.conn
            .execute(
                r#"INSERT INTO plugins (id, owner_id, name, display_name, description, homepage_url, repo_url, documentation_url, readme, license, visibility, tags, created_at, updated_at, status, latest_stable_version, latest_beta_version) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)"#,
                params![
                    plugin.id.as_str(),
                    plugin.owner.id.as_str(),
                    plugin.name.as_str(),
                    plugin.name.as_str(), 
                    unwrap_or_null(plugin.description.clone()),
                    unwrap_or_null(plugin.homepage_url.clone()),
                    unwrap_or_null(plugin.repo_url.clone()),
                    unwrap_or_null(plugin.documentation_url.clone()),
                    unwrap_or_null(plugin.readme.clone()),
                    unwrap_or_null(plugin.license.clone()),
                    plugin.visibility.as_str(),
                    plugin.tags.as_ref().map(|tags| Value::from(tags.join(","))).unwrap_or(Value::Null),
					Value::from(Utc::now().to_rfc2822()),
					Value::from(Utc::now().to_rfc2822()),
                    plugin.status.as_str(),
                    unwrap_or_null(plugin.latest_stable_version.clone()),
                    unwrap_or_null(plugin.latest_beta_version.clone()),
                ],
            ).await.map_err(|e| DomainError::Internal(format!("Fails to create plugin version: {}", e)))?;


        Ok(plugin)
    }

    async fn get_by_id(&self, id: &PluginId) -> Result<Option<Plugin>, DomainError> {
        let mut rows = self
            .conn
            .query(
                r#"
            SELECT
                p.id, p.owner_id, u.username AS owner_username, u.avatar_url AS owner_avatar_url,
                p.name, p.display_name, p.description, p.homepage_url, p.repo_url, p.documentation_url,
                p.readme, p.license, p.license_type, p.visibility, p.status, p.tags, p.pricing_type,
                p.total_downloads, p.latest_stable_version, p.latest_beta_version, p.created_at, p.updated_at
            FROM plugins p
            LEFT JOIN users u ON p.owner_id = u.id
            WHERE p.id = ?1
            "#,
                [id.as_str()],
            )
            .await
            .map_err(|e| DomainError::Internal(format!("Fails to get plugin by id: {}", e)))?;

        if let Some(row) = rows.next().await.map_err(|e| DomainError::Internal(e.to_string()))? {
            let model: PluginWithWithOwnerModel =
                de::from_row(&row).map_err(|e| DomainError::Internal(e.to_string()))?;
            return Ok(Some(model.try_into_plugin()?));
        }

        Ok(None)
    }

    async fn get_by_name(&self, name: &PluginName) -> Result<Option<Plugin>, DomainError> {
        let mut rows = self
            .conn
            .query(
                r#"
            SELECT
                p.id, p.owner_id, u.username AS owner_username, u.avatar_url AS owner_avatar_url,
                p.name, p.display_name, p.description, p.homepage_url, p.repo_url, p.documentation_url,
                p.readme, p.license, p.license_type, p.visibility, p.status, p.tags, p.pricing_type,
                p.total_downloads, p.latest_stable_version, p.latest_beta_version, p.created_at, p.updated_at
            FROM plugins p
            LEFT JOIN users u ON p.owner_id = u.id
            WHERE p.name = ?1
            "#,
                [name.as_str()],
            )
            .await
            .map_err(|e| DomainError::Internal(format!("Fails to get plugin by name: {}", e)))?;

        if let Some(row) = rows.next().await.map_err(|e| DomainError::Internal(e.to_string()))? {
            let model: PluginWithWithOwnerModel =
                de::from_row(&row).map_err(|e| DomainError::Internal(e.to_string()))?;
            return Ok(Some(model.try_into_plugin()?));
        }

        Ok(None)
    }

    async fn has_version_uploaded(&self, name: &PluginName, version: &str) -> Result<bool, DomainError> {
        let mut rows = self.conn.query(
            "SELECT COUNT(*) FROM plugins p LEFT JOIN plugin_versions v ON p.id = v.plugin_id WHERE p.name = ?1 AND v.version = ?2",
            (name.as_str(), version),
        ).await.map_err(|e| DomainError::Internal(format!("Fails to check if version is uploaded: {}", e)))?;

        if let Some(row) = rows.next().await.map_err(|e| DomainError::Internal(e.to_string()))? {
            let count: i64 = row.get(0).map_err(|e| DomainError::Internal(e.to_string()))?;
            return Ok(count > 0);
        }

        Ok(false)
    }

    async fn get_by_name_and_version(&self, name: &PluginName, version: &str) -> Result<Option<Plugin>, DomainError> {
        let mut rows = self
            .conn
            .query(
                r#"
            SELECT
                p.id, p.owner_id, u.username AS owner_username, u.avatar_url AS owner_avatar_url,
                p.name, p.display_name, p.description, p.homepage_url, p.repo_url, p.documentation_url,
                p.readme, p.license, p.license_type, p.visibility, p.status, p.tags, p.pricing_type,
                p.total_downloads, p.latest_stable_version, p.latest_beta_version, p.created_at, p.updated_at
            FROM plugins p
            LEFT JOIN users u ON p.owner_id = u.id
            LEFT JOIN plugin_versions pv ON p.id = pv.plugin_id
            WHERE p.name = ?1 AND pv.version = ?2
            "#,
                (name.as_str(), version),
            )
            .await
            .map_err(|e| DomainError::Internal(format!("Fails to get plugin by name and version: {}", e)))?;

        if let Some(row) = rows.next().await.map_err(|e| DomainError::Internal(e.to_string()))? {
            let model: PluginWithWithOwnerModel =
                de::from_row(&row).map_err(|e| DomainError::Internal(e.to_string()))?;
            return Ok(Some(model.try_into_plugin()?));
        }

        Ok(None)
    }

    async fn list_by_owner(&self, owner_id: &str) -> Result<Vec<Plugin>, DomainError> {
        let mut rows = self
            .conn
            .query(
                r#"
            SELECT
                p.id, p.owner_id, u.username AS owner_username, u.avatar_url AS owner_avatar_url,
                p.name, p.display_name, p.description, p.homepage_url, p.repo_url, p.documentation_url,
                p.readme, p.license, p.license_type, p.visibility, p.status, p.tags, p.pricing_type,
                p.total_downloads, p.latest_stable_version, p.latest_beta_version, p.created_at, p.updated_at
            FROM plugins p
            LEFT JOIN users u ON p.owner_id = u.id
            WHERE p.owner_id = ?1
            ORDER BY p.created_at DESC
            "#,
                [owner_id],
            )
            .await
            .map_err(|e| DomainError::Internal(format!("Fails to list plugins: {}", e)))?;

        let mut plugins = Vec::new();
        while let Some(row) = rows.next().await.map_err(|e| DomainError::Internal(e.to_string()))? {
            let model: PluginWithWithOwnerModel =
                de::from_row(&row).map_err(|e| DomainError::Internal(e.to_string()))?;
            plugins.push(model.try_into_plugin()?);
        }

        Ok(plugins)
    }

    async fn update_downloads(&self, plugin_id: &PluginId, version: &str, downloads: u32) -> Result<(), DomainError> {
        self.conn
            .execute(
                "UPDATE plugin_versions SET downloads_count = ?1 WHERE plugin_id = ?2 AND version = ?3",
                (downloads, plugin_id.as_str(), version),
            )
            .await
            .map_err(|e| DomainError::Internal(format!("Fails to update plugin downloads: {}", e)))?;

        Ok(())
    }

    async fn update_status(&self, id: &PluginId, status: PluginStatus) -> Result<(), DomainError> {
        self.conn
            .execute(
                "UPDATE plugins SET status = ?1, updated_at = ?2 WHERE id = ?3",
                (
                    status.as_str(),
                    libsql::Value::from(Utc::now().to_rfc2822()),
                    id.as_str(),
                ),
            )
            .await
            .map_err(|e| DomainError::Internal(format!("Fails to update plugin status: {}", e)))?;

        Ok(())
    }

    async fn delete(&self, id: &PluginId) -> Result<(), DomainError> {
        self.conn
            .execute("DELETE FROM plugins WHERE id = ?1", [id.as_str()])
            .await
            .map_err(|e| DomainError::Internal(format!("Fails to delete plugin: {}", e)))?;

        Ok(())
    }

    async fn search(&self, query: &str) -> Result<Vec<Plugin>, DomainError> {
        let search_query = format!("%{}%", query);
        let mut rows = self
            .conn
            .query(
                r#"
            SELECT
                p.id, p.owner_id, u.username AS owner_username, u.avatar_url AS owner_avatar_url,
                p.name, p.display_name, p.description, p.homepage_url, p.repo_url, p.documentation_url,
                p.readme, p.license, p.license_type, p.visibility, p.tags, p.status, p.pricing_type,
                p.total_downloads, p.latest_stable_version, p.latest_beta_version, p.created_at, p.updated_at
            FROM plugins p
            LEFT JOIN users u ON p.owner_id = u.id
            WHERE (p.name LIKE ?1 OR p.description LIKE ?2)
            ORDER BY p.created_at DESC
            "#,
                (search_query.clone(), search_query),
            )
            .await
            .map_err(|e| DomainError::Internal(format!("Fails to search plugins: {}", e)))?;

        let mut plugins = Vec::new();
        while let Some(row) = rows.next().await.map_err(|e| DomainError::Internal(e.to_string()))? {
            let model: PluginWithWithOwnerModel =
                de::from_row(&row).map_err(|e| DomainError::Internal(e.to_string()))?;
            plugins.push(model.try_into_plugin()?);
        }

        Ok(plugins)
    }

    async fn create_version(&self, version: PluginVersion) -> Result<PluginVersion, DomainError> {
        self.conn.execute(
            "INSERT INTO plugin_versions (id, plugin_id, version, published_at, yanked, yank_reason, status, manifest_json, sha256, filename, size_bytes, total_files, downloads_count, min_app_version, max_app_version, changelog) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)",
            (
                version.id.as_str(),
                version.plugin_id.as_str(),
                version.version.as_str(),
                libsql::Value::from(version.published_at.to_rfc2822()),
                Value::from(version.yanked.clone()),
                unwrap_or_null(version.yank_reason.clone()),
                version.status.as_str(),
                version.manifest_json.as_str(),
                version.sha256.as_str(),
                version.filename.as_str(),
                Value::from(version.size_bytes.clone()),
                Value::from(version.total_files.clone()),
                Value::from(version.downloads_count.clone()),
                unwrap_or_null(version.min_app_version.clone()),
                unwrap_or_null(version.max_app_version.clone()),
				unwrap_or_null(version.changelog.clone())
            ),
        ).await.map_err(|e| DomainError::Internal(format!("Fails to create plugin version: {}", e)))?;

        Ok(version)
    }

    async fn get_version(&self, plugin_id: &PluginId, version: &str) -> Result<Option<PluginVersion>, DomainError> {
        let mut rows = self
            .conn
            .query(
                "SELECT * FROM plugin_versions WHERE plugin_id = ?1 AND version = ?2",
                (plugin_id.as_str(), version),
            )
            .await
            .map_err(|e| DomainError::Internal(format!("Fails to get plugin version: {}", e)))?;

        if let Some(row) = rows.next().await.map_err(|e| DomainError::Internal(e.to_string()))? {
            let model: PluginVersionModel = de::from_row(&row).map_err(|e| DomainError::Internal(e.to_string()))?;
            return Ok(Some(model.try_into_version()?));
        }

        Ok(None)
    }

    async fn update_latest_versions(&self, plugin_id: &PluginId, latest_versions: String) -> Result<(), DomainError> {
        self.conn
            .execute(
                "UPDATE plugins SET latest_stable_version = ?1 WHERE id = ?2",
                (latest_versions, plugin_id.as_str()),
            )
            .await
            .map_err(|e| DomainError::Internal(format!("Fails to update plugin: {}", e)))?;

        Ok(())
    }

    async fn search_with_filters(
        &self,
        filter: crate::domain::repositories::plugin::PluginFilter,
    ) -> Result<Vec<Plugin>, DomainError> {
        let mut query = String::from(
            r#"
            SELECT
                p.id, p.owner_id, u.username AS owner_username, u.avatar_url AS owner_avatar_url,
                p.name, p.display_name, p.description, p.homepage_url, p.repo_url, p.documentation_url,
                p.readme, p.license, p.license_type, p.visibility, p.tags, p.status, p.pricing_type,
                p.total_downloads, p.latest_stable_version, p.latest_beta_version, p.created_at, p.updated_at
            FROM plugins p
            LEFT JOIN users u ON p.owner_id = u.id
            WHERE 1=1
            "#,
        );

        let mut params = Vec::new();
        let mut param_index = 1;

        if let Some(q) = &filter.query {
            query.push_str(&format!(
                " AND (p.name LIKE ?{} OR p.description LIKE ?{})",
                param_index,
                param_index + 1
            ));
            let q_param = format!("%{}%", q);
            params.push(Value::from(q_param.clone()));
            params.push(Value::from(q_param));
            param_index += 2;
        }

        if let Some(cat) = &filter.category {
            query.push_str(&format!(" AND p.tags LIKE ?{}", param_index));
            params.push(Value::from(format!("%{}%", cat)));
            param_index += 1;
        }

        if let Some(pt) = &filter.plugin_type {
            if pt == "free" {
                query.push_str(" AND p.visibility = 'public'");
            } else if pt == "paid" {
                query.push_str(" AND p.visibility = 'private'");
            }
        }

        query.push_str(" ORDER BY p.created_at DESC LIMIT ");
        query.push_str(&format!("?{} OFFSET ?{}", param_index, param_index + 1));
        params.push(Value::from(filter.limit as i64));
        params.push(Value::from(filter.offset as i64));

        let mut rows = self
            .conn
            .query(&query, params)
            .await
            .map_err(|e| DomainError::Internal(format!("Fails to search plugins with filters: {}", e)))?;

        let mut plugins = Vec::new();
        while let Some(row) = rows.next().await.map_err(|e| DomainError::Internal(e.to_string()))? {
            let model: PluginWithWithOwnerModel =
                de::from_row(&row).map_err(|e| DomainError::Internal(e.to_string()))?;
            plugins.push(model.try_into_plugin()?);
        }

        Ok(plugins)
    }
}
