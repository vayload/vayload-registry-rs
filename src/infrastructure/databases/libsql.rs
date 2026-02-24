use anyhow::Result;
use libsql::{Builder, Connection};

pub async fn create_libsql_connection(url: &str, token: &str) -> Result<Connection> {
    let db = if url.starts_with("libsql://") || url.starts_with("http") {
        Builder::new_remote(url.to_string(), token.to_string()).build().await?
    } else {
        let path = url.strip_prefix("libsql:").unwrap_or(url);
        Builder::new_local(path).build().await?
    };
    let conn = db.connect()?;
    Ok(conn)
}
