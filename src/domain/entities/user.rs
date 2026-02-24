use crate::domain::error::DomainError;
use chrono::{DateTime, Utc};

pub const SESSION_KEY: &str = "__access_token__";
pub const REFRESH_KEY: &str = "__refresh_token__";
pub const AVATAR_URL_KEY: &str = "__avatar_url__";
pub const IS_LOGGED_IN_KEY: &str = "__is_logged_in__";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserId(String);

impl UserId {
    pub fn new(id: String) -> Self {
        Self(id)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Email(String);

impl Email {
    pub fn new(email: String) -> Result<Self, DomainError> {
        if email.is_empty() {
            return Err(DomainError::Validation("Email cannot be empty".to_string()));
        }
        if !email.contains('@') {
            return Err(DomainError::Validation("Invalid email format".to_string()));
        }
        Ok(Self(email))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Username(String);

impl Username {
    pub fn new(username: String) -> Result<Self, DomainError> {
        if username.is_empty() {
            return Err(DomainError::Validation("Username cannot be empty".to_string()));
        }
        if username.len() < 3 {
            return Err(DomainError::Validation(
                "Username must be at least 3 characters".to_string(),
            ));
        }
        Ok(Self(username))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PasswordHash(String);

impl PasswordHash {
    pub fn new(hash: String) -> Self {
        Self(hash)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuthProvider {
    Password,
    GitHub,
    Google,
}

impl AuthProvider {
    pub fn as_str(&self) -> &str {
        match self {
            AuthProvider::Password => "password",
            AuthProvider::GitHub => "github",
            AuthProvider::Google => "google",
        }
    }

    pub fn from_str(s: &str) -> Result<Self, DomainError> {
        match s {
            "password" => Ok(AuthProvider::Password),
            "github" => Ok(AuthProvider::GitHub),
            "google" => Ok(AuthProvider::Google),
            _ => Err(DomainError::Validation("Invalid auth provider".to_string())),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct User {
    pub id: UserId,
    pub username: Username,
    pub email: Email,
    pub password_hash: Option<PasswordHash>,
    pub avatar_url: Option<String>,
    pub provider: AuthProvider,
    pub provider_id: String,
    pub verified_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub last_login_at: Option<DateTime<Utc>>,
}

impl User {
    pub fn new(
        id: UserId,
        username: Username,
        email: Email,
        avatar_url: Option<String>,
        provider: AuthProvider,
        provider_id: String,
        verified_at: Option<DateTime<Utc>>,
    ) -> Result<Self, DomainError> {
        Ok(Self {
            id,
            username,
            email,
            password_hash: None,
            avatar_url,
            provider,
            provider_id,
            verified_at,
            created_at: Utc::now(),
            last_login_at: None,
        })
    }

    pub fn set_password(&mut self, password_hash: PasswordHash) {
        self.password_hash = Some(password_hash);
    }

    pub fn unset_password(&mut self) {
        self.password_hash = None;
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RefreshToken {
    pub id: String,
    pub user_id: String,
    pub token_hash: String,
    pub expires_at: DateTime<Utc>,
    pub revoked: bool,
    pub revoked_reason: Option<String>,
    pub created_at: DateTime<Utc>,
}

impl RefreshToken {
    pub fn new(id: String, user_id: String, token_hash: String, expires_at: DateTime<Utc>) -> Self {
        Self {
            id,
            user_id,
            token_hash,
            expires_at,
            revoked: false,
            revoked_reason: None,
            created_at: Utc::now(),
        }
    }

    pub fn is_revoked(&self) -> bool {
        self.revoked
    }

    pub fn is_expired(&self) -> bool {
        self.expires_at < Utc::now()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AuthToken {
    pub access_token: String,
    pub refresh_token: String,
    pub refresh_token_hash: String,
    pub refresh_token_expires_in: u64, // Token expiration time in seconds
    pub expires_at: DateTime<Utc>,
    pub expires_in: u64, // Token expiration time in seconds
}

#[derive(Debug, Clone, PartialEq)]
pub struct AuthUser {
    pub user: User,
    pub token: AuthToken,
}
