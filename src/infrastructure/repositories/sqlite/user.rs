use async_trait::async_trait;
use chrono::{DateTime, Utc};

use crate::{
    domain::{
        entities::user::RefreshToken, AuthProvider, DomainError, Email, PasswordHash, User, UserId, UserRepository,
        Username,
    },
    infrastructure::{
        databases::sqlite::DatabasePool,
        repositories::sqlite::models::{RefreshTokenModel, UserModel},
    },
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
pub struct SqliteUserRepository {
    pool: DatabasePool,
}

impl SqliteUserRepository {
    pub fn new(pool: DatabasePool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl UserRepository for SqliteUserRepository {
    async fn create(&self, user: User) -> Result<User, DomainError> {
        let database = self.pool.as_ref();

        sqlx::query(
            "INSERT INTO users (id, email, password_hash, username, provider, provider_id, avatar_url, verified_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
        )
            .bind(user.id.as_str())
            .bind(user.email.as_str())
            .bind(user.password_hash.as_ref().map(|p| p.as_str()))
            .bind(user.username.as_str())
            .bind(user.provider.as_str())
            .bind(user.provider_id.as_str())
            .bind(user.avatar_url.as_ref().map(|a| a.as_str()))
            .bind(user.verified_at)
            .execute(database)
            .await
            .map_err(|e| DomainError::Internal(format!("Fails to create new user: {}", e)))?;

        Ok(user)
    }

    async fn get_by_id(&self, id: &UserId) -> Result<Option<User>, DomainError> {
        let database = self.pool.as_ref();

        let user = sqlx::query_as::<_, UserModel>("SELECT * FROM users WHERE id = ?")
            .bind(id.as_str())
            .fetch_optional(database)
            .await
            .map_err(|e| DomainError::Internal(format!("Fails to get user by id: {}", e)))?;

        match user {
            Some(u) => Ok(Some(u.try_into_user()?)),
            None => Ok(None),
        }
    }

    async fn get_by_email(&self, email: &str) -> Result<Option<User>, DomainError> {
        let database = self.pool.as_ref();

        let user = sqlx::query_as::<_, UserModel>("SELECT * FROM users WHERE email = ?")
            .bind(email)
            .fetch_optional(database)
            .await
            .map_err(|e| DomainError::Internal(format!("Fails to get user by email: {}", e)))?;

        match user {
            Some(u) => Ok(Some(u.try_into_user()?)),
            None => Ok(None),
        }
    }

    async fn get_by_username(&self, username: &str) -> Result<Option<User>, DomainError> {
        let database = self.pool.as_ref();

        let user = sqlx::query_as::<_, UserModel>("SELECT * FROM users WHERE username = ?")
            .bind(username)
            .fetch_optional(database)
            .await
            .map_err(|e| DomainError::Internal(format!("Fails to get user by username: {}", e)))?;

        match user {
            Some(u) => Ok(Some(u.try_into_user()?)),
            None => Ok(None),
        }
    }

    async fn get_by_provider(&self, provider: AuthProvider, provider_id: &str) -> Result<Option<User>, DomainError> {
        let database = self.pool.as_ref();

        let user = sqlx::query_as::<_, UserModel>("SELECT * FROM users WHERE provider = ? AND provider_id = ?")
            .bind(provider.as_str())
            .bind(provider_id)
            .fetch_optional(database)
            .await
            .map_err(|e| DomainError::Internal(format!("Fails to get user by provider: {}", e)))?;

        match user {
            Some(u) => Ok(Some(u.try_into_user()?)),
            None => Ok(None),
        }
    }

    async fn update_password(&self, email: &Email, password: PasswordHash) -> Result<(), DomainError> {
        let database = self.pool.as_ref();

        sqlx::query("UPDATE users SET password_hash = ? WHERE email = ?")
            .bind(password.as_str())
            .bind(email.as_str())
            .execute(database)
            .await
            .map_err(|e| DomainError::Internal(format!("Fails to update user password: {}", e)))?;

        Ok(())
    }

    async fn update_username(&self, id: &UserId, username: Username) -> Result<(), DomainError> {
        let database = self.pool.as_ref();

        sqlx::query("UPDATE users SET username = ? WHERE id = ?")
            .bind(username.as_str())
            .bind(id.as_str())
            .execute(database)
            .await
            .map_err(|e| DomainError::Internal(format!("Fails to update user username: {}", e)))?;

        Ok(())
    }

    async fn update_email(&self, id: &UserId, email: String) -> Result<(), DomainError> {
        let database = self.pool.as_ref();

        sqlx::query("UPDATE users SET email = ? WHERE id = ?")
            .bind(email)
            .bind(id.as_str())
            .execute(database)
            .await
            .map_err(|e| DomainError::Internal(format!("Fails to update user email: {}", e)))?;

        Ok(())
    }

    async fn verify_email(&self, id: &UserId) -> Result<(), DomainError> {
        let database = self.pool.as_ref();

        sqlx::query("UPDATE users SET verified_at = ? WHERE id = ?")
            .bind(Utc::now())
            .bind(id.as_str())
            .execute(database)
            .await
            .map_err(|e| DomainError::Internal(format!("Fails to verify email: {}", e)))?;

        Ok(())
    }

    async fn update_last_login(&self, id: &UserId, at: DateTime<Utc>) -> Result<(), DomainError> {
        let database = self.pool.as_ref();

        sqlx::query("UPDATE users SET last_login_at = ? WHERE id = ?")
            .bind(at)
            .bind(id.as_str())
            .execute(database)
            .await
            .map_err(|e| DomainError::Internal(format!("Fails to update user last login: {}", e)))?;

        Ok(())
    }

    async fn upsert_refresh_token(&self, user_id: &UserId, token: &RefreshToken) -> Result<(), DomainError> {
        let database = self.pool.as_ref();

        sqlx::query(
            "INSERT INTO refresh_tokens (id, token_hash, user_id, created_at, expires_at) VALUES (?, ?, ?, ?, ?)",
        )
        .bind(token.id.as_str())
        .bind(token.token_hash.as_str())
        .bind(user_id.as_str())
        .bind(token.created_at)
        .bind(token.expires_at)
        .execute(database)
        .await
        .map_err(|e| DomainError::Internal(format!("Fails to update user refresh token: {}", e)))?;

        Ok(())
    }

    async fn remove_refresh_token(&self, user_id: &UserId, token: &str) -> Result<(), DomainError> {
        let database = self.pool.as_ref();

        sqlx::query("UPDATE refresh_tokens SET revoked_at = ? WHERE token_hash = ? AND user_id = ?")
            .bind(Utc::now())
            .bind(token)
            .bind(user_id.as_str())
            .execute(database)
            .await
            .map_err(|e| DomainError::Internal(format!("Fails to revoke user refresh token: {}", e)))?;

        Ok(())
    }

    async fn get_refresh_token(&self, user_id: &UserId, token: &str) -> Result<Option<RefreshToken>, DomainError> {
        let database = self.pool.as_ref();

        let token = sqlx::query_as::<_, RefreshTokenModel>(
            "SELECT id, token_hash, user_id, expires_at, revoked_at, revoked_reason FROM refresh_tokens WHERE token_hash = ? AND user_id = ?",
        )
        .bind(token)
        .bind(user_id.as_str())
        .fetch_optional(database)
        .await
        .map_err(|e| DomainError::Internal(format!("Fails to get user refresh token: {}", e)))?;

        match token {
            Some(tk) => Ok(Some(tk.try_into_refresh_token()?)),
            None => Ok(None),
        }
    }

    async fn find_refresh_token_by_hash(&self, token_hash: &str) -> Result<Option<RefreshToken>, DomainError> {
        let database = self.pool.as_ref();

        let token = sqlx::query_as::<_, RefreshTokenModel>(
            "SELECT id, token_hash, user_id, expires_at, revoked_reason, created_at, revoked_at FROM refresh_tokens WHERE token_hash = ?",
        )
        .bind(token_hash)
        .fetch_optional(database)
        .await
        .map_err(|e| DomainError::Internal(format!("Fails to find refresh token by hash: {}", e)))?;

        match token {
            Some(tk) => Ok(Some(tk.try_into_refresh_token()?)),
            None => Ok(None),
        }
    }
}
