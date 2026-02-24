use async_trait::async_trait;
use chrono::Utc;

use crate::domain::{ApiToken, ApiTokenId, ApiTokenRepository, DomainError, KeyHash, KeyName, KeyScope};
use crate::infrastructure::{databases::sqlite::DatabasePool, repositories::sqlite::models::ApiTokenModel};

impl ApiTokenModel {
    pub fn try_into_api_token(self) -> Result<ApiToken, DomainError> {
        Ok(ApiToken {
            id: ApiTokenId::new(self.id),
            user_id: self.user_id,
            key_hash: KeyHash::new(self.key_hash),
            key_raw: String::new(),
            key_mask: self.key_mask,
            name: KeyName::new(self.name)?,
            scope: KeyScope::from_str(&self.scope)?,
            plugin_id: self.plugin_id,
            description: self.description.clone(),
            created_at: self.created_at,
            last_used_at: self.last_used_at,
            revoked_at: self.revoked_at,
            revoked_reason: self.revoked_reason,
            expires_at: self.expires_at,
        })
    }
}

#[derive(Clone, Debug)]
pub struct SqliteApiTokenRepository {
    pool: DatabasePool,
}

impl SqliteApiTokenRepository {
    pub fn new(pool: DatabasePool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl ApiTokenRepository for SqliteApiTokenRepository {
    async fn create(&self, token: ApiToken) -> Result<ApiToken, DomainError> {
        let database = self.pool.as_ref();

        sqlx::query("INSERT INTO api_tokens (id, user_id, key_hash, key_mask, name, scope, description, created_at, plugin_id) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)")
            .bind(token.id.as_str())
            .bind(&token.user_id)
            .bind(token.key_hash.as_str())
            .bind(&token.key_mask)
            .bind(token.name.as_str())
            .bind(token.scope.as_str())
            .bind(&token.description)
            .bind(&token.created_at)
            .bind(&token.plugin_id)
            .execute(database)
            .await
            .map_err(|e| DomainError::Internal(format!("Failed to create API token: {}", e)))?;

        Ok(token)
    }

    async fn get_by_id(&self, id: &ApiTokenId) -> Result<Option<ApiToken>, DomainError> {
        let database = self.pool.as_ref();

        let model = sqlx::query_as::<_, ApiTokenModel>("SELECT * FROM api_tokens WHERE id = ?")
            .bind(id.as_str())
            .fetch_optional(database)
            .await
            .map_err(|e| DomainError::Internal(format!("Failed to get API token by id: {}", e)))?;

        match model {
            Some(m) => Ok(Some(m.try_into_api_token()?)),
            None => Ok(None),
        }
    }

    async fn get_by_hash(&self, hash: &str) -> Result<Option<ApiToken>, DomainError> {
        let database = self.pool.as_ref();

        let model =
            sqlx::query_as::<_, ApiTokenModel>("SELECT * FROM api_tokens WHERE key_hash = ? AND revoked_at IS NULL")
                .bind(hash)
                .fetch_optional(database)
                .await
                .map_err(|e| DomainError::Internal(format!("Failed to get API token by hash: {}", e)))?;

        match model {
            Some(m) => Ok(Some(m.try_into_api_token()?)),
            None => Ok(None),
        }
    }

    async fn list_by_user(&self, user_id: &str) -> Result<Vec<ApiToken>, DomainError> {
        let database = self.pool.as_ref();

        let models =
            sqlx::query_as::<_, ApiTokenModel>("SELECT * FROM api_tokens WHERE user_id = ? ORDER BY created_at DESC")
                .bind(user_id)
                .fetch_all(database)
                .await
                .map_err(|e| DomainError::Internal(format!("Failed to list API tokens: {}", e)))?;

        let tokens = models.into_iter().map(|m| m.try_into_api_token()).collect::<Result<Vec<_>, _>>()?;

        Ok(tokens)
    }

    async fn revoke(&self, id: &ApiTokenId) -> Result<(), DomainError> {
        let database = self.pool.as_ref();

        sqlx::query("UPDATE api_tokens SET revoked_at = ? WHERE id = ?")
            .bind(Utc::now())
            .bind(id.as_str())
            .execute(database)
            .await
            .map_err(|e| DomainError::Internal(format!("Failed to revoke API token: {}", e)))?;

        Ok(())
    }

    async fn delete(&self, id: &ApiTokenId) -> Result<(), DomainError> {
        let database = self.pool.as_ref();

        sqlx::query("DELETE FROM api_tokens WHERE id = ?")
            .bind(id.as_str())
            .execute(database)
            .await
            .map_err(|e| DomainError::Internal(format!("Failed to delete API token: {}", e)))?;

        Ok(())
    }

    async fn update_last_used(&self, id: &ApiTokenId) -> Result<(), DomainError> {
        let database = self.pool.as_ref();

        sqlx::query("UPDATE api_tokens SET last_used_at = ? WHERE id = ?")
            .bind(Utc::now())
            .bind(id.as_str())
            .execute(database)
            .await
            .map_err(|e| DomainError::Internal(format!("Failed to update API token last used: {}", e)))?;

        Ok(())
    }
}
