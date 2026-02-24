use async_trait::async_trait;
use chrono::Utc;
use libsql::{de, Connection, Value};

use crate::domain::{ApiToken, ApiTokenId, ApiTokenRepository, DomainError, KeyHash, KeyName, KeyScope};
use crate::infrastructure::repositories::libsql::models::ApiTokenModel;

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

fn unwrap_or_null<T>(value: Option<T>) -> Value
where
    T: Into<Value>,
{
    value.map(|v| v.into()).unwrap_or(Value::Null)
}

#[derive(Clone, Debug)]
pub struct LibSqlApiTokenRepository {
    conn: Connection,
}

impl LibSqlApiTokenRepository {
    pub fn new(conn: Connection) -> Self {
        Self { conn }
    }
}

#[async_trait]
impl ApiTokenRepository for LibSqlApiTokenRepository {
    async fn create(&self, token: ApiToken) -> Result<ApiToken, DomainError> {
        self.conn
            .execute(
                "INSERT INTO api_tokens (id, user_id, key_hash, key_mask, name, scope, description, created_at, plugin_id) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                (
                    token.id.as_str(),
                    token.user_id.as_str(),
                    token.key_hash.as_str(),
                    libsql::Value::from(token.key_mask.clone()),
                    token.name.as_str(),
                    token.scope.as_str(),
                    token.description.as_str(),
                    libsql::Value::from(token.created_at.to_rfc2822()),
                    unwrap_or_null(token.plugin_id.clone()),
                ),
            )
            .await
            .map_err(|e| DomainError::Internal(format!("Failed to create API token: {}", e)))?;

        Ok(token)
    }

    async fn get_by_id(&self, id: &ApiTokenId) -> Result<Option<ApiToken>, DomainError> {
        let mut rows = self
            .conn
            .query("SELECT * FROM api_tokens WHERE id = ?1", [id.as_str()])
            .await
            .map_err(|e| DomainError::Internal(format!("Failed to get API token by id: {}", e)))?;

        if let Some(row) = rows.next().await.map_err(|e| DomainError::Internal(e.to_string()))? {
            let model: ApiTokenModel = de::from_row(&row).map_err(|e| DomainError::Internal(e.to_string()))?;
            return Ok(Some(model.try_into_api_token()?));
        }

        Ok(None)
    }

    async fn get_by_hash(&self, hash: &str) -> Result<Option<ApiToken>, DomainError> {
        let mut rows = self
            .conn
            .query(
                "SELECT * FROM api_tokens WHERE key_hash = ?1 AND revoked_at IS NULL",
                [hash],
            )
            .await
            .map_err(|e| DomainError::Internal(format!("Failed to get API token by hash: {}", e)))?;

        if let Some(row) = rows.next().await.map_err(|e| DomainError::Internal(e.to_string()))? {
            let model: ApiTokenModel = de::from_row(&row).map_err(|e| DomainError::Internal(e.to_string()))?;
            return Ok(Some(model.try_into_api_token()?));
        }

        Ok(None)
    }

    async fn list_by_user(&self, user_id: &str) -> Result<Vec<ApiToken>, DomainError> {
        let mut rows = self
            .conn
            .query(
                "SELECT * FROM api_tokens WHERE user_id = ?1 ORDER BY created_at DESC",
                [user_id],
            )
            .await
            .map_err(|e| DomainError::Internal(format!("Failed to list API tokens: {}", e)))?;

        let mut tokens = Vec::new();
        while let Some(row) = rows.next().await.map_err(|e| DomainError::Internal(e.to_string()))? {
            let model: ApiTokenModel = de::from_row(&row).map_err(|e| DomainError::Internal(e.to_string()))?;
            tokens.push(model.try_into_api_token()?);
        }

        Ok(tokens)
    }

    async fn revoke(&self, id: &ApiTokenId) -> Result<(), DomainError> {
        self.conn
            .execute(
                "UPDATE api_tokens SET revoked_at = ?1 WHERE id = ?2",
                (libsql::Value::from(Utc::now().to_rfc2822()), id.as_str()),
            )
            .await
            .map_err(|e| DomainError::Internal(format!("Failed to revoke API token: {}", e)))?;

        Ok(())
    }

    async fn delete(&self, id: &ApiTokenId) -> Result<(), DomainError> {
        self.conn
            .execute("DELETE FROM api_tokens WHERE id = ?1", [id.as_str()])
            .await
            .map_err(|e| DomainError::Internal(format!("Failed to delete API token: {}", e)))?;

        Ok(())
    }

    async fn update_last_used(&self, id: &ApiTokenId) -> Result<(), DomainError> {
        self.conn
            .execute(
                "UPDATE api_tokens SET last_used_at = ?1 WHERE id = ?2",
                (libsql::Value::from(Utc::now().to_rfc2822()), id.as_str()),
            )
            .await
            .map_err(|e| DomainError::Internal(format!("Failed to update API token last used: {}", e)))?;

        Ok(())
    }
}
