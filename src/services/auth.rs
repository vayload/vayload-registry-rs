use std::sync::Arc;

use chrono::Utc;

use crate::{
    domain::{
        entities::api_token::API_TOKEN_PREFIX, security::OAuthStrategyFacade, ApiToken, ApiTokenRepository,
        AuthProvider, AuthToken, AuthUser, DomainError, Email, HashingStrategy, JwtManager, KeyHash, KeyName, KeyScope,
        OAuthProvider, OAuthState, PasswordHash, RefreshToken, User, UserId, UserRepository, Username,
    },
    infrastructure::security::OpaqueToken,
};

use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use rand::rngs::OsRng;
use rand::RngCore;
use sha2::{Digest, Sha256};

pub struct OpaqueApiToken {
    pub raw: String,
    pub hashed: String,
    pub mask: String,
}

impl OpaqueApiToken {
    pub fn generate(prefix: &str) -> Self {
        let mut bytes = [0u8; 32];
        OsRng.fill_bytes(&mut bytes);

        let raw = format!("{}_{}", prefix, URL_SAFE_NO_PAD.encode(bytes));

        let mut hasher = Sha256::new();
        hasher.update(&raw.as_bytes());
        let hashed = format!("{:x}", hasher.finalize());

        let start = raw.chars().take(5).collect::<String>();
        let end = raw.chars().rev().take(4).collect::<String>().chars().rev().collect::<String>();
        let mask = format!("{start}********{end}");

        Self { raw, hashed, mask }
    }

    pub fn from_raw(raw: &str) -> Result<Self, DomainError> {
        if !raw.starts_with(API_TOKEN_PREFIX) {
            return Err(DomainError::Validation("Invalid API token prefix".to_string()));
        }

        let mut hasher = Sha256::new();
        hasher.update(raw.as_bytes());
        let hashed = format!("{:x}", hasher.finalize());

        let start = raw.chars().take(5).collect::<String>();
        let end = raw.chars().rev().take(4).collect::<String>().chars().rev().collect::<String>();
        let mask = format!("{start}********{end}");

        Ok(Self { raw: raw.to_string(), hashed, mask })
    }
}

pub struct AuthService {
    user_repository: Arc<dyn UserRepository>,
    api_token_repository: Arc<dyn ApiTokenRepository>,
    hashing_strategy: Arc<dyn HashingStrategy>,
    oauth_strategy: Arc<dyn OAuthStrategyFacade>,
    jwt_manager: Arc<dyn JwtManager>,
}

impl AuthService {
    pub fn new(
        user_repository: Arc<dyn UserRepository>,
        api_token_repository: Arc<dyn ApiTokenRepository>,
        hashing_strategy: Arc<dyn HashingStrategy>,
        oauth_strategy: Arc<dyn OAuthStrategyFacade>,
        jwt_manager: Arc<dyn JwtManager>,
    ) -> Self {
        Self {
            user_repository,
            api_token_repository,
            hashing_strategy,
            jwt_manager,
            oauth_strategy,
        }
    }

    /// Register a new user with the given email, username, and password.
    pub async fn register_new_user(
        &self,
        email: Email,
        username: Username,
        password: String,
    ) -> Result<AuthUser, DomainError> {
        // Check if the email is already registered.
        if self.user_repository.get_by_email(email.as_str()).await?.is_some() {
            return Err(DomainError::AlreadyExists("Email already registered".to_string()));
        }

        // Check if the username is already taken.
        if self.user_repository.get_by_username(username.as_str()).await?.is_some() {
            return Err(DomainError::AlreadyExists("Username already taken".to_string()));
        }

        let hashed_password = self.hashing_strategy.hash(password.as_str())?;

        let user_id = UserId::new(ulid::Ulid::new().to_string().to_lowercase());
        let mut user = User::new(
            user_id.clone(),
            username,
            email,
            None,
            AuthProvider::Password,
            user_id.as_str().to_string(),
            None,
        )?;
        user.set_password(PasswordHash::new(hashed_password));

        let mut result = self.user_repository.create(user.clone()).await?;
        result.unset_password();

        let token = self.jwt_manager.generate_token(user_id.as_str())?;

        // Save refresh token to database
        self.save_refresh_token(&user_id, &token).await?;

        Ok(AuthUser { user: result, token })
    }

    pub async fn update_password(&self, email: Email, new_password: String) -> Result<AuthUser, DomainError> {
        let user = self
            .user_repository
            .get_by_email(email.as_str())
            .await?
            .ok_or_else(|| DomainError::NotFound("User not found".to_string()))?;

        // When user has no password, reject login
        let password_hash = self.hashing_strategy.hash(new_password.as_str())?;

        let mut user = user.clone();
        user.set_password(PasswordHash::new(password_hash.clone()));

        self.user_repository.update_password(&email, PasswordHash::new(password_hash)).await?;
        user.unset_password();

        let token = self.jwt_manager.generate_token(user.id.as_str())?;

        // Save refresh token to database
        self.save_refresh_token(&user.id, &token).await?;

        Ok(AuthUser { user: user, token })
    }

    pub async fn login_with_password(&self, email: Email, password: String) -> Result<AuthUser, DomainError> {
        let user = self
            .user_repository
            .get_by_email(email.as_str())
            .await?
            .ok_or_else(|| DomainError::NotFound("User not found".to_string()))?;

        // When user has no password, reject login
        let stored_password_hash = user
            .password_hash
            .as_ref()
            .ok_or_else(|| DomainError::Unauthorized("User has no password (SSO?)".to_string()))?;

        // Verify password
        if !self.hashing_strategy.verify(password.as_str(), stored_password_hash.as_str()) {
            return Err(DomainError::Unauthorized("Invalid credentials".to_string()));
        }

        let mut user = user.clone();
        user.unset_password();
        let token = self.jwt_manager.generate_token(user.id.as_str())?;

        // Save refresh token to database
        self.save_refresh_token(&user.id, &token).await?;

        Ok(AuthUser { user, token })
    }

    pub async fn retrieve_oauth_authorization_uri(
        &self,
        provider: &OAuthProvider,
        state: &OAuthState,
    ) -> Result<String, DomainError> {
        let url = self.oauth_strategy.get_authentication_uri(provider, state)?;
        Ok(url)
    }

    pub async fn login_with_oauth(
        &self,
        provider: &OAuthProvider,
        code: &str,
        state: &OAuthState,
    ) -> Result<AuthUser, DomainError> {
        let oauth_user = self.oauth_strategy.exchange_code(provider, &state.client_type, code).await?;

        let mut user = self
            .user_repository
            .get_by_provider(AuthProvider::from_str(provider.name())?, &oauth_user.sid)
            .await?;

        if user.is_none() {
            user = self.user_repository.get_by_email(&oauth_user.email).await?;
        }

        let user = match user {
            Some(mut user) => {
                user.verified_at = Some(Utc::now());
                if user.avatar_url.is_none() {
                    user.avatar_url = Some(oauth_user.avatar_url);
                }

                self.user_repository.verify_email(&user.id).await?;
                user
            },
            None => {
                let user_id = UserId::new(ulid::Ulid::new().to_string().to_lowercase());
                let new_user = User::new(
                    user_id.clone(),
                    Username::new(oauth_user.name.replace(" ", "_").to_lowercase())?, // Simple slugify
                    Email::new(oauth_user.email)?,
                    Some(oauth_user.avatar_url),
                    AuthProvider::from_str(provider.name())?,
                    oauth_user.sid,
                    Some(Utc::now()),
                )?;
                self.user_repository.create(new_user).await?
            },
        };

        let mut user = user.clone();
        user.unset_password();
        let token = self.jwt_manager.generate_token(user.id.as_str())?;

        // Save refresh token to database
        self.save_refresh_token(&user.id, &token).await?;
        println!("Token: {}", token.access_token);

        Ok(AuthUser { user, token })
    }

    async fn save_refresh_token(&self, user_id: &UserId, token: &AuthToken) -> Result<(), DomainError> {
        let expires_at = Utc::now() + chrono::Duration::seconds(token.refresh_token_expires_in as i64);
        let refresh_token = RefreshToken::new(
            ulid::Ulid::new().to_string().to_lowercase(),
            user_id.as_str().to_string(),
            token.refresh_token_hash.clone(),
            expires_at,
        );

        self.user_repository.upsert_refresh_token(user_id, &refresh_token).await?;
        Ok(())
    }

    pub async fn refresh_token(&self, refresh_token_raw: &str) -> Result<AuthUser, DomainError> {
        use subtle::ConstantTimeEq;

        let token_hash = OpaqueToken::from_base64(refresh_token_raw)
            .map_err(|_| DomainError::Unauthorized("Invalid refresh token".to_string()))?;

        let stored_token = self
            .user_repository
            .find_refresh_token_by_hash(&token_hash.hashed)
            .await?
            .ok_or_else(|| DomainError::Unauthorized("Refresh token not found".to_string()))?;

        let is_valid: bool = token_hash.hashed.as_bytes().ct_eq(stored_token.token_hash.as_bytes()).into();
        if !is_valid {
            return Err(DomainError::Unauthorized("Invalid refresh token".to_string()));
        }

        if stored_token.is_revoked() {
            return Err(DomainError::Unauthorized("Refresh token has been revoked".to_string()));
        }

        if stored_token.is_expired() {
            return Err(DomainError::Unauthorized("Refresh token has expired".to_string()));
        }

        let user_id = UserId::new(stored_token.user_id.clone());
        let user = self
            .user_repository
            .get_by_id(&user_id)
            .await?
            .ok_or_else(|| DomainError::NotFound("User not found".to_string()))?;

        self.user_repository.remove_refresh_token(&user_id, &stored_token.token_hash).await?;

        let new_token = self.jwt_manager.generate_token(user_id.as_str())?;

        self.save_refresh_token(&user_id, &new_token).await?;

        let mut user = user.clone();
        user.unset_password();

        println!("Token: {}", new_token.access_token);

        Ok(AuthUser { user, token: new_token })
    }

    pub async fn get_user(&self, user_id: UserId) -> Result<Option<User>, DomainError> {
        let user = self.user_repository.get_by_id(&user_id).await?;

        Ok(user)
    }

    pub async fn logout_user(&self, user_id: UserId) -> Result<(), DomainError> {
        self.user_repository
            .get_by_id(&user_id)
            .await?
            .ok_or_else(|| DomainError::NotFound("User not found".to_string()))?;

        self.user_repository.update_last_login(&user_id, Utc::now()).await?;

        Ok(())
    }

    pub async fn create_api_token(
        &self,
        user_id: UserId,
        name: KeyName,
        scope: KeyScope,
    ) -> Result<ApiToken, DomainError> {
        if let KeyScope::Plugin(_plugin_id) = &scope {
            // Logic to verify user owns the plugin would go here
        }

        let raw_key = OpaqueApiToken::generate(API_TOKEN_PREFIX);
        let api_token_id = crate::domain::ApiTokenId::new(generate_ulid());

        let api_token = crate::domain::ApiToken::new(
            api_token_id,
            user_id.as_str().to_string(),
            KeyHash::new(raw_key.hashed.clone()),
            raw_key.raw.clone(),
            raw_key.mask.clone(),
            name,
            scope,
        );

        self.api_token_repository.create(api_token.clone()).await?;
        Ok(api_token)
    }

    pub async fn revoke_api_token(&self, user_id: UserId, api_token_id: String) -> Result<String, DomainError> {
        let api_token = self
            .api_token_repository
            .get_by_id(&crate::domain::ApiTokenId::new(api_token_id.clone()))
            .await?
            .ok_or_else(|| DomainError::NotFound("API token not found".to_string()))?;

        if api_token.user_id != user_id.as_str() {
            return Err(DomainError::Forbidden);
        }

        self.api_token_repository.revoke(&crate::domain::ApiTokenId::new(api_token_id.clone())).await?;
        Ok(api_token_id)
    }

    pub async fn list_api_tokens(&self, user_id: UserId) -> Result<Vec<crate::domain::ApiToken>, DomainError> {
        self.api_token_repository.list_by_user(user_id.as_str()).await
    }

    pub async fn delete_api_token(&self, user_id: UserId, api_token_id: String) -> Result<(), DomainError> {
        let api_token = self
            .api_token_repository
            .get_by_id(&crate::domain::ApiTokenId::new(api_token_id.clone()))
            .await?
            .ok_or_else(|| DomainError::NotFound("API token not found".to_string()))?;

        if api_token.user_id != user_id.as_str() {
            return Err(DomainError::Forbidden);
        }

        self.api_token_repository.delete(&crate::domain::ApiTokenId::new(api_token_id)).await?;
        Ok(())
    }

    pub async fn validate_api_token(&self, api_token_raw: &str) -> Result<ApiToken, DomainError> {
        let raw_token = OpaqueApiToken::from_raw(api_token_raw)?;

        let api_token = self
            .api_token_repository
            .get_by_hash(raw_token.hashed.clone().as_str())
            .await?
            .ok_or_else(|| DomainError::NotFound("API token not found".to_string()))?;

        if api_token.is_revoked() {
            return Err(DomainError::Unauthorized("API token has been revoked".to_string()));
        }

        if api_token.is_expired() {
            return Err(DomainError::Unauthorized("API token has expired".to_string()));
        }

        Ok(api_token)
    }

    pub async fn mark_api_token_as_used(&self, api_token_id: String) -> Result<(), DomainError> {
        self.api_token_repository.update_last_used(&crate::domain::ApiTokenId::new(api_token_id)).await?;
        Ok(())
    }
}

#[inline]
fn generate_ulid() -> String {
    ulid::Ulid::new().to_string().to_lowercase()
}
