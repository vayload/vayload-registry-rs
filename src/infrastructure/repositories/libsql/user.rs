use async_trait::async_trait;
use chrono::{DateTime, Utc};
use libsql::{de, Connection};

use crate::{
    domain::{
        entities::user::RefreshToken, AuthProvider, DomainError, Email, PasswordHash, User, UserId, UserRepository,
        Username,
    },
    infrastructure::repositories::libsql::models::{RefreshTokenModel, UserModel},
};

impl UserModel {
    pub fn try_into_user(self) -> Result<User, DomainError> {
        Ok(User {
            id: UserId::new(self.id),
            email: Email::new(self.email)?,
            password_hash: self.password_hash.map(PasswordHash::new),
            username: Username::new(self.username)?,
            provider: AuthProvider::from_str(&self.provider)?,
            provider_id: self.provider_id,
            avatar_url: self.avatar_url,
            verified_at: self.verified_at,
            created_at: self.created_at,
            last_login_at: self.last_login_at,
        })
    }
}

impl RefreshTokenModel {
    pub fn try_into_refresh_token(self) -> Result<RefreshToken, DomainError> {
        Ok(RefreshToken {
            id: self.id,
            user_id: self.user_id,
            token_hash: self.token_hash,
            expires_at: self.expires_at,
            revoked: self.revoked_at.is_some(),
            revoked_reason: self.revoked_reason,
            created_at: self.created_at,
        })
    }
}

#[derive(Clone, Debug)]
pub struct LibSqlUserRepository {
    conn: Connection,
}

impl LibSqlUserRepository {
    pub fn new(conn: Connection) -> Self {
        Self { conn }
    }
}

#[async_trait]
impl UserRepository for LibSqlUserRepository {
    async fn create(&self, user: User) -> Result<User, DomainError> {
        self.conn
            .execute(
                "INSERT INTO users (id, email, password_hash, username, provider, provider_id, avatar_url, verified_at, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                (
                    user.id.as_str(),
                    user.email.as_str(),
                    user.password_hash.as_ref().map(|p| p.as_str()),
                    user.username.as_str(),
                    user.provider.as_str(),
                    user.provider_id.as_str(),
                    user.avatar_url.as_ref().map(|a| a.as_str()),
					if user.verified_at.is_some() {
						libsql::Value::from(user.verified_at.unwrap().to_rfc2822())
					} else {
						libsql::Value::Null
					},
                    libsql::Value::from(Utc::now().to_rfc2822()),
                    libsql::Value::from(Utc::now().to_rfc2822()),
                ),
            )
            .await
            .map_err(|e| DomainError::Internal(format!("Fails to create new user: {}", e)))?;

        Ok(user)
    }

    async fn get_by_id(&self, id: &UserId) -> Result<Option<User>, DomainError> {
        let mut rows = self
            .conn
            .query("SELECT * FROM users WHERE id = ?1", [id.as_str()])
            .await
            .map_err(|e| DomainError::Internal(format!("Fails to get user by id: {}", e)))?;

        if let Some(row) = rows.next().await.map_err(|e| DomainError::Internal(e.to_string()))? {
            let model: UserModel = de::from_row(&row).map_err(|e| DomainError::Internal(e.to_string()))?;
            return Ok(Some(model.try_into_user()?));
        }

        Ok(None)
    }

    async fn get_by_email(&self, email: &str) -> Result<Option<User>, DomainError> {
        let mut rows = self
            .conn
            .query("SELECT * FROM users WHERE email = ?1", [email])
            .await
            .map_err(|e| DomainError::Internal(format!("Fails to get user by email: {}", e)))?;

        if let Some(row) = rows.next().await.map_err(|e| DomainError::Internal(e.to_string()))? {
            let model: UserModel = de::from_row(&row).map_err(|e| DomainError::Internal(e.to_string()))?;
            return Ok(Some(model.try_into_user()?));
        }

        Ok(None)
    }

    async fn get_by_username(&self, username: &str) -> Result<Option<User>, DomainError> {
        let mut rows = self
            .conn
            .query("SELECT * FROM users WHERE username = ?1", [username])
            .await
            .map_err(|e| DomainError::Internal(format!("Fails to get user by username: {}", e)))?;

        if let Some(row) = rows.next().await.map_err(|e| DomainError::Internal(e.to_string()))? {
            let model: UserModel = de::from_row(&row).map_err(|e| DomainError::Internal(e.to_string()))?;
            return Ok(Some(model.try_into_user()?));
        }

        Ok(None)
    }

    async fn get_by_provider(&self, provider: AuthProvider, provider_id: &str) -> Result<Option<User>, DomainError> {
        let mut rows = self
            .conn
            .query(
                "SELECT * FROM users WHERE provider = ?1 AND provider_id = ?2",
                (provider.as_str(), provider_id),
            )
            .await
            .map_err(|e| DomainError::Internal(format!("Fails to get user by provider: {}", e)))?;

        if let Some(row) = rows.next().await.map_err(|e| DomainError::Internal(e.to_string()))? {
            let model: UserModel = de::from_row(&row).map_err(|e| DomainError::Internal(e.to_string()))?;
            return Ok(Some(model.try_into_user()?));
        }

        Ok(None)
    }

    async fn update_password(&self, email: &Email, password: PasswordHash) -> Result<(), DomainError> {
        self.conn
            .execute(
                "UPDATE users SET password_hash = ?1, updated_at = ?2 WHERE email = ?3",
                (
                    password.as_str(),
                    libsql::Value::from(Utc::now().to_rfc2822()),
                    email.as_str(),
                ),
            )
            .await
            .map_err(|e| DomainError::Internal(format!("Fails to update user password: {}", e)))?;

        Ok(())
    }

    async fn update_username(&self, id: &UserId, username: Username) -> Result<(), DomainError> {
        self.conn
            .execute(
                "UPDATE users SET username = ?1, updated_at = ?2 WHERE id = ?3",
                (
                    username.as_str(),
                    libsql::Value::from(Utc::now().to_rfc2822()),
                    id.as_str(),
                ),
            )
            .await
            .map_err(|e| DomainError::Internal(format!("Fails to update user username: {}", e)))?;

        Ok(())
    }

    async fn update_email(&self, id: &UserId, email: String) -> Result<(), DomainError> {
        self.conn
            .execute(
                "UPDATE users SET email = ?1, updated_at = ?2 WHERE id = ?3",
                (email, libsql::Value::from(Utc::now().to_rfc2822()), id.as_str()),
            )
            .await
            .map_err(|e| DomainError::Internal(format!("Fails to update user email: {}", e)))?;

        Ok(())
    }

    async fn verify_email(&self, id: &UserId) -> Result<(), DomainError> {
        self.conn
            .execute(
                "UPDATE users SET verified_at = ?1, updated_at = ?2 WHERE id = ?3",
                (
                    libsql::Value::from(Utc::now().to_rfc2822()),
                    libsql::Value::from(Utc::now().to_rfc2822()),
                    id.as_str(),
                ),
            )
            .await
            .map_err(|e| DomainError::Internal(format!("Fails to verify email: {}", e)))?;

        Ok(())
    }

    async fn update_last_login(&self, id: &UserId, at: DateTime<Utc>) -> Result<(), DomainError> {
        self.conn
            .execute(
                "UPDATE users SET last_login_at = ?1, updated_at = ?2 WHERE id = ?3",
                (
                    libsql::Value::from(at.to_rfc2822()),
                    libsql::Value::from(Utc::now().to_rfc2822()),
                    id.as_str(),
                ),
            )
            .await
            .map_err(|e| DomainError::Internal(format!("Fails to update user last login: {}", e)))?;

        Ok(())
    }

    async fn upsert_refresh_token(&self, user_id: &UserId, token: &RefreshToken) -> Result<(), DomainError> {
        self.conn
            .execute(
                "INSERT INTO refresh_tokens (id, token_hash, user_id, created_at, expires_at) VALUES (?1, ?2, ?3, ?4, ?5)",
                (
                    token.id.as_str(),
                    token.token_hash.as_str(),
                    user_id.as_str(),
                    libsql::Value::from(Utc::now().to_rfc2822()),
                    libsql::Value::from(token.expires_at.to_rfc2822()),
                ),
            )
            .await
            .map_err(|e| DomainError::Internal(format!("Fails to update user refresh token: {}", e)))?;

        Ok(())
    }

    async fn remove_refresh_token(&self, user_id: &UserId, token: &str) -> Result<(), DomainError> {
        self.conn
            .execute(
                "UPDATE refresh_tokens SET revoked_at = ?1 WHERE token_hash = ?2 AND user_id = ?3",
                (libsql::Value::from(Utc::now().to_rfc2822()), token, user_id.as_str()),
            )
            .await
            .map_err(|e| DomainError::Internal(format!("Fails to revoke user refresh token: {}", e)))?;

        Ok(())
    }

    async fn get_refresh_token(&self, user_id: &UserId, token: &str) -> Result<Option<RefreshToken>, DomainError> {
        let mut rows = self.conn
            .query(
                "SELECT id, token_hash, user_id, expires_at, revoked_at, revoked_reason, created_at FROM refresh_tokens WHERE token_hash = ?1 AND user_id = ?2",
                (token, user_id.as_str()),
            )
            .await
            .map_err(|e| DomainError::Internal(format!("Fails to get user refresh token: {}", e)))?;

        if let Some(row) = rows.next().await.map_err(|e| DomainError::Internal(e.to_string()))? {
            let model: RefreshTokenModel = de::from_row(&row).map_err(|e| DomainError::Internal(e.to_string()))?;
            return Ok(Some(model.try_into_refresh_token()?));
        }

        Ok(None)
    }

    async fn find_refresh_token_by_hash(&self, token_hash: &str) -> Result<Option<RefreshToken>, DomainError> {
        let mut rows = self.conn
            .query(
                "SELECT id, token_hash, user_id, expires_at, revoked_reason, created_at, revoked_at FROM refresh_tokens WHERE token_hash = ?1",
                [token_hash],
            )
            .await
            .map_err(|e| DomainError::Internal(format!("Fails to find refresh token by hash: {}", e)))?;

        if let Some(row) = rows.next().await.map_err(|e| DomainError::Internal(e.to_string()))? {
            let model: RefreshTokenModel = de::from_row(&row).map_err(|e| DomainError::Internal(e.to_string()))?;
            return Ok(Some(model.try_into_refresh_token()?));
        }

        Ok(None)
    }
}
