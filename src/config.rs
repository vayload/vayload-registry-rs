use base64::{engine::general_purpose, Engine as _};
#[cfg(feature = "turso")]
use libsql;
use serde::{Deserialize, Deserializer};
use std::sync::Arc;

use crate::{
    domain::{security::OAuthStrategyFacade, ApiTokenRepository, PluginRepository, UserRepository},
    infrastructure::{
        security::{oauth::OAuthStrategyFacadeImpl, HashingStrategy, JwtManager},
        storage::PluginStore,
    },
    services::{AuthService, PluginService},
};

#[cfg(feature = "storage-local")]
use crate::infrastructure::storage::LocalPluginStore;
#[cfg(feature = "r2")]
use crate::infrastructure::storage::{R2Config, R2PluginStore};

#[cfg(feature = "turso")]
use crate::infrastructure::repositories::{LibSqlApiTokenRepository, LibSqlPluginRepository, LibSqlUserRepository};
#[cfg(feature = "sqlite")]
use crate::infrastructure::repositories::{SqliteApiTokenRepository, SqlitePluginRepository, SqliteUserRepository};

fn from_base64<'de, D>(deserializer: D) -> Result<Vec<u8>, D::Error>
where
    D: Deserializer<'de>,
{
    let s: String = Deserialize::deserialize(deserializer)?;
    general_purpose::STANDARD.decode(&s).map_err(serde::de::Error::custom)
}

#[allow(dead_code)]
#[derive(Debug, Deserialize, Clone)]
pub struct AppConfig {
    pub database: DatabaseConfig,
    pub server: ServerConfig,
    pub oauth: OAuthConfig,
    pub storage: StorageConfig,
    pub security: SecurityConfig,
}

#[derive(Debug, Deserialize, Clone)]
pub struct SecurityConfig {
    #[serde(deserialize_with = "from_base64")]
    pub jwt_private_key: Vec<u8>,
    #[serde(deserialize_with = "from_base64")]
    pub jwt_public_key: Vec<u8>,
    pub jwt_expiration_time: u64,         // Expiration time in seconds
    pub jwt_refresh_expiration_days: u64, // Refresh token expiration time in days
}

#[derive(Debug, Deserialize, Clone)]
pub struct DatabaseConfig {
    pub url: String,
    #[allow(unused)]
    pub auth_token: Option<String>,
}

/// Configuración de almacenamiento de artefactos de plugins.
#[derive(Debug, Deserialize, Clone)]
pub struct StorageConfig {
    /// `"local"` o `"r2"`. Por defecto `"local"`.
    #[serde(default = "StorageConfig::default_provider")]
    pub provider: String,

    // Campos requeridos cuando provider = "r2"
    pub r2_account_id: Option<String>,
    pub r2_bucket: Option<String>,
    pub r2_access_key_id: Option<String>,
    pub r2_secret_access_key: Option<String>,

    /// Directorio base para provider = "local". Por defecto `"./storage"`.
    #[serde(default = "StorageConfig::default_local_dir")]
    pub local_dir: String,
}

impl StorageConfig {
    fn default_provider() -> String {
        "local".to_string()
    }
    fn default_local_dir() -> String {
        "./storage".to_string()
    }
}

#[derive(Debug, Deserialize, Clone)]
pub struct ServerConfig {
    pub host: String,
    pub port: u16,
    pub origins: Vec<String>,
    pub cookie_domain: String,
}

#[allow(dead_code)]
#[derive(Debug, Deserialize, Clone)]
pub struct OAuthConfig {
    pub github_web: OAuthProvider,
    pub github_cli: OAuthProvider,
    pub google_web: OAuthProvider,
    pub google_cli: OAuthProvider,
}

#[allow(dead_code)]
#[derive(Debug, Deserialize, Clone)]
pub struct OAuthProvider {
    pub client_id: String,
    pub client_secret: String,
    pub redirect_url: String,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            database: DatabaseConfig {
                url: "sqlite:./vayload_registry.db".to_string(),
                auth_token: None,
            },
            security: SecurityConfig {
                jwt_private_key: vec![],
                jwt_public_key: vec![],
                jwt_expiration_time: 15,
                jwt_refresh_expiration_days: 30,
            },
            storage: StorageConfig {
                provider: "local".to_string(),
                r2_account_id: None,
                r2_bucket: None,
                r2_access_key_id: None,
                r2_secret_access_key: None,
                local_dir: "./storage".to_string(),
            },
            server: ServerConfig {
                host: "localhost".to_string(),
                port: 8080,
                origins: vec![
                    "http://localhost:3000".to_string(),
                    "http://localhost:4321".to_string(),
                    "http://localhost:8080".to_string(),
                ],
                cookie_domain: "vayload.me".to_string(),
            },
            oauth: OAuthConfig {
                github_web: OAuthProvider {
                    client_id: "".to_string(),
                    client_secret: "".to_string(),
                    redirect_url: "http://localhost:8080/auth/github/callback".to_string(),
                },
                // Because github not supported multiple callback urls
                github_cli: OAuthProvider {
                    client_id: "".to_string(),
                    client_secret: "".to_string(),
                    redirect_url: "http://localhost:53682/callback".to_string(),
                },
                google_web: OAuthProvider {
                    client_id: "".to_string(),
                    client_secret: "".to_string(),
                    redirect_url: "http://localhost:8080/auth/google/callback".to_string(),
                },
                google_cli: OAuthProvider {
                    client_id: "".to_string(),
                    client_secret: "".to_string(),
                    redirect_url: "http://localhost:53682/callback".to_string(),
                },
            },
        }
    }
}

impl AppConfig {
    pub fn load() -> Result<Self, config::ConfigError> {
        config::Config::builder()
            .add_source(config::File::with_name("config").required(false))
            .build()?
            .try_deserialize()
    }
}

#[derive(Clone)]
pub struct AppState {
    pub jwt_manager: Arc<JwtManager>,
    pub config: Arc<AppConfig>,

    // services
    pub auth_service: Arc<AuthService>,
    pub plugin_service: Arc<PluginService>,
}

pub enum DbPool {
    #[cfg(feature = "sqlite")]
    Sqlite(Arc<sqlx::SqlitePool>),
    #[cfg(feature = "turso")]
    LibSql(libsql::Connection),
}

impl AppState {
    pub async fn new(
        pool: DbPool,
        jwt_manager: Arc<JwtManager>,
        hashing_strategy: Arc<HashingStrategy>,
        config: &AppConfig,
    ) -> Self {
        let (user_repository, api_key_repository, plugin_repository): (
            Arc<dyn UserRepository>,
            Arc<dyn ApiTokenRepository>,
            Arc<dyn PluginRepository>,
        ) = match pool {
            #[cfg(feature = "sqlite")]
            DbPool::Sqlite(p) => (
                Arc::new(SqliteUserRepository::new(p.clone())),
                Arc::new(SqliteApiTokenRepository::new(p.clone())),
                Arc::new(SqlitePluginRepository::new(p.clone())),
            ),
            #[cfg(feature = "turso")]
            DbPool::LibSql(p) => (
                Arc::new(LibSqlUserRepository::new(p.clone())),
                Arc::new(LibSqlApiTokenRepository::new(p.clone())),
                Arc::new(LibSqlPluginRepository::new(p.clone())),
            ),
        };

        // Construir el PluginStore según configuración
        let plugin_store: Arc<dyn PluginStore> = {
            let provider = config.storage.provider.as_str();
            match provider {
                #[cfg(feature = "r2")]
                "r2" => {
                    let r2_cfg = R2Config {
                        account_id: config
                            .storage
                            .r2_account_id
                            .clone()
                            .expect("VAYLOAD_STORAGE__R2_ACCOUNT_ID is required for r2 provider"),
                        bucket: config
                            .storage
                            .r2_bucket
                            .clone()
                            .expect("VAYLOAD_STORAGE__R2_BUCKET is required for r2 provider"),
                        access_key_id: config
                            .storage
                            .r2_access_key_id
                            .clone()
                            .expect("VAYLOAD_STORAGE__R2_ACCESS_KEY_ID is required for r2 provider"),
                        secret_access_key: config
                            .storage
                            .r2_secret_access_key
                            .clone()
                            .expect("VAYLOAD_STORAGE__R2_SECRET_ACCESS_KEY is required for r2 provider"),
                    };
                    Arc::new(R2PluginStore::new(r2_cfg).await.expect("Failed to create R2PluginStore"))
                },
                #[cfg(feature = "storage-local")]
                _ => Arc::new(LocalPluginStore::new(&config.storage.local_dir)),
                #[cfg(not(feature = "storage-local"))]
                _ => panic!("No storage backend available. Enable 'storage-local' or 'r2' feature."),
            }
        };

        let oauth_strategy: Arc<dyn OAuthStrategyFacade> = Arc::new(OAuthStrategyFacadeImpl::new(config));

        let auth_service = Arc::new(AuthService::new(
            user_repository.clone(),
            api_key_repository.clone(),
            hashing_strategy.clone(),
            oauth_strategy.clone(),
            jwt_manager.clone(),
        ));

        let plugin_service = Arc::new(PluginService::new(plugin_repository.clone(), plugin_store));

        Self {
            jwt_manager,
            auth_service,
            plugin_service,
            config: Arc::new(config.clone()),
        }
    }
}
