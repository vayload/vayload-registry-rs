use crate::domain::{
    entities::api_token::{ApiToken, ApiTokenId},
    DomainError,
};
use async_trait::async_trait;

#[async_trait]
pub trait ApiTokenRepository: Send + Sync {
    async fn create(&self, api_token: ApiToken) -> Result<ApiToken, DomainError>;

    async fn get_by_id(&self, id: &ApiTokenId) -> Result<Option<ApiToken>, DomainError>;

    async fn get_by_hash(&self, hash: &str) -> Result<Option<ApiToken>, DomainError>;

    async fn list_by_user(&self, user_id: &str) -> Result<Vec<ApiToken>, DomainError>;

    async fn revoke(&self, id: &ApiTokenId) -> Result<(), DomainError>;

    async fn delete(&self, id: &ApiTokenId) -> Result<(), DomainError>;

    async fn update_last_used(&self, id: &ApiTokenId) -> Result<(), DomainError>;
}
