use async_trait::async_trait;
use chrono::Utc;

use crate::{
    domain::{
        DomainError, Plugin, PluginId, PluginName, PluginOwner, PluginRepository, PluginStatus, PluginVersion,
        PluginVersionStatus, PluginVisibility,
    },
    infrastructure::{
        databases::sqlite::DatabasePool,
        repositories::sqlite::models::{PluginModel, PluginVersionModel, PluginWithWithOwnerModel},
    },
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
pub struct SqlitePluginRepository {
    pool: DatabasePool,
}

impl SqlitePluginRepository {
    pub fn new(pool: DatabasePool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl PluginRepository for SqlitePluginRepository {
    async fn create(&self, plugin: Plugin) -> Result<Plugin, DomainError> {
        let database = self.pool.as_ref();
        let mut tx = database.begin().await.map_err(|e| DomainError::Internal(e.to_string()))?;

        sqlx::query(
            r#"INSERT INTO plugins (id, owner_id, name, display_name, description, homepage_url, repo_url, documentation_url, readme, license, visibility, tags, created_at, updated_at, status, latest_stable_version, latest_beta_version) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)"#,
        )
        .bind(plugin.id.as_str())
        .bind(&plugin.owner.id)
        .bind(plugin.name.as_str())
        .bind(plugin.name.as_str())
        .bind(&plugin.description)
        .bind(&plugin.homepage_url)
        .bind(&plugin.repo_url)
        .bind(&plugin.documentation_url)
        .bind(&plugin.readme)
        .bind(&plugin.license)
        .bind(plugin.visibility.as_str())
        .bind(plugin.tags.as_ref().map(|t| t.join(",")))
        .bind(plugin.created_at)
        .bind(plugin.updated_at)
        .bind(plugin.status.as_str())
        .bind(&plugin.latest_stable_version)
        .bind(&plugin.latest_beta_version)
        .execute(&mut *tx)
        .await
        .map_err(|e| DomainError::Internal(format!("Fails to create plugin: {}", e)))?;

        tx.commit().await.map_err(|e| DomainError::Internal(e.to_string()))?;

        Ok(plugin)
    }

    async fn get_by_id(&self, id: &PluginId) -> Result<Option<Plugin>, DomainError> {
        let database = self.pool.as_ref();

        let model = sqlx::query_as::<_, PluginWithWithOwnerModel>(
            r#"
            SELECT
                p.id,
                p.owner_id,
                u.username AS owner_username,
                u.avatar_url AS owner_avatar_url,
                p.name,
                p.display_name,
                p.description,
                p.homepage_url,
                p.repo_url,
                p.documentation_url,
                p.readme,
                p.license,
                p.license_type,
                p.visibility,
                p.status,
                p.tags,
                p.pricing_type,
                p.total_downloads,
                p.latest_stable_version,
                p.latest_beta_version,
                p.created_at,
                p.updated_at
            FROM plugins p
            LEFT JOIN users u ON p.owner_id = u.id
            WHERE p.id = ?
            "#,
        )
        .bind(id.as_str())
        .fetch_optional(database)
        .await
        .map_err(|e| DomainError::Internal(format!("Fails to get plugin by id: {}", e)))?;

        match model {
            Some(m) => Ok(Some(m.try_into_plugin()?)),
            None => Ok(None),
        }
    }

    async fn get_by_name(&self, name: &PluginName) -> Result<Option<Plugin>, DomainError> {
        let database = self.pool.as_ref();

        let model = sqlx::query_as::<_, PluginWithWithOwnerModel>(
            r#"
            SELECT
                p.id,
                p.owner_id,
                u.username AS owner_username,
                u.avatar_url AS owner_avatar_url,
                p.name,
                p.display_name,
                p.description,
                p.homepage_url,
                p.repo_url,
                p.documentation_url,
                p.readme,
                p.license,
                p.license_type,
                p.visibility,
                p.status,
                p.tags,
                p.pricing_type,
                p.total_downloads,
                p.latest_stable_version,
                p.latest_beta_version,
                p.created_at,
                p.updated_at
            FROM plugins p
            LEFT JOIN users u ON p.owner_id = u.id
            WHERE p.name = ?
            "#,
        )
        .bind(name.as_str())
        .fetch_optional(database)
        .await
        .map_err(|e| DomainError::Internal(format!("Fails to get plugin by name: {}", e)))?;
        match model {
            Some(m) => Ok(Some(m.try_into_plugin()?)),
            None => Ok(None),
        }
    }

    async fn has_version_uploaded(&self, name: &PluginName, version: &str) -> Result<bool, DomainError> {
        let database = self.pool.as_ref();

        let count = sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM plugins p LEFT JOIN plugin_versions v ON p.id = v.plugin_id WHERE p.name = ? AND v.version = ?")
            .bind(name.as_str())
            .bind(version)
            .fetch_one(database)
            .await
            .map_err(|e| DomainError::Internal(format!("Fails to check if version is uploaded: {}", e)))?;

        Ok(count > 0)
    }

    async fn get_by_name_and_version(&self, name: &PluginName, version: &str) -> Result<Option<Plugin>, DomainError> {
        let database = self.pool.as_ref();

        let model = sqlx::query_as::<_, PluginWithWithOwnerModel>(
            r#"
            SELECT
                p.id,
                p.owner_id,
                u.username AS owner_username,
                u.avatar_url AS owner_avatar_url,
                p.name,
                p.display_name,
                p.description,
                p.homepage_url,
                p.repo_url,
                p.documentation_url,
                p.readme,
                p.license,
                p.license_type,
                p.visibility,
                p.status,
                p.tags,
                p.pricing_type,
                p.total_downloads,
                p.latest_stable_version,
                p.latest_beta_version,
                p.created_at,
                p.updated_at
            FROM plugins p
            LEFT JOIN users u ON p.owner_id = u.id
            LEFT JOIN plugin_versions pv ON p.id = pv.plugin_id
            WHERE p.name = ?
            AND pv.version = ?
            "#,
        )
        .bind(name.as_str())
        .bind(version)
        .fetch_optional(database)
        .await
        .map_err(|e| DomainError::Internal(format!("Fails to get plugin by name and version: {}", e)))?;

        match model {
            Some(m) => Ok(Some(m.try_into_plugin()?)),
            None => Ok(None),
        }
    }

    async fn list_by_owner(&self, owner_id: &str) -> Result<Vec<Plugin>, DomainError> {
        let database = self.pool.as_ref();

        let models = sqlx::query_as::<_, PluginWithWithOwnerModel>(
            r#"
            SELECT
                p.id,
                p.owner_id,
                u.username AS owner_username,
                u.avatar_url AS owner_avatar_url,
                p.name,
                p.display_name,
                p.description,
                p.homepage_url,
                p.repo_url,
                p.documentation_url,
                p.readme,
                p.license,
                p.license_type,
                p.visibility,
                p.status,
                p.tags,
                p.pricing_type,
                p.total_downloads,
                p.latest_stable_version,
                p.latest_beta_version,
                p.created_at,
                p.updated_at
            FROM plugins p
            LEFT JOIN users u ON p.owner_id = u.id
            WHERE p.owner_id = ?
            ORDER BY p.created_at DESC
            "#,
        )
        .bind(owner_id)
        .fetch_all(database)
        .await
        .map_err(|e| DomainError::Internal(format!("Fails to list plugins: {}", e)))?;

        let plugins = models.into_iter().map(|m| m.try_into_plugin()).collect::<Result<Vec<_>, _>>()?;

        Ok(plugins)
    }

    async fn update_downloads(&self, plugin_id: &PluginId, version: &str, downloads: u32) -> Result<(), DomainError> {
        let database = self.pool.as_ref();

        sqlx::query("UPDATE plugin_versions SET downloads_count = ? WHERE plugin_id = ? AND version = ?")
            .bind(downloads)
            .bind(plugin_id.as_str())
            .bind(version)
            .execute(database)
            .await
            .map_err(|e| DomainError::Internal(format!("Fails to update plugin downloads: {}", e)))?;

        Ok(())
    }

    async fn update_status(&self, id: &PluginId, status: PluginStatus) -> Result<(), DomainError> {
        let database = self.pool.as_ref();

        sqlx::query("UPDATE plugins SET status = ?, updated_at = ? WHERE id = ?")
            .bind(status.as_str())
            .bind(Utc::now())
            .bind(id.as_str())
            .execute(database)
            .await
            .map_err(|e| DomainError::Internal(format!("Fails to update plugin status: {}", e)))?;

        Ok(())
    }

    async fn delete(&self, id: &PluginId) -> Result<(), DomainError> {
        let database = self.pool.as_ref();

        sqlx::query("DELETE FROM plugins WHERE id = ?")
            .bind(id.as_str())
            .execute(database)
            .await
            .map_err(|e| DomainError::Internal(format!("Fails to delete plugin: {}", e)))?;

        Ok(())
    }

    async fn search(&self, query: &str) -> Result<Vec<Plugin>, DomainError> {
        let database = self.pool.as_ref();
        let query_str = query.to_string();
        let search_query = format!("%{}%", query_str);

        // TODO: filter by visibility if needed (e.g. only public)
        let models = sqlx::query_as::<_, PluginWithWithOwnerModel>(
            r#"
            SELECT
                p.id,
                p.owner_id,
                u.username AS owner_username,
                u.avatar_url AS owner_avatar_url,
                p.name,
                p.display_name,
                p.description,
                p.homepage_url,
                p.repo_url,
                p.documentation_url,
                p.readme,
                p.license,
                p.license_type,
                p.visibility,
                p.tags,
                p.status,
                p.pricing_type,
                p.total_downloads,
                p.latest_stable_version,
                p.latest_beta_version,
                p.created_at,
                p.updated_at
            FROM plugins p
            LEFT JOIN users u ON p.owner_id = u.id
            WHERE (p.name LIKE ? OR p.description LIKE ?)
            ORDER BY p.created_at DESC
            "#,
        )
        .bind(&search_query)
        .bind(&search_query)
        .fetch_all(database)
        .await
        .map_err(|e| DomainError::Internal(format!("Fails to search plugins: {}", e)))?;

        let plugins = models.into_iter().map(|m| m.try_into_plugin()).collect::<Result<Vec<_>, _>>()?;

        Ok(plugins)
    }

    async fn create_version(&self, version: PluginVersion) -> Result<PluginVersion, DomainError> {
        let database = self.pool.as_ref();

        sqlx::query(
            "INSERT INTO plugin_versions (id, plugin_id, version, published_at, yanked, yank_reason, status, manifest_json, sha256, filename, size_bytes, total_files, downloads_count, min_app_version, max_app_version, changelog) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&version.id)
        .bind(version.plugin_id.as_str())
        .bind(&version.version)
        .bind(version.published_at)
        .bind(version.yanked)
        .bind(&version.yank_reason)
        .bind(version.status.as_str())
        .bind(&version.manifest_json)
        .bind(&version.sha256)
        .bind(&version.filename)
        .bind(version.size_bytes)
        .bind(version.total_files)
        .bind(version.downloads_count)
        .bind(&version.min_app_version)
        .bind(&version.max_app_version)
        .bind(&version.changelog)
        .execute(database)
        .await
        .map_err(|e| DomainError::Internal(format!("Fails to create plugin version: {}", e)))?;

        Ok(version)
    }

    async fn get_version(&self, plugin_id: &PluginId, version: &str) -> Result<Option<PluginVersion>, DomainError> {
        let database = self.pool.as_ref();

        let model = sqlx::query_as::<_, PluginVersionModel>(
            "SELECT * FROM plugin_versions WHERE plugin_id = ? AND version = ?",
        )
        .bind(plugin_id.as_str())
        .bind(version)
        .fetch_optional(database)
        .await
        .map_err(|e| DomainError::Internal(format!("Fails to get plugin version: {}", e)))?;

        match model {
            Some(m) => Ok(Some(m.try_into_version()?)),
            None => Ok(None),
        }
    }

    async fn update_latest_versions(&self, plugin_id: &PluginId, latest_versions: String) -> Result<(), DomainError> {
        let database = self.pool.as_ref();

        sqlx::query("UPDATE plugins SET latest_stable_version = ? WHERE id = ?")
            .bind(latest_versions)
            .bind(plugin_id.as_str())
            .execute(database)
            .await
            .map_err(|e| DomainError::Internal(format!("Fails to update plugin: {}", e)))?;

        Ok(())
    }

    async fn search_with_filters(
        &self,
        filter: crate::domain::repositories::plugin::PluginFilter,
    ) -> Result<Vec<Plugin>, DomainError> {
        let database = self.pool.as_ref();
        let mut qb = sqlx::QueryBuilder::new(
            r#"
            SELECT
                p.id,
                p.owner_id,
                u.username AS owner_username,
                u.avatar_url AS owner_avatar_url,
                p.name,
                p.display_name,
                p.description,
                p.homepage_url,
                p.repo_url,
                p.documentation_url,
                p.readme,
                p.license,
                p.license_type,
                p.visibility,
                p.tags,
                p.status,
                p.pricing_type,
                p.total_downloads,
                p.latest_stable_version,
                p.latest_beta_version,
                p.created_at,
                p.updated_at
            FROM plugins p
            LEFT JOIN users u ON p.owner_id = u.id
            WHERE 1=1
            "#,
        );

        if let Some(q) = &filter.query {
            qb.push(" AND (p.name LIKE ");
            qb.push_bind(format!("%{}%", q));
            qb.push(" OR p.description LIKE ");
            qb.push_bind(format!("%{}%", q));
            qb.push(")");
        }

        if let Some(cat) = &filter.category {
            qb.push(" AND p.tags LIKE ");
            qb.push_bind(format!("%{}%", cat));
        }

        if let Some(pt) = &filter.plugin_type {
            if pt == "free" {
                qb.push(" AND p.visibility = 'public'");
            } else if pt == "paid" {
                // Placeholder logic for paid
                qb.push(" AND p.visibility = 'private'");
            }
        }

        qb.push(" ORDER BY p.created_at DESC LIMIT ");
        qb.push_bind(filter.limit);
        qb.push(" OFFSET ");
        qb.push_bind(filter.offset);

        let models = qb
            .build_query_as::<PluginWithWithOwnerModel>()
            .fetch_all(database)
            .await
            .map_err(|e| DomainError::Internal(format!("Fails to search plugins with filters: {}", e)))?;

        let plugins = models.into_iter().map(|m| m.try_into_plugin()).collect::<Result<Vec<_>, _>>()?;

        Ok(plugins)
    }
}
