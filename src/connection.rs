// src/connection.rs
use crate::db_types::Pool;
use crate::error::SqlxOrmError;
use std::sync::RwLock;

static POOL: RwLock<Option<Pool>> = RwLock::new(None);

#[cfg(feature = "sqlite")]
pub async fn connect(url: &str) -> Result<Pool, sqlx::Error> {
    sqlx::SqlitePool::connect(url).await
}

#[cfg(all(feature = "mysql", not(feature = "sqlite")))]
pub async fn connect(url: &str) -> Result<Pool, sqlx::Error> {
    sqlx::MySqlPool::connect(url).await
}

#[cfg(all(feature = "postgres", not(any(feature = "sqlite", feature = "mysql"))))]
pub async fn connect(url: &str) -> Result<Pool, sqlx::Error> {
    sqlx::PgPool::connect(url).await
}

/// Set or replace the global pool used by [`db`](crate::db), [`execute`] and
/// friends.
///
/// The last call wins. The previous pool, if any, is returned so the caller
/// can close it or log the replacement.
///
/// Queries and transactions that already started keep using the pool they
/// were created with; replacing the global pool does not cancel them. If the
/// old and new pools point at different databases, those in-flight operations
/// will still commit against the old database.
pub fn set_global(pool: Pool) -> Option<Pool> {
    POOL.write()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .replace(pool)
}

/// Returns a clone of the current global pool.
///
/// Cloning a pool is cheap: it only increments an internal `Arc`.
///
/// # Panics
///
/// Panics if [`set_global`] has never been called.
pub fn get_pool() -> Pool {
    POOL.read()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .as_ref()
        .expect("Database not initialized. Call set_global() first.")
        .clone()
}

pub async fn execute(sql: &str) -> Result<u64, SqlxOrmError> {
    let pool = get_pool();
    sqlx::query(sql)
        .execute(&pool)
        .await
        .map(|r| r.rows_affected())
        .map_err(|e| SqlxOrmError::new(e, sql))
}

pub async fn execute_with(pool: &Pool, sql: &str) -> Result<u64, SqlxOrmError> {
    sqlx::query(sql)
        .execute(pool)
        .await
        .map(|r| r.rows_affected())
        .map_err(|e| SqlxOrmError::new(e, sql))
}

/// If atomicity is required, please write it yourself in the script. `BEGIN; ... COMMIT;`
pub async fn execute_script(sql: &str) -> Result<u64, SqlxOrmError> {
    let pool = get_pool();
    execute_script_with(&pool, sql).await
}

pub async fn execute_script_with(pool: &Pool, sql: &str) -> Result<u64, SqlxOrmError> {
    sqlx::raw_sql(sql)
        .execute(pool)
        .await
        .map(|r| r.rows_affected())
        .map_err(|e| SqlxOrmError::new(e, sql))
}
