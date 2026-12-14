// src/db.rs
use crate::connection::{execute_on, execute_script_on};
use crate::db_types::Pool;
use crate::error::SqlxOrmError;
use crate::query::Query;
use crate::transaction::{Tx, transaction_on};

/// Every operation on one explicit pool, in the same order as the global API.
///
/// Create one with [`pool`](crate::pool). The handle only holds a [`Pool`], so
/// cloning it is cheap: it increments an internal `Arc`.
///
/// ```no_run
/// # use sqlx_orm as orm;
/// # async fn example(pool: &orm::Pool) -> Result<(), orm::SqlxOrmError> {
/// let db = orm::pool(pool);
///
/// let count = db.table("users").count().await?;
/// db.execute("CREATE TABLE IF NOT EXISTS logs (id INTEGER)").await?;
///
/// db.transaction(async |tx| {
///     tx.table("users").set("name", "Alice").insert().await?;
///     Ok(())
/// })
/// .await?;
/// # Ok(())
/// # }
/// ```
#[derive(Debug, Clone)]
pub struct Db {
    pool: Pool,
}

impl Db {
    pub(crate) fn new(pool: &Pool) -> Self {
        Self { pool: pool.clone() }
    }

    /// The underlying sqlx pool, for direct sqlx usage.
    pub fn raw(&self) -> &Pool {
        &self.pool
    }

    /// Start a query on `table` using this pool.
    ///
    /// The explicit-pool counterpart of [`table`](crate::table).
    pub fn table(&self, table: &str) -> Query {
        Query::table(table).pool(&self.pool)
    }

    /// Execute a single SQL statement on this pool.
    ///
    /// The statement is treated as trusted SQL; see
    /// [`execute`](crate::execute) for the same rules.
    pub async fn execute(&self, sql: &str) -> Result<u64, SqlxOrmError> {
        execute_on(&self.pool, sql).await
    }

    /// Execute one or more SQL statements on this pool.
    ///
    /// The script is **not** wrapped in a transaction; see
    /// [`execute_script`](crate::execute_script).
    pub async fn execute_script(&self, sql: &str) -> Result<u64, SqlxOrmError> {
        execute_script_on(&self.pool, sql).await
    }

    /// Run `f` inside a transaction on this pool: commits on success, rolls
    /// back on error.
    pub async fn transaction<F, T>(&self, f: F) -> Result<T, SqlxOrmError>
    where
        F: for<'a> AsyncFnOnce(&'a mut Tx) -> Result<T, SqlxOrmError>,
    {
        transaction_on(&self.pool, f).await
    }

    /// Begin a transaction on this pool and control `commit` / `rollback`
    /// yourself.
    pub async fn begin(&self) -> Result<Tx, SqlxOrmError> {
        Tx::begin_on(&self.pool).await
    }
}
