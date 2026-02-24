use chrono::Utc;
use jsonwebtoken::{decode, encode, Algorithm, DecodingKey, EncodingKey, Header, Validation};
use serde::{Deserialize, Serialize};
use std::{sync::Arc, time::Duration};

use crate::domain::{entities::user::AuthToken, security::Claims, DomainError};

use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use rand::rngs::OsRng;
use rand::RngCore;
use sha2::{Digest, Sha256};

pub struct OpaqueToken {
    pub raw: String,
    pub hashed: String,
}

impl OpaqueToken {
    pub fn generate() -> Self {
        let mut bytes = [0u8; 32];
        OsRng.fill_bytes(&mut bytes);

        let raw = URL_SAFE_NO_PAD.encode(bytes);

        let mut hasher = Sha256::new();
        hasher.update(&bytes);
        let hashed = format!("{:x}", hasher.finalize());

        Self { raw, hashed }
    }

    pub fn from_base64(encoded: &str) -> Result<Self, base64::DecodeError> {
        let bytes = URL_SAFE_NO_PAD.decode(encoded)?;
        let mut hasher = Sha256::new();
        hasher.update(&bytes);
        let hashed = format!("{:x}", hasher.finalize());

        Ok(Self { raw: encoded.to_string(), hashed })
    }
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct RawClaims {
    pub aud: String, // Audience
    pub sub: String, // Subject (user_id)
    pub exp: u64,    // Expiration time
    pub iat: u64,    // Issued at
}

#[derive(Clone, Debug)]
pub struct JwtManager {
    encoding_key: EncodingKey,
    decoding_key: DecodingKey,
    token_duration: Duration,
    refresh_token_duration: Duration,

    //
    audience: String,
}

pub type JwtManagerArc = Arc<JwtManager>;

impl JwtManager {
    pub fn new(public_key: &[u8], private_key: &[u8], expires_in: u64, refresh_expires_in: u64) -> Self {
        let public_key = EncodingKey::from_ed_der(public_key);
        let private_key = DecodingKey::from_ed_der(private_key);

        Self {
            encoding_key: public_key,
            decoding_key: private_key,
            token_duration: Duration::from_mins(expires_in),
            refresh_token_duration: Duration::from_hours(refresh_expires_in * 24),
            audience: "vayload_registry".to_string(),
        }
    }

    pub fn encode(&self, user_id: &str) -> Result<AuthToken, DomainError> {
        let now = Utc::now();
        let exp = now
            + chrono::Duration::from_std(self.token_duration)
                .map_err(|e| DomainError::Internal(format!("Duration conversion error: {}", e)))?;

        let claims = RawClaims {
            aud: self.audience.clone(),
            sub: user_id.to_string(),
            exp: exp.timestamp() as u64,
            iat: now.timestamp() as u64,
        };

        let mut header = Header::new(Algorithm::EdDSA);

        let token_string =
            encode(&header, &claims, &self.encoding_key).map_err(|e| DomainError::Jwt(format!("Fails {}", e)))?;

        let refresh_token = OpaqueToken::generate();

        Ok(AuthToken {
            access_token: token_string,
            refresh_token: refresh_token.raw,
            refresh_token_hash: refresh_token.hashed,
            refresh_token_expires_in: self.refresh_token_duration.as_secs(),
            expires_at: exp,
            expires_in: self.token_duration.as_secs(),
        })
    }

    pub fn decode(&self, token: &str) -> Result<Claims, DomainError> {
        let mut validation = Validation::new(Algorithm::EdDSA);
        validation.set_audience(&[self.audience.as_str()]);
        validation.validate_exp = true;

        let token_data = decode::<RawClaims>(token, &self.decoding_key, &validation)
            .map_err(|e| DomainError::Unauthorized(format!("Invalid token: {}", e)))?;

        let claims = Claims {
            aud: token_data.claims.aud,
            sub: token_data.claims.sub,
            exp: token_data.claims.exp,
            iat: token_data.claims.iat,
        };

        if claims.exp < Utc::now().timestamp() as u64 {
            return Err(DomainError::Unauthorized("Token expired".to_string()));
        }
        if claims.iat > Utc::now().timestamp() as u64 {
            return Err(DomainError::Unauthorized("Token issued in the future".to_string()));
        }
        if claims.iat > claims.exp {
            return Err(DomainError::Unauthorized("Token issued after expiration".to_string()));
        }
        if claims.aud != self.audience {
            return Err(DomainError::Unauthorized("Invalid audience".to_string()));
        }

        Ok(claims)
    }
}

impl crate::domain::JwtManager for JwtManager {
    fn generate_token(&self, user_id: &str) -> Result<AuthToken, DomainError> {
        self.encode(user_id).map_err(|e| DomainError::Jwt(format!("Fails {}", e)))
    }

    fn verify_token(&self, token: &str) -> Result<Claims, DomainError> {
        self.decode(token).map_err(|e| DomainError::Jwt(format!("Fails {}", e)))
    }
}
