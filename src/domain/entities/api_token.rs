use chrono::{DateTime, Utc};

use crate::domain::error::DomainError;

pub const API_TOKEN_PREFIX: &str = "vpr_";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApiTokenId(String);

impl ApiTokenId {
    pub fn new(id: String) -> Self {
        Self(id)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyHash(String);

impl KeyHash {
    pub fn new(hash: String) -> Self {
        Self(hash)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyName(String);

impl KeyName {
    pub fn new(name: String) -> Result<Self, DomainError> {
        if name.is_empty() {
            return Err(DomainError::Validation("Key name cannot be empty".to_string()));
        }
        Ok(Self(name))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn into_inner(self) -> String {
        self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyScope {
    Global,
    Plugin(String),
}

impl KeyScope {
    pub fn as_str(&self) -> String {
        match self {
            KeyScope::Global => "global".to_string(),
            KeyScope::Plugin(id) => format!("plugin:{}", id),
        }
    }

    pub fn from_str(s: &str) -> Result<Self, DomainError> {
        match s {
            "global" => Ok(KeyScope::Global),
            s if s.starts_with("plugin:") => {
                let plugin_id = s[7..].to_string();
                if plugin_id.is_empty() {
                    return Err(DomainError::Validation("Plugin ID cannot be empty".to_string()));
                }
                Ok(KeyScope::Plugin(plugin_id))
            },
            _ => Err(DomainError::Validation("Invalid key scope".to_string())),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ApiToken {
    pub id: ApiTokenId,
    pub user_id: String,
    pub key_hash: KeyHash,
    pub key_raw: String,
    pub key_mask: String,
    pub name: KeyName,
    pub scope: KeyScope,
    pub plugin_id: Option<String>,
    pub description: String,
    pub created_at: DateTime<Utc>,
    pub last_used_at: Option<DateTime<Utc>>,
    pub expires_at: Option<DateTime<Utc>>,
    pub revoked_at: Option<DateTime<Utc>>,
    pub revoked_reason: Option<String>,
}

impl ApiToken {
    pub fn new(
        id: ApiTokenId,
        user_id: String,
        key_hash: KeyHash,
        key_raw: String,
        key_mask: String,
        name: KeyName,
        scope: KeyScope,
    ) -> Self {
        Self {
            id,
            user_id,
            key_hash,
            key_raw,
            key_mask,
            scope,
            name,
            plugin_id: None,
            description: String::from(""),
            created_at: Utc::now(),
            last_used_at: None,
            expires_at: None,
            revoked_at: None,
            revoked_reason: None,
        }
    }

    pub fn update_description(&mut self, description: String) {
        self.description = description;
    }

    pub fn revoke(&mut self) {
        self.revoked_at = Some(Utc::now());
    }

    pub fn update_last_used(&mut self) {
        self.last_used_at = Some(Utc::now());
    }

    pub fn is_revoked(&self) -> bool {
        self.revoked_at.is_some()
    }

    pub fn is_expired(&self) -> bool {
        if let Some(expires_at) = self.expires_at {
            return expires_at < Utc::now();
        }
        false
    }
}
