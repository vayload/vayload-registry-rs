use std::sync::Arc;

use actix_web::HttpServer;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::{self, layer::SubscriberExt};

use crate::{
    config::AppState,
    infrastructure::security::{HashingStrategy, JwtManager},
};

mod config;
mod container;
mod create_app;
mod domain;
mod errors;
mod infrastructure;
mod services;
mod transports;

#[actix_web::main]
async fn main() -> std::io::Result<()> {
    let file = std::fs::OpenOptions::new().create(true).append(true).open("app.log")?;

    tracing_subscriber::registry()
        .with(tracing_subscriber::fmt::layer().json().with_writer(file))
        .init();

    let config = config::AppConfig::load().expect("fails to load configuration");
    let address = format!("{}:{}", config.server.host, config.server.port);

    let pool = if config.database.url.starts_with("libsql://")
        || config.database.url.starts_with("https://")
        || config.database.url.starts_with("libsql:")
    {
        #[cfg(feature = "turso")]
        {
            let conn = crate::infrastructure::databases::libsql::create_libsql_connection(
                &config.database.url,
                config.database.auth_token.as_deref().unwrap_or_default(),
            )
            .await
            .expect("fail to connect to Turso database");
            config::DbPool::LibSql(conn)
        }
        #[cfg(not(feature = "turso"))]
        {
            panic!("Turso support is not enabled. Please enable the 'turso' feature.");
        }
    } else {
        #[cfg(feature = "sqlite")]
        {
            let pool = crate::infrastructure::databases::sqlite::create_sqlite_pool(&config.database.url)
                .await
                .expect("fail to connect to SQLite database");
            config::DbPool::Sqlite(pool)
        }
        #[cfg(not(feature = "sqlite"))]
        {
            panic!("SQLite support is not enabled. Please enable the 'sqlite' feature.");
        }
    };

    let jwt_manager = Arc::new(JwtManager::new(
        &config.security.jwt_public_key,
        &config.security.jwt_private_key,
        config.security.jwt_expiration_time,
        config.security.jwt_refresh_expiration_days,
    ));

    let hashing_strategy = Arc::new(HashingStrategy::new());

    let app_state = AppState::new(pool, jwt_manager.clone(), hashing_strategy.clone(), &config).await;

    let container = Arc::new(container::Container::new());

    let server = HttpServer::new(move || create_app::create_app(container.clone(), &config, app_state.clone()))
        .bind(&address)?;

    println!("Listening on http://{}", address);

    server.run().await
}
