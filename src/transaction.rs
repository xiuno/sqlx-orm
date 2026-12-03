// src/transaction.rs
use crate::connection::get_pool;
use crate::db_types::{Pool, Transaction};
use crate::error::SqlxOrmError;
use crate::query::Query;

pub struct Tx {
    inner: Option<Transaction<'static>>,
}

impl Tx {
    /// Begin a transaction on the global pool (see [`set_global`](crate::set_global)).
    pub async fn begin() -> Result<Tx, SqlxOrmError> {
        let pool = get_pool();
        Tx::begin_with(&pool).await
    }

    /// Begin a transaction on an explicit pool.
    pub async fn begin_with(pool: &Pool) -> Result<Tx, SqlxOrmError> {
        // `Pool::begin()` already returns `Transaction<'static>`, because the
        // transaction owns a `PoolConnection` (and thus keeps the pool alive).
        let tx = pool.begin().await?;
        Ok(Tx { inner: Some(tx) })
    }

    pub fn db(&mut self, table: &str) -> TxQuery<'_> {
        TxQuery {
            query: Query::table(table),
            tx: self.inner.as_mut().expect("transaction already consumed"),
        }
    }

    /// Access the raw transaction for direct sqlx usage.
    pub fn raw(&mut self) -> &mut Transaction<'static> {
        self.inner.as_mut().expect("transaction already consumed")
    }

    pub async fn commit(mut self) -> Result<(), SqlxOrmError> {
        let tx = self.inner.take().expect("transaction already consumed");
        tx.commit().await.map_err(SqlxOrmError::from)
    }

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
/// Use [`transaction_with`] to run the closure against an explicit pool.
pub async fn transaction<F, T>(f: F) -> Result<T, SqlxOrmError>
where
    F: for<'a> AsyncFnOnce(&'a mut Tx) -> Result<T, SqlxOrmError>,
{
    let pool = get_pool();
    transaction_with(&pool, f).await
}

/// Convenience function on an explicit pool: auto-commits on success,
/// auto-rollbacks on error.
pub async fn transaction_with<F, T>(pool: &Pool, f: F) -> Result<T, SqlxOrmError>
where
    F: for<'a> AsyncFnOnce(&'a mut Tx) -> Result<T, SqlxOrmError>,
{
    let mut tx = Tx::begin_with(pool).await?;
    let result = f(&mut tx).await?;
    tx.commit().await?;
    Ok(result)
}

pub struct TxQuery<'a> {
    query: Query,
    tx: &'a mut Transaction<'static>,
}

impl<'a> TxQuery<'a> {
    pub fn set(mut self, col: &str, val: impl crate::types::IntoValue) -> Self {
        self.query = self.query.set(col, val);
        self
    }

    pub fn set_expr(mut self, col: &str, expr: &str) -> Self {
        self.query = self.query.set_expr(col, expr);
        self
    }

    pub fn filter(mut self, col: &str, val: impl crate::types::IntoValue) -> Self {
        self.query = self.query.filter(col, val);
        self
    }

    pub fn filter_op(
        mut self,
        col: &str,
        op: &'static str,
        val: impl crate::types::IntoValue,
    ) -> Self {
        self.query = self.query.filter_op(col, op, val);
        self
    }

    pub fn filter_in(mut self, col: &str, vals: Vec<impl crate::types::IntoValue>) -> Self {
        self.query = self.query.filter_in(col, vals);
        self
    }

    pub fn filter_null(mut self, col: &str) -> Self {
        self.query = self.query.filter_null(col);
        self
    }

    pub fn filter_not_null(mut self, col: &str) -> Self {
        self.query = self.query.filter_not_null(col);
        self
    }

    pub fn filter_expr(mut self, expr: &str) -> Self {
        self.query = self.query.filter_expr(expr);
        self
    }

    pub fn order_by(mut self, col: &str, dir: &str) -> Self {
        self.query = self.query.order_by(col, dir);
        self
    }

    pub fn offset(mut self, n: i64) -> Self {
        self.query = self.query.offset(n);
        self
    }

    pub fn limit(mut self, n: i64) -> Self {
        self.query = self.query.limit(n);
        self
    }

    pub fn auto_timestamps(mut self) -> Self {
        self.query = self.query.auto_updated_at();
        self
    }

    pub async fn insert(self) -> Result<i64, SqlxOrmError> {
        self.query.insert_tx(self.tx).await
    }

    pub async fn insert_ignore(self) -> Result<i64, SqlxOrmError> {
        self.query.insert_ignore_tx(self.tx).await
    }

    pub async fn update(self) -> Result<u64, SqlxOrmError> {
        self.query.update_tx(self.tx).await
    }

    pub async fn delete(self) -> Result<u64, SqlxOrmError> {
        self.query.delete_tx(self.tx).await
    }

    pub async fn count(self) -> Result<i64, SqlxOrmError> {
        self.query.count_tx(self.tx).await
    }

    pub async fn get<T>(self) -> Result<Vec<T>, SqlxOrmError>
    where
        T: for<'r> sqlx::FromRow<'r, crate::db_types::Row> + Send + Unpin,
    {
        self.query.fetch_all_tx(self.tx).await
    }

    pub async fn first<T>(self) -> Result<Option<T>, SqlxOrmError>
    where
        T: for<'r> sqlx::FromRow<'r, crate::db_types::Row> + Send + Unpin,
    {
        self.query.fetch_one_tx(self.tx).await
    }

    pub async fn upsert(self, conflict_cols: &[&str]) -> Result<i64, SqlxOrmError> {
        self.query.upsert_tx(self.tx, conflict_cols).await
    }
}
