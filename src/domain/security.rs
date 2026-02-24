use crate::domain::{entities::user::AuthToken, DomainError};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};

pub trait HashingStrategy: Send + Sync {
    fn hash(&self, password: &str) -> Result<String, DomainError>;

    fn verify(&self, password: &str, hash: &str) -> bool;
}

#[derive(Debug, Clone)]
pub enum ClientType {
    Web,
    Cli,
}

impl ClientType {
    pub fn from_str(s: &str) -> Result<Self, DomainError> {
        match s {
            "web" => Ok(ClientType::Web),
            "cli" => Ok(ClientType::Cli),
            "" => Ok(ClientType::Web),
            _ => Err(DomainError::Validation("Invalid client type".into())),
        }
    }

    pub fn to_str(&self) -> &'static str {
        match self {
            ClientType::Web => "web",
            ClientType::Cli => "cli",
        }
    }
}

impl Default for ClientType {
    fn default() -> Self {
        ClientType::Web
    }
}

pub enum AuthType {
    User,
    ApiToken,
}

#[derive(Debug, Clone)]
pub struct OAuthState {
    pub origin_uri: String,
    pub redirect_uri: Option<String>,
    pub code_challenge: String,
    pub state: String,
    pub client_type: ClientType,
}

impl OAuthState {
    pub fn to_base64(&self) -> String {
        let raw = format!(
            "{}|{}|{}|{}|{}",
            self.state,
            self.origin_uri,
            self.redirect_uri.clone().unwrap_or_default(),
            self.code_challenge,
            self.client_type.to_str()
        );

        URL_SAFE_NO_PAD.encode(raw)
    }

    pub fn from_base64(s: &str) -> Result<Self, DomainError> {
        let bytes = URL_SAFE_NO_PAD.decode(s).map_err(|e| DomainError::Validation(format!("Invalid base64: {}", e)))?;

        let decoded = String::from_utf8(bytes).map_err(|e| DomainError::Validation(format!("Invalid UTF-8: {}", e)))?;
        let parts: Vec<&str> = decoded.split('|').collect();

        if parts.len() != 5 {
            return Err(DomainError::Validation("Invalid state format".into()));
        }

        Ok(Self {
            state: parts[0].to_string(),
            origin_uri: parts[1].to_string(),
            redirect_uri: if parts[2].is_empty() {
                None
            } else {
                Some(parts[2].to_string())
            },
            code_challenge: parts[3].to_string(),
            client_type: ClientType::from_str(parts[4])
                .map_err(|_| DomainError::Validation("Invalid client type".into()))?,
        })
    }
}

pub struct OAuthUser {
    pub sid: String,
    pub email: String,
    pub email_verified: bool,
    pub name: String,
    pub first_name: String,
    pub last_name: String,
    pub avatar_url: String,
}

pub enum OAuthProvider {
    Google,
    GitHub,
}

impl OAuthProvider {
    pub fn from_str(s: &str) -> Result<Self, DomainError> {
        match s {
            "google" => Ok(OAuthProvider::Google),
            "github" => Ok(OAuthProvider::GitHub),
            _ => Err(DomainError::Conflict("Invalid OAuth provider".to_string())),
        }
    }
}

impl OAuthProvider {
    pub fn name(&self) -> &str {
        match self {
            OAuthProvider::Google => "google",
            OAuthProvider::GitHub => "github",
        }
    }
}

use async_trait::async_trait;

#[async_trait]
pub trait OAuthStrategyFacade: Send + Sync {
    fn get_authentication_uri(&self, strategy: &OAuthProvider, state: &OAuthState) -> Result<String, DomainError>;
    async fn exchange_code(
        &self,
        strategy: &OAuthProvider,
        client_type: &ClientType,
        code: &str,
    ) -> Result<OAuthUser, DomainError>;
}

#[derive(Clone)]
pub struct Claims {
    pub aud: String, // Audience
    pub sub: String, // Subject (user_id)
    pub exp: u64,    // Expiration time
    pub iat: u64,    // Issued at
}

pub trait JwtManager: Send + Sync {
    fn generate_token(&self, user_id: &str) -> Result<AuthToken, DomainError>;

    fn verify_token(&self, token: &str) -> Result<Claims, DomainError>;
}
