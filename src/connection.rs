// src/connection.rs
use crate::db_types::Pool;
use crate::error::SqlxOrmError;
use std::sync::RwLock;

static POOL: RwLock<Option<Pool>> = RwLock::new(None);

/// Connect to the database selected by the enabled backend feature.
///
/// The URL format is the same as in sqlx, for example `sqlite::memory:`,
/// `mysql://user:pass@localhost/db` or `postgres://user:pass@localhost/db`.
#[cfg(feature = "sqlite")]
pub async fn connect(url: &str) -> Result<Pool, SqlxOrmError> {
    sqlx::SqlitePool::connect(url)
        .await
        .map_err(SqlxOrmError::from)
}

/// Connect to the database selected by the enabled backend feature.
///
/// The URL format is the same as in sqlx, for example `sqlite::memory:`,
/// `mysql://user:pass@localhost/db` or `postgres://user:pass@localhost/db`.
#[cfg(all(feature = "mysql", not(feature = "sqlite")))]
pub async fn connect(url: &str) -> Result<Pool, SqlxOrmError> {
    sqlx::MySqlPool::connect(url)
        .await
        .map_err(SqlxOrmError::from)
}

/// Connect to the database selected by the enabled backend feature.
///
/// The URL format is the same as in sqlx, for example `sqlite::memory:`,
/// `mysql://user:pass@localhost/db` or `postgres://user:pass@localhost/db`.
#[cfg(all(feature = "postgres", not(any(feature = "sqlite", feature = "mysql"))))]
pub async fn connect(url: &str) -> Result<Pool, SqlxOrmError> {
    sqlx::PgPool::connect(url).await.map_err(SqlxOrmError::from)
}

/// Set or replace the global pool used by [`table`](crate::table), [`execute`] and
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

/// Returns a clone of the current global pool, or `None` if [`set_global`] was
/// never called.
///
/// Used when a query is created, so that creating a query without a pool does
/// not panic; the panic (if any) is deferred to the terminal method, which can
/// say which pool is missing and how to supply one.
pub(crate) fn try_get_pool() -> Option<Pool> {
    POOL.read()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .clone()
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

/// Execute a single SQL statement on the global pool.
///
/// Returns the number of affected rows. Use [`execute_script`] for multiple
/// statements, or [`crate::Db::execute`] to pass a pool explicitly.
///
/// The statement is handed to sqlx as trusted SQL (`sqlx::AssertSqlSafe`),
/// because sqlx 0.9 requires it for non-`'static` strings. Never build it from
/// untrusted input.
pub async fn execute(sql: &str) -> Result<u64, SqlxOrmError> {
    execute_on(&get_pool(), sql).await
}

/// Execute a single SQL statement on `pool`.
pub(crate) async fn execute_on(pool: &Pool, sql: &str) -> Result<u64, SqlxOrmError> {
    sqlx::query(sqlx::AssertSqlSafe(sql))
        .execute(pool)
        .await
        .map(|r| r.rows_affected())
        .map_err(|e| SqlxOrmError::new(e, sql))
}

/// Execute a single SQL statement on the given pool.
///
/// Deprecated: use [`pool`](crate::pool) instead, e.g.
/// `orm::pool(&pool).execute(sql)`.
#[deprecated(since = "0.9.3", note = "use `pool(&pool).execute(sql)` instead")]
pub async fn execute_with(pool: &Pool, sql: &str) -> Result<u64, SqlxOrmError> {
    execute_on(pool, sql).await
}

/// Execute one or more SQL statements on the global pool.
///
/// The script is **not** wrapped in a transaction. Add `BEGIN; ... COMMIT;`
/// yourself if the whole script must be atomic. Use [`crate::Db::execute_script`] to
/// pass a pool explicitly.
///
/// Like [`execute`], the script is treated as trusted SQL.
pub async fn execute_script(sql: &str) -> Result<u64, SqlxOrmError> {
    execute_script_on(&get_pool(), sql).await
}

/// Execute one or more SQL statements on `pool`.
pub(crate) async fn execute_script_on(pool: &Pool, sql: &str) -> Result<u64, SqlxOrmError> {
    sqlx::raw_sql(sqlx::AssertSqlSafe(sql))
        .execute(pool)
        .await
        .map(|r| r.rows_affected())
        .map_err(|e| SqlxOrmError::new(e, sql))
}

/// Execute one or more SQL statements on the given pool.
///
/// Deprecated: use [`pool`](crate::pool) instead, e.g.
/// `orm::pool(&pool).execute_script(sql)`.
#[deprecated(
    since = "0.9.3",
    note = "use `pool(&pool).execute_script(sql)` instead"
)]
pub async fn execute_script_with(pool: &Pool, sql: &str) -> Result<u64, SqlxOrmError> {
    execute_script_on(pool, sql).await
}
