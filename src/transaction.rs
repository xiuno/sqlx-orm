// src/transaction.rs
use crate::connection::get_pool;
use crate::db_types::{Pool, Transaction};
use crate::error::SqlxOrmError;
use crate::query::Query;

/// An open transaction.
///
/// Prefer [`transaction`] or [`crate::Db::transaction`], which commit on
/// success and roll back on error. Use [`Tx::begin`] / [`crate::Db::begin`]
/// directly only when you need to control `commit` and `rollback` yourself.
pub struct Tx {
    inner: Option<Transaction<'static>>,
}

impl Tx {
    /// Begin a transaction on the global pool (see [`set_global`](crate::set_global)).
    pub async fn begin() -> Result<Tx, SqlxOrmError> {
        Tx::begin_on(&get_pool()).await
    }

    /// Begin a transaction on `pool`.
    pub(crate) async fn begin_on(pool: &Pool) -> Result<Tx, SqlxOrmError> {
        // `Pool::begin()` already returns `Transaction<'static>`, because the
        // transaction owns a `PoolConnection` (and thus keeps the pool alive).
        let tx = pool.begin().await?;
        Ok(Tx { inner: Some(tx) })
    }

    /// Begin a transaction on an explicit pool.
    ///
    /// Deprecated: use [`pool`](crate::pool) instead, e.g.
    /// `orm::pool(&pool).begin()`.
    #[deprecated(since = "0.8.4", note = "use `pool(&pool).begin()` instead")]
    pub async fn begin_with(pool: &Pool) -> Result<Tx, SqlxOrmError> {
        Tx::begin_on(pool).await
    }

    /// Run a query inside this transaction.
    pub fn table(&mut self, table: &str) -> TxQuery<'_> {
        TxQuery {
            query: Query::table(table),
            tx: self.inner.as_mut().expect("transaction already consumed"),
        }
    }

    /// Access the raw transaction for direct sqlx usage.
    pub fn raw(&mut self) -> &mut Transaction<'static> {
        self.inner.as_mut().expect("transaction already consumed")
    }

    /// Commit the transaction.
    pub async fn commit(mut self) -> Result<(), SqlxOrmError> {
        let tx = self.inner.take().expect("transaction already consumed");
        tx.commit().await.map_err(SqlxOrmError::from)
    }

    /// Roll back the transaction.
    pub async fn rollback(mut self) -> Result<(), SqlxOrmError> {
        let tx = self.inner.take().expect("transaction already consumed");
        tx.rollback().await.map_err(SqlxOrmError::from)
    }
}

impl Drop for Tx {
    fn drop(&mut self) {
        // If inner is still Some, sqlx will rollback automatically on drop.
    }
}

/// Convenience function on the global pool: auto-commits on success,
/// auto-rollbacks on error.
///
/// Use [`crate::Db::transaction`] to run the closure against an explicit pool.
pub async fn transaction<F, T>(f: F) -> Result<T, SqlxOrmError>
where
    F: for<'a> AsyncFnOnce(&'a mut Tx) -> Result<T, SqlxOrmError>,
{
    transaction_on(&get_pool(), f).await
}

/// Run `f` inside a transaction on `pool`; commits on success, rolls back on
/// error.
pub(crate) async fn transaction_on<F, T>(pool: &Pool, f: F) -> Result<T, SqlxOrmError>
where
    F: for<'a> AsyncFnOnce(&'a mut Tx) -> Result<T, SqlxOrmError>,
{
    let mut tx = Tx::begin_on(pool).await?;
    let result = f(&mut tx).await?;
    tx.commit().await?;
    Ok(result)
}

/// Convenience function on an explicit pool: auto-commits on success,
/// auto-rollbacks on error.
///
/// Deprecated: use [`pool`](crate::pool) instead, e.g.
/// `orm::pool(&pool).transaction(f)`.
#[deprecated(since = "0.8.4", note = "use `pool(&pool).transaction(f)` instead")]
pub async fn transaction_with<F, T>(pool: &Pool, f: F) -> Result<T, SqlxOrmError>
where
    F: for<'a> AsyncFnOnce(&'a mut Tx) -> Result<T, SqlxOrmError>,
{
    transaction_on(pool, f).await
}

/// A [`Query`] bound to an open transaction.
///
/// Created by [`Tx::table`]; the methods mirror [`Query`], but run inside the
/// transaction and return [`i64`] row ids where applicable.
pub struct TxQuery<'a> {
    query: Query,
    tx: &'a mut Transaction<'static>,
}

impl<'a> TxQuery<'a> {
    /// Set `col` to a bound value.
    pub fn set(mut self, col: &str, val: impl crate::types::IntoValue) -> Self {
        self.query = self.query.set(col, val);
        self
    }

    /// Set `col` to a raw SQL expression.
    pub fn set_expr(mut self, col: &str, expr: &str) -> Self {
        self.query = self.query.set_expr(col, expr);
        self
    }

    /// Add `col = value` to the `WHERE` clause.
    pub fn filter(mut self, col: &str, val: impl crate::types::IntoValue) -> Self {
        self.query = self.query.filter(col, val);
        self
    }

    /// Add `col <op> value` to the `WHERE` clause.
    pub fn filter_op(
        mut self,
        col: &str,
        op: &'static str,
        val: impl crate::types::IntoValue,
    ) -> Self {
        self.query = self.query.filter_op(col, op, val);
        self
    }

    /// Add `col IN (...)` to the `WHERE` clause.
    pub fn filter_in(mut self, col: &str, vals: Vec<impl crate::types::IntoValue>) -> Self {
        self.query = self.query.filter_in(col, vals);
        self
    }

    /// Add `col IS NULL` to the `WHERE` clause.
    pub fn filter_null(mut self, col: &str) -> Self {
        self.query = self.query.filter_null(col);
        self
    }

    /// Add `col IS NOT NULL` to the `WHERE` clause.
    pub fn filter_not_null(mut self, col: &str) -> Self {
        self.query = self.query.filter_not_null(col);
        self
    }

    /// Add a raw SQL fragment to the `WHERE` clause.
    pub fn filter_expr(mut self, expr: &str) -> Self {
        self.query = self.query.filter_expr(expr);
        self
    }

    /// Add `ORDER BY col dir`.
    pub fn order_by(mut self, col: &str, dir: &str) -> Self {
        self.query = self.query.order_by(col, dir);
        self
    }

    /// Skip the first `n` rows.
    pub fn offset(mut self, n: i64) -> Self {
        self.query = self.query.offset(n);
        self
    }

    /// Return at most `n` rows.
    pub fn limit(mut self, n: i64) -> Self {
        self.query = self.query.limit(n);
        self
    }

    /// Set `updated_at` to now on update if it was not set explicitly.
    pub fn auto_updated_at(mut self) -> Self {
        self.query = self.query.auto_updated_at();
        self
    }

    /// Deprecated alias of [`TxQuery::auto_updated_at`].
    #[deprecated(note = "renamed to `auto_updated_at`")]
    pub fn auto_timestamps(self) -> Self {
        self.auto_updated_at()
    }

    /// Insert a row and return its generated primary key.
    pub async fn insert(self) -> Result<i64, SqlxOrmError> {
        self.query.insert_tx(self.tx).await
    }

    /// Insert a row, ignoring conflicts; returns `0` if nothing was inserted.
    pub async fn insert_ignore(self) -> Result<i64, SqlxOrmError> {
        self.query.insert_ignore_tx(self.tx).await
    }

    /// Update matching rows and return the number of affected rows.
    pub async fn update(self) -> Result<u64, SqlxOrmError> {
        self.query.update_tx(self.tx).await
    }

    /// Delete matching rows and return the number of affected rows.
    pub async fn delete(self) -> Result<u64, SqlxOrmError> {
        self.query.delete_tx(self.tx).await
    }

    /// Count matching rows.
    pub async fn count(self) -> Result<i64, SqlxOrmError> {
        self.query.count_tx(self.tx).await
    }

    /// Render the `SELECT` statement this query would run; for debugging only.
    pub fn debug_select(&self) -> Result<String, SqlxOrmError> {
        self.query.debug_select()
    }

    /// Fetch all matching rows. Alias of [`Query::fetch_all`].
    pub async fn fetch_all<T>(self) -> Result<Vec<T>, SqlxOrmError>
    where
        T: for<'r> sqlx::FromRow<'r, crate::db_types::Row> + Send + Unpin,
    {
        self.query.fetch_all_tx(self.tx).await
    }

    /// Deprecated alias of [`TxQuery::fetch_all`].
    #[deprecated(note = "renamed to `fetch_all`")]
    pub async fn get<T>(self) -> Result<Vec<T>, SqlxOrmError>
    where
        T: for<'r> sqlx::FromRow<'r, crate::db_types::Row> + Send + Unpin,
    {
        self.fetch_all().await
    }

    /// Fetch the first matching row, or `None` if nothing matches.
    pub async fn fetch_one<T>(self) -> Result<Option<T>, SqlxOrmError>
    where
        T: for<'r> sqlx::FromRow<'r, crate::db_types::Row> + Send + Unpin,
    {
        self.query.fetch_one_tx(self.tx).await
    }

    /// Deprecated alias of [`TxQuery::fetch_one`].
    #[deprecated(note = "renamed to `fetch_one`")]
    pub async fn first<T>(self) -> Result<Option<T>, SqlxOrmError>
    where
        T: for<'r> sqlx::FromRow<'r, crate::db_types::Row> + Send + Unpin,
    {
        self.fetch_one().await
    }

    /// Insert, or update on a conflict of `conflict_cols`; returns the row id.
    pub async fn upsert(self, conflict_cols: &[&str]) -> Result<i64, SqlxOrmError> {
        self.query.upsert_tx(self.tx, conflict_cols).await
    }
}
