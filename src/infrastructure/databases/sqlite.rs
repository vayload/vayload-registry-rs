use anyhow::{Ok, Result};
use sqlx::SqlitePool;
use std::sync::Arc;

pub type DatabasePool = Arc<SqlitePool>;

pub async fn create_sqlite_pool(database_url: &str) -> Result<DatabasePool> {
    let pool = SqlitePool::connect(database_url).await?;

    Ok(Arc::new(pool))
}
