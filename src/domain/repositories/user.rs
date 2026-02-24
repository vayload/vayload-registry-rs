use crate::domain::entities::user::{User, UserId};
use crate::domain::{AuthProvider, DomainError, Email, PasswordHash, RefreshToken, Username};
use async_trait::async_trait;
use chrono::{DateTime, Utc};

#[async_trait]
pub trait UserRepository: Send + Sync {
    async fn create(&self, user: User) -> Result<User, DomainError>;

    async fn get_by_id(&self, id: &UserId) -> Result<Option<User>, DomainError>;

    async fn get_by_email(&self, email: &str) -> Result<Option<User>, DomainError>;

    async fn get_by_username(&self, username: &str) -> Result<Option<User>, DomainError>;

    async fn get_by_provider(&self, provider: AuthProvider, provider_id: &str) -> Result<Option<User>, DomainError>;

    async fn update_password(&self, email: &Email, password: PasswordHash) -> Result<(), DomainError>;

    async fn update_username(&self, id: &UserId, username: Username) -> Result<(), DomainError>;

    async fn update_email(&self, id: &UserId, email: String) -> Result<(), DomainError>;

    async fn verify_email(&self, id: &UserId) -> Result<(), DomainError>;

    async fn update_last_login(&self, id: &UserId, at: DateTime<Utc>) -> Result<(), DomainError>;

    async fn upsert_refresh_token(&self, user_id: &UserId, token: &RefreshToken) -> Result<(), DomainError>;

    async fn remove_refresh_token(&self, id: &UserId, token: &str) -> Result<(), DomainError>;

    async fn get_refresh_token(&self, id: &UserId, token: &str) -> Result<Option<RefreshToken>, DomainError>;

    async fn find_refresh_token_by_hash(&self, token_hash: &str) -> Result<Option<RefreshToken>, DomainError>;
}
