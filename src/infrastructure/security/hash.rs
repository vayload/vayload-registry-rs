use anyhow::Result;
use scrypt::{scrypt_check, scrypt_simple, ScryptParams};

use crate::domain::DomainError;

#[derive(Debug, Clone)]
pub struct HashingStrategy;

impl HashingStrategy {
    pub fn new() -> Self {
        Self
    }
}

impl crate::domain::HashingStrategy for HashingStrategy {
    fn hash(&self, password: &str) -> Result<String, DomainError> {
        let params =
            ScryptParams::new(15, 8, 1).map_err(|e| DomainError::Internal(format!("Invalid scrypt params: {}", e)))?;
        let hash =
            scrypt_simple(password, &params).map_err(|e| DomainError::Internal(format!("Failed to hash: {}", e)))?;
        Ok(hash)
    }

    fn verify(&self, password: &str, hash: &str) -> bool {
        scrypt_check(password, hash).is_ok()
    }
}
