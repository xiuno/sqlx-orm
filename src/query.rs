// src/query.rs
use crate::db_types::{Arguments, Pool, Row, Transaction};
use crate::error::SqlxOrmError;
use crate::types::{IntoValue, NullType, SetValue, Value, Where};
use chrono::{DateTime, NaiveDate, NaiveDateTime, NaiveTime, Utc};

/// Build an error for a query the builder cannot express as valid SQL.
fn builder_error(msg: &str) -> SqlxOrmError {
    SqlxOrmError::new(sqlx::Error::InvalidArgument(msg.to_owned()), "")
}

/// A chainable query on a single table.
///
/// Create one with [`table`](crate::table) (global pool) or
/// [`pool`](crate::pool) (explicit pool: `orm::pool(&pool).table("users")`),
/// then chain `set`, `filter`, `order_by`, ... and finish with a terminal
/// method such as [`Query::insert`], [`Query::update`], [`Query::delete`],
/// [`Query::fetch_one`] or [`Query::fetch_all`].
#[derive(Debug, Clone)]
pub struct Query {
    pool: Option<Pool>,
    table: String,
    sets: Vec<(String, SetValue)>,
    wheres: Vec<Where>,
    order: Option<(String, String)>,
    limit_val: Option<i64>,
    offset_val: Option<i64>,
    auto_updated_at: bool,
}

impl Query {
    pub(crate) fn table(table: &str) -> Self {
        Self {
            pool: None,
            table: table.to_owned(),
            sets: Vec::new(),
            wheres: Vec::new(),
            order: None,
            limit_val: None,
            offset_val: None,
            auto_updated_at: false,
        }
    }

    /// Run this query on `pool` instead of the global pool.
    ///
    /// Cloning a pool is cheap, so this only increments an internal `Arc`.
    /// A pool passed here wins over the global pool, and also makes the query
    /// usable when [`set_global`](crate::set_global) was never called.
    ///
    /// ```no_run
    /// # use sqlx_orm as orm;
    /// # async fn example(pool: &orm::Pool) -> Result<(), orm::SqlxOrmError> {
    /// let count = orm::table("users").pool(pool).count().await?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn pool(mut self, pool: &Pool) -> Self {
        self.pool = Some(pool.clone());
        self
    }

    /// Capture the global pool, if any, at creation time.
    ///
    /// Used by [`table`](crate::table): a query keeps the global pool that was
    /// current when it was created, even if [`set_global`](crate::set_global)
    /// replaces it later. When no global pool is set, the query keeps no pool
    /// and the terminal method panics unless [`Query::pool`] supplies one.
    pub(crate) fn use_global_pool(mut self) -> Self {
        self.pool = crate::connection::try_get_pool();
        self
    }

    fn get_pool(&self) -> &Pool {
        self.pool.as_ref().expect(
            "No pool for this query. Call set_global() first, or pass one with \
             pool(&pool).table(...) / Query::pool(&pool).",
        )
    }

    /// Set `col` to a bound value.
    ///
    /// The value is sent as a parameter, never concatenated into the SQL.
    pub fn set(mut self, col: &str, val: impl IntoValue) -> Self {
        self.sets
            .push((col.to_owned(), SetValue::Bind(val.into_value())));
        self
    }

    /// Set `col` to a raw SQL expression, for example `NOW()`.
    ///
    /// The expression is inserted into the SQL as-is, so never pass untrusted
    /// input here.
    pub fn set_expr(mut self, col: &str, expr: &str) -> Self {
        self.sets
            .push((col.to_owned(), SetValue::Expr(expr.to_owned())));
        self
    }

    /// Add `col = value` to the `WHERE` clause.
    ///
    /// Binding `None` produces `col IS NULL`, not `col = NULL`.
    pub fn filter(self, col: &str, val: impl IntoValue) -> Self {
        self.filter_op(col, "=", val)
    }

    /// Add `col <op> value` to the `WHERE` clause.
    ///
    /// `op` is raw SQL (`"="`, `">"`, `"<="`, ...), so do not pass untrusted
    /// input here.
    pub fn filter_op(mut self, col: &str, op: &'static str, val: impl IntoValue) -> Self {
        self.wheres
            .push(Where::cmp(col.to_owned(), op, val.into_value()));
        self
    }

    /// Add `col IN (...)` to the `WHERE` clause.
    pub fn filter_in(mut self, col: &str, vals: Vec<impl IntoValue>) -> Self {
        let vals: Vec<Value> = vals.into_iter().map(|v| v.into_value()).collect();
        self.wheres.push(Where::In {
            col: col.to_owned(),
            vals,
        });
        self
    }

    /// Add `col IS NULL` to the `WHERE` clause.
    pub fn filter_null(mut self, col: &str) -> Self {
        self.wheres.push(Where::IsNull(col.to_owned()));
        self
    }

    /// Add `col IS NOT NULL` to the `WHERE` clause.
    pub fn filter_not_null(mut self, col: &str) -> Self {
        self.wheres.push(Where::IsNotNull(col.to_owned()));
        self
    }

    /// Add a raw SQL fragment to the `WHERE` clause.
    ///
    /// Useful for conditions the builder does not cover. The fragment is
    /// inserted as-is, so never pass untrusted input here.
    pub fn filter_expr(mut self, expr: &str) -> Self {
        self.wheres.push(Where::Expr(expr.to_owned()));
        self
    }

    /// Add `ORDER BY col dir`; `dir` is uppercased, so `"asc"` works.
    pub fn order_by(mut self, col: &str, dir: &str) -> Self {
        self.order = Some((col.to_owned(), dir.to_uppercase()));
        self
    }

    /// Skip the first `n` rows.
    pub fn offset(mut self, n: i64) -> Self {
        self.offset_val = Some(n);
        self
    }

    /// Return at most `n` rows.
    pub fn limit(mut self, n: i64) -> Self {
        self.limit_val = Some(n);
        self
    }

    /// Set `updated_at` to now on [`Query::update`] if it was not set explicitly.
    pub fn auto_updated_at(mut self) -> Self {
        self.auto_updated_at = true;
        self
    }

    fn bind_value(args: &mut Arguments, val: &Value) -> Result<(), SqlxOrmError> {
        use sqlx::Arguments;
        let result = match val {
            Value::Null => args.add(Option::<String>::None),
            Value::TypedNull(kind) => match kind {
                NullType::Bool => args.add(Option::<bool>::None),
                NullType::Int => args.add(Option::<i64>::None),
                NullType::Float => args.add(Option::<f64>::None),
                NullType::Text => args.add(Option::<String>::None),
                NullType::Date => args.add(Option::<NaiveDate>::None),
                NullType::Time => args.add(Option::<NaiveTime>::None),
                NullType::NaiveDateTime => args.add(Option::<NaiveDateTime>::None),
                NullType::DateTimeUtc => args.add(Option::<DateTime<Utc>>::None),
            },
            Value::Bool(b) => args.add(*b),
            Value::Int(i) => args.add(*i),
            Value::Float(f) => args.add(*f),
            Value::Text(s) => args.add(s.clone()),
            Value::Date(d) => args.add(*d),
            Value::Time(t) => args.add(*t),
            Value::NaiveDateTime(dt) => args.add(*dt),
            Value::DateTimeUtc(dt) => args.add(*dt),
        };
        result.map_err(|e| SqlxOrmError::from(sqlx::Error::Encode(e)))
    }

    fn placeholder(_idx: usize) -> String {
        #[cfg(feature = "postgres")]
        {
            format!("${}", _idx)
        }
        #[cfg(not(feature = "postgres"))]
        {
            "?".to_string()
        }
    }

    fn build_where(&self, args: &mut Arguments, start_idx: usize) -> Result<String, SqlxOrmError> {
        if self.wheres.is_empty() {
            return Ok(String::new());
        }

        let mut idx = start_idx;
        let mut parts = Vec::new();

        for w in &self.wheres {
            match w {
                Where::Cmp { col, op, val } => {
                    parts.push(format!("{} {} {}", col, op, Self::placeholder(idx)));
                    Self::bind_value(args, val)?;
                    idx += 1;
                }
                Where::IsNull(col) => {
                    parts.push(format!("{} IS NULL", col));
                }
                Where::IsNotNull(col) => {
                    parts.push(format!("{} IS NOT NULL", col));
                }
                Where::In { col, vals } if vals.is_empty() => {
                    // `col IN ()` is invalid on MySQL and PostgreSQL; an empty
                    // list simply matches no rows.
                    parts.push("1 = 0".to_owned());
                }
                Where::In { col, vals } => {
                    let mut placeholders = Vec::with_capacity(vals.len());
                    for v in vals {
                        Self::bind_value(args, v)?;
                        placeholders.push(Self::placeholder(idx));
                        idx += 1;
                    }
                    parts.push(format!("{} IN ({})", col, placeholders.join(", ")));
                }
                Where::Expr(expr) => {
                    parts.push(expr.clone());
                }
            }
        }

        Ok(format!(" WHERE {}", parts.join(" AND ")))
    }

    fn build_tail(&self) -> String {
        let mut tail = String::new();
        if let Some((ref col, ref dir)) = self.order {
            tail.push_str(&format!(" ORDER BY {} {}", col, dir));
        }
        match (self.limit_val, self.offset_val) {
            (Some(limit), Some(offset)) => {
                tail.push_str(&format!(" LIMIT {} OFFSET {}", limit, offset));
            }
            (Some(limit), None) => {
                tail.push_str(&format!(" LIMIT {}", limit));
            }
            (None, Some(offset)) => {
                // SQLite and MySQL reject a bare OFFSET; PostgreSQL accepts it.
                #[cfg(feature = "sqlite")]
                tail.push_str(&format!(" LIMIT -1 OFFSET {}", offset));
                #[cfg(feature = "mysql")]
                tail.push_str(&format!(" LIMIT 18446744073709551615 OFFSET {}", offset));
                #[cfg(feature = "postgres")]
                tail.push_str(&format!(" OFFSET {}", offset));
            }
            (None, None) => {}
        }
        tail
    }

    /// Render the `SELECT` statement this query would run.
    ///
    /// Only for debugging: bound values are not included, and `set`/`upsert`
    /// values are ignored because the rendered statement is always a `SELECT`.
    pub fn debug_select(&self) -> Result<String, SqlxOrmError> {
        let mut args = Arguments::default();
        let where_clause = self.build_where(&mut args, 1)?;
        let tail = self.build_tail();
        Ok(format!(
            "SELECT * FROM {}{}{}",
            self.table, where_clause, tail
        ))
    }

    /// Deprecated alias of [`Query::debug_select`].
    #[deprecated(note = "renamed to `debug_select`")]
    pub fn debug_sql(&self) -> Result<String, SqlxOrmError> {
        self.debug_select()
    }

    /// Insert a row and return its generated primary key.
    ///
    /// On PostgreSQL the primary key column must be named `id`.
    pub async fn insert(self) -> Result<i64, SqlxOrmError> {
        let pool = self.get_pool();
        let mut args = Arguments::default();
        let (sql, _) = self.build_insert_sql(&mut args)?;

        #[cfg(feature = "postgres")]
        {
            use sqlx::Row as _;
            let row = sqlx::query_with(sqlx::AssertSqlSafe(sql.as_str()), args)
                .fetch_one(pool)
                .await
                .map_err(|e| SqlxOrmError::new(e, &sql))?;
            row.try_get::<i64, _>("id")
                .map_err(|e| SqlxOrmError::new(e, &sql))
        }
        #[cfg(not(feature = "postgres"))]
        {
            let result = sqlx::query_with(sqlx::AssertSqlSafe(sql.as_str()), args)
                .execute(pool)
                .await
                .map_err(|e| SqlxOrmError::new(e, &sql))?;
            #[cfg(feature = "sqlite")]
            {
                Ok(result.last_insert_rowid())
            }
            #[cfg(feature = "mysql")]
            {
                Ok(result.last_insert_id() as i64)
            }
        }
    }

    /// Insert a row inside an existing transaction and return its primary key.
    ///
    /// On PostgreSQL the primary key column must be named `id`.
    pub async fn insert_tx(self, tx: &mut Transaction<'_>) -> Result<i64, SqlxOrmError> {
        let mut args = Arguments::default();
        let (sql, _) = self.build_insert_sql(&mut args)?;

        #[cfg(feature = "postgres")]
        {
            use sqlx::Row as _;
            let row = sqlx::query_with(sqlx::AssertSqlSafe(sql.as_str()), args)
                .fetch_one(&mut **tx)
                .await
                .map_err(|e| SqlxOrmError::new(e, &sql))?;
            row.try_get::<i64, _>("id")
                .map_err(|e| SqlxOrmError::new(e, &sql))
        }
        #[cfg(not(feature = "postgres"))]
        {
            let result = sqlx::query_with(sqlx::AssertSqlSafe(sql.as_str()), args)
                .execute(&mut **tx)
                .await
                .map_err(|e| SqlxOrmError::new(e, &sql))?;
            #[cfg(feature = "sqlite")]
            {
                Ok(result.last_insert_rowid())
            }
            #[cfg(feature = "mysql")]
            {
                Ok(result.last_insert_id() as i64)
            }
        }
    }

    /// Insert a row, ignoring unique-key conflicts.
    ///
    /// A primary-key or unique-key conflict is ignored and `0` is returned.
    /// Other constraint errors (NOT NULL, CHECK, ...) still fail on every
    /// backend. On PostgreSQL the primary key column must be named `id`.
    pub async fn insert_ignore(self) -> Result<i64, SqlxOrmError> {
        let mut args = Arguments::default();
        let (sql, _) = self.build_insert_ignore_sql(&mut args)?;

        #[cfg(feature = "postgres")]
        {
            use sqlx::Row as _;
            let row = sqlx::query_with(sqlx::AssertSqlSafe(sql.as_str()), args)
                .fetch_optional(self.get_pool())
                .await
                .map_err(|e| SqlxOrmError::new(e, &sql))?;

            Ok(match row {
                Some(r) => r
                    .try_get::<i64, _>("id")
                    .map_err(|e| SqlxOrmError::new(e, &sql))?,
                None => 0,
            })
        }

        #[cfg(not(feature = "postgres"))]
        {
            #[cfg(feature = "sqlite")]
            {
                let result = sqlx::query_with(sqlx::AssertSqlSafe(sql.as_str()), args)
                    .execute(self.get_pool())
                    .await
                    .map_err(|e| SqlxOrmError::new(e, &sql))?;

                if result.rows_affected() == 0 {
                    return Ok(0);
                }
                Ok(result.last_insert_rowid())
            }

            #[cfg(feature = "mysql")]
            {
                let mut conn = self
                    .get_pool()
                    .acquire()
                    .await
                    .map_err(SqlxOrmError::from)?;
                // `CLIENT_FOUND_ROWS` makes a no-op duplicate report 1 affected
                // row, so reset LAST_INSERT_ID and read it back instead.
                sqlx::query("SELECT LAST_INSERT_ID(0)")
                    .execute(&mut *conn)
                    .await
                    .map_err(|e| SqlxOrmError::new(e, &sql))?;

                let result = sqlx::query_with(sqlx::AssertSqlSafe(sql.as_str()), args)
                    .execute(&mut *conn)
                    .await
                    .map_err(|e| SqlxOrmError::new(e, &sql))?;
                Ok(result.last_insert_id() as i64)
            }
        }
    }

    /// Insert a row inside an existing transaction, ignoring unique-key
    /// conflicts.
    ///
    /// Returns the new primary key, or `0` when the row was ignored.
    pub async fn insert_ignore_tx(self, tx: &mut Transaction<'_>) -> Result<i64, SqlxOrmError> {
        let mut args = Arguments::default();
        let (sql, _) = self.build_insert_ignore_sql(&mut args)?;

        #[cfg(feature = "postgres")]
        {
            use sqlx::Row as _;
            let row = sqlx::query_with(sqlx::AssertSqlSafe(sql.as_str()), args)
                .fetch_optional(&mut **tx)
                .await
                .map_err(|e| SqlxOrmError::new(e, &sql))?;

            Ok(match row {
                Some(r) => r
                    .try_get::<i64, _>("id")
                    .map_err(|e| SqlxOrmError::new(e, &sql))?,
                None => 0,
            })
        }

        #[cfg(not(feature = "postgres"))]
        {
            #[cfg(feature = "sqlite")]
            {
                let result = sqlx::query_with(sqlx::AssertSqlSafe(sql.as_str()), args)
                    .execute(&mut **tx)
                    .await
                    .map_err(|e| SqlxOrmError::new(e, &sql))?;

                if result.rows_affected() == 0 {
                    return Ok(0);
                }
                Ok(result.last_insert_rowid())
            }

            #[cfg(feature = "mysql")]
            {
                sqlx::query("SELECT LAST_INSERT_ID(0)")
                    .execute(&mut **tx)
                    .await
                    .map_err(|e| SqlxOrmError::new(e, &sql))?;

                let result = sqlx::query_with(sqlx::AssertSqlSafe(sql.as_str()), args)
                    .execute(&mut **tx)
                    .await
                    .map_err(|e| SqlxOrmError::new(e, &sql))?;
                Ok(result.last_insert_id() as i64)
            }
        }
    }

    /// Update matching rows and return the number of matched rows.
    ///
    /// sqlx's MySQL driver enables `CLIENT_FOUND_ROWS`, so a row whose values
    /// did not change still counts as matched on all backends.
    ///
    /// Without filters, **every** row in the table is updated.
    pub async fn update(mut self) -> Result<u64, SqlxOrmError> {
        if self.auto_updated_at {
            let has_updated_at = self.sets.iter().any(|(c, _)| c == "updated_at");
            if !has_updated_at {
                self.sets.push((
                    "updated_at".to_owned(),
                    SetValue::Bind(Value::DateTimeUtc(Utc::now())),
                ));
            }
        }

        let pool = self.get_pool();
        let mut args = Arguments::default();
        let sql = self.build_update_sql(&mut args)?;
        let result = sqlx::query_with(sqlx::AssertSqlSafe(sql.as_str()), args)
            .execute(pool)
            .await
            .map_err(|e| SqlxOrmError::new(e, &sql))?;
        Ok(result.rows_affected())
    }

    /// Update matching rows inside an existing transaction.
    pub async fn update_tx(mut self, tx: &mut Transaction<'_>) -> Result<u64, SqlxOrmError> {
        if self.auto_updated_at {
            let has_updated_at = self.sets.iter().any(|(c, _)| c == "updated_at");
            if !has_updated_at {
                self.sets.push((
                    "updated_at".to_owned(),
                    SetValue::Bind(Value::DateTimeUtc(Utc::now())),
                ));
            }
        }

        let mut args = Arguments::default();
        let sql = self.build_update_sql(&mut args)?;
        let result = sqlx::query_with(sqlx::AssertSqlSafe(sql.as_str()), args)
            .execute(&mut **tx)
            .await
            .map_err(|e| SqlxOrmError::new(e, &sql))?;
        Ok(result.rows_affected())
    }

    fn build_update_sql(&self, args: &mut Arguments) -> Result<String, SqlxOrmError> {
        if self.sets.is_empty() {
            return Err(builder_error("update requires at least one set()"));
        }

        let mut idx = 1;

        let mut set_clause = Vec::with_capacity(self.sets.len());
        for (col, sv) in &self.sets {
            match sv {
                SetValue::Bind(val) => {
                    Self::bind_value(args, val)?;
                    let ph = Self::placeholder(idx);
                    idx += 1;
                    set_clause.push(format!("{} = {}", col, ph));
                }
                SetValue::Expr(expr) => {
                    set_clause.push(format!("{} = {}", col, expr));
                }
            }
        }

        let where_clause = self.build_where(args, idx)?;

        Ok(format!(
            "UPDATE {} SET {}{}",
            self.table,
            set_clause.join(", "),
            where_clause
        ))
    }

    /// Delete matching rows and return the number of affected rows.
    ///
    /// Without filters, **every** row in the table is deleted.
    pub async fn delete(self) -> Result<u64, SqlxOrmError> {
        let pool = self.get_pool();
        let mut args = Arguments::default();
        let where_clause = self.build_where(&mut args, 1)?;
        let sql = format!("DELETE FROM {}{}", self.table, where_clause);
        let result = sqlx::query_with(sqlx::AssertSqlSafe(sql.as_str()), args)
            .execute(pool)
            .await
            .map_err(|e| SqlxOrmError::new(e, &sql))?;
        Ok(result.rows_affected())
    }

    /// Delete matching rows inside an existing transaction.
    pub async fn delete_tx(self, tx: &mut Transaction<'_>) -> Result<u64, SqlxOrmError> {
        let mut args = Arguments::default();
        let where_clause = self.build_where(&mut args, 1)?;
        let sql = format!("DELETE FROM {}{}", self.table, where_clause);
        let result = sqlx::query_with(sqlx::AssertSqlSafe(sql.as_str()), args)
            .execute(&mut **tx)
            .await
            .map_err(|e| SqlxOrmError::new(e, &sql))?;
        Ok(result.rows_affected())
    }

    /// Count matching rows.
    pub async fn count(self) -> Result<i64, SqlxOrmError> {
        let pool = self.get_pool();
        let mut args = Arguments::default();
        let where_clause = self.build_where(&mut args, 1)?;
        let sql = format!("SELECT COUNT(*) as cnt FROM {}{}", self.table, where_clause);
        let row = sqlx::query_with(sqlx::AssertSqlSafe(sql.as_str()), args)
            .fetch_one(pool)
            .await
            .map_err(|e| SqlxOrmError::new(e, &sql))?;
        use sqlx::Row as _;
        row.try_get::<i64, _>("cnt")
            .map_err(|e| SqlxOrmError::new(e, &sql))
    }

    /// Count matching rows inside an existing transaction.
    pub async fn count_tx(self, tx: &mut Transaction<'_>) -> Result<i64, SqlxOrmError> {
        let mut args = Arguments::default();
        let where_clause = self.build_where(&mut args, 1)?;
        let sql = format!("SELECT COUNT(*) as cnt FROM {}{}", self.table, where_clause);
        let row = sqlx::query_with(sqlx::AssertSqlSafe(sql.as_str()), args)
            .fetch_one(&mut **tx)
            .await
            .map_err(|e| SqlxOrmError::new(e, &sql))?;
        use sqlx::Row as _;
        row.try_get::<i64, _>("cnt")
            .map_err(|e| SqlxOrmError::new(e, &sql))
    }

    /// Fetch all matching rows.
    ///
    /// `T` is usually a struct that derives [`sqlx::FromRow`].
    pub async fn fetch_all<T>(self) -> Result<Vec<T>, SqlxOrmError>
    where
        T: for<'r> sqlx::FromRow<'r, Row> + Send + Unpin,
    {
        let pool = self.get_pool();
        let mut args = Arguments::default();
        let where_clause = self.build_where(&mut args, 1)?;
        let tail = self.build_tail();
        let sql = format!("SELECT * FROM {}{}{}", self.table, where_clause, tail);
        sqlx::query_as_with::<_, T, _>(sqlx::AssertSqlSafe(sql.as_str()), args)
            .fetch_all(pool)
            .await
            .map_err(|e| SqlxOrmError::new(e, &sql))
    }

    /// Fetch all matching rows inside an existing transaction.
    pub async fn fetch_all_tx<T>(self, tx: &mut Transaction<'_>) -> Result<Vec<T>, SqlxOrmError>
    where
        T: for<'r> sqlx::FromRow<'r, Row> + Send + Unpin,
    {
        let mut args = Arguments::default();
        let where_clause = self.build_where(&mut args, 1)?;
        let tail = self.build_tail();
        let sql = format!("SELECT * FROM {}{}{}", self.table, where_clause, tail);
        sqlx::query_as_with::<_, T, _>(sqlx::AssertSqlSafe(sql.as_str()), args)
            .fetch_all(&mut **tx)
            .await
            .map_err(|e| SqlxOrmError::new(e, &sql))
    }

    /// Fetch the first matching row, or `None` if nothing matches.
    ///
    /// sqlx's `fetch_one` returns [`sqlx::Error::RowNotFound`] when the query
    /// matches nothing; this method returns `None` instead, so a missing row is
    /// not an error.
    ///
    /// `LIMIT 1` is added automatically unless [`Query::limit`] was called.
    pub async fn fetch_one<T>(mut self) -> Result<Option<T>, SqlxOrmError>
    where
        T: for<'r> sqlx::FromRow<'r, Row> + Send + Unpin,
    {
        if self.limit_val.is_none() {
            self.limit_val = Some(1);
        }

        let pool = self.get_pool();
        let mut args = Arguments::default();
        let where_clause = self.build_where(&mut args, 1)?;
        let tail = self.build_tail();
        let sql = format!("SELECT * FROM {}{}{}", self.table, where_clause, tail);
        sqlx::query_as_with::<_, T, _>(sqlx::AssertSqlSafe(sql.as_str()), args)
            .fetch_optional(pool)
            .await
            .map_err(|e| SqlxOrmError::new(e, &sql))
    }

    /// Fetch the first matching row inside an existing transaction.
    pub async fn fetch_one_tx<T>(
        mut self,
        tx: &mut Transaction<'_>,
    ) -> Result<Option<T>, SqlxOrmError>
    where
        T: for<'r> sqlx::FromRow<'r, Row> + Send + Unpin,
    {
        if self.limit_val.is_none() {
            self.limit_val = Some(1);
        }

        let mut args = Arguments::default();
        let where_clause = self.build_where(&mut args, 1)?;
        let tail = self.build_tail();
        let sql = format!("SELECT * FROM {}{}{}", self.table, where_clause, tail);
        sqlx::query_as_with::<_, T, _>(sqlx::AssertSqlSafe(sql.as_str()), args)
            .fetch_optional(&mut **tx)
            .await
            .map_err(|e| SqlxOrmError::new(e, &sql))
    }

    /// Insert a row, or update it on a conflict of `conflict_cols`; returns
    /// the row id.
    ///
    /// `conflict_cols` is only used by SQLite and PostgreSQL; MySQL reacts to
    /// any unique key (`ON DUPLICATE KEY UPDATE`). The primary key column is
    /// assumed to be named `id`.
    pub async fn upsert(self, conflict_cols: &[&str]) -> Result<i64, SqlxOrmError> {
        let mut args = Arguments::default();
        let sql = self.build_upsert_sql(&mut args, conflict_cols)?;

        #[cfg(any(feature = "postgres", feature = "sqlite"))]
        {
            use sqlx::Row as _;
            let row = sqlx::query_with(sqlx::AssertSqlSafe(sql.as_str()), args)
                .fetch_one(self.get_pool())
                .await
                .map_err(|e| SqlxOrmError::new(e, &sql))?;
            row.try_get::<i64, _>("id")
                .map_err(|e| SqlxOrmError::new(e, &sql))
        }
        #[cfg(feature = "mysql")]
        {
            let result = sqlx::query_with(sqlx::AssertSqlSafe(sql.as_str()), args)
                .execute(self.get_pool())
                .await
                .map_err(|e| SqlxOrmError::new(e, &sql))?;
            Ok(result.last_insert_id() as i64)
        }
    }

    /// Insert a row in an existing transaction, or update it on a conflict of
    /// `conflict_cols`; returns the row id.
    pub async fn upsert_tx(
        self,
        tx: &mut Transaction<'_>,
        conflict_cols: &[&str],
    ) -> Result<i64, SqlxOrmError> {
        let mut args = Arguments::default();
        let sql = self.build_upsert_sql(&mut args, conflict_cols)?;

        #[cfg(any(feature = "postgres", feature = "sqlite"))]
        {
            use sqlx::Row as _;
            let row = sqlx::query_with(sqlx::AssertSqlSafe(sql.as_str()), args)
                .fetch_one(&mut **tx)
                .await
                .map_err(|e| SqlxOrmError::new(e, &sql))?;
            row.try_get::<i64, _>("id")
                .map_err(|e| SqlxOrmError::new(e, &sql))
        }
        #[cfg(feature = "mysql")]
        {
            let result = sqlx::query_with(sqlx::AssertSqlSafe(sql.as_str()), args)
                .execute(&mut **tx)
                .await
                .map_err(|e| SqlxOrmError::new(e, &sql))?;
            Ok(result.last_insert_id() as i64)
        }
    }

    fn build_upsert_sql(
        &self,
        args: &mut Arguments,
        conflict_cols: &[&str],
    ) -> Result<String, SqlxOrmError> {
        if self.sets.is_empty() {
            return Err(builder_error("upsert requires at least one set()"));
        }
        #[cfg(feature = "mysql")]
        let _ = conflict_cols;

        let mut cols = Vec::new();
        let mut placeholders = Vec::new();
        let mut idx = 1;

        for (col, sv) in &self.sets {
            match sv {
                SetValue::Bind(val) => {
                    cols.push(col.as_str());
                    Self::bind_value(args, val)?;
                    placeholders.push(Self::placeholder(idx));
                    idx += 1;
                }
                SetValue::Expr(expr) => {
                    cols.push(col.as_str());
                    placeholders.push(expr.clone());
                }
            }
        }

        #[cfg(not(feature = "mysql"))]
        {
            let update_clause: Vec<String> = self
                .sets
                .iter()
                .filter(|(col, _)| !conflict_cols.contains(&col.as_str()))
                .map(|(col, _)| {
                    #[cfg(feature = "postgres")]
                    {
                        format!("{} = EXCLUDED.{}", col, col)
                    }
                    #[cfg(feature = "sqlite")]
                    {
                        format!("{} = excluded.{}", col, col)
                    }
                })
                .collect();

            if update_clause.is_empty() {
                return Err(builder_error(
                    "upsert needs at least one column outside `conflict_cols`; \
                     use insert_ignore() to skip existing rows",
                ));
            }

            Ok(format!(
                "INSERT INTO {} ({}) VALUES ({}) ON CONFLICT ({}) \
                 DO UPDATE SET {} RETURNING id",
                self.table,
                cols.join(", "),
                placeholders.join(", "),
                conflict_cols.join(", "),
                update_clause.join(", ")
            ))
        }

        #[cfg(feature = "mysql")]
        {
            let mut assignments: Vec<String> = self
                .sets
                .iter()
                .filter(|(col, _)| col.as_str() != "id")
                .map(|(col, _)| format!("{} = VALUES({})", col, col))
                .collect();
            // `LAST_INSERT_ID(id)` makes the update path return the existing id.
            assignments.push("id = LAST_INSERT_ID(id)".to_owned());

            Ok(format!(
                "INSERT INTO {} ({}) VALUES ({}) ON DUPLICATE KEY UPDATE {}",
                self.table,
                cols.join(", "),
                placeholders.join(", "),
                assignments.join(", ")
            ))
        }

        #[cfg(not(any(feature = "postgres", feature = "sqlite", feature = "mysql")))]
        Err(builder_error("no database backend enabled"))
    }

    fn build_insert_sql(&self, args: &mut Arguments) -> Result<(String, usize), SqlxOrmError> {
        self.build_insert_sql_with_ignore(args, false)
    }

    fn build_insert_ignore_sql(
        &self,
        args: &mut Arguments,
    ) -> Result<(String, usize), SqlxOrmError> {
        self.build_insert_sql_with_ignore(args, true)
    }

    fn build_insert_sql_with_ignore(
        &self,
        args: &mut Arguments,
        ignore: bool,
    ) -> Result<(String, usize), SqlxOrmError> {
        if self.sets.is_empty() {
            return Err(builder_error("insert requires at least one set()"));
        }

        let mut cols = Vec::new();
        let mut placeholders = Vec::new();
        let mut idx = 1;

        for (col, sv) in &self.sets {
            match sv {
                SetValue::Bind(val) => {
                    cols.push(col.as_str());
                    Self::bind_value(args, val)?;
                    placeholders.push(Self::placeholder(idx));
                    idx += 1;
                }
                SetValue::Expr(expr) => {
                    cols.push(col.as_str());
                    placeholders.push(expr.clone());
                }
            }
        }

        #[cfg(feature = "postgres")]
        let sql = if ignore {
            format!(
                "INSERT INTO {} ({}) VALUES ({}) ON CONFLICT DO NOTHING RETURNING id",
                self.table,
                cols.join(", "),
                placeholders.join(", ")
            )
        } else {
            format!(
                "INSERT INTO {} ({}) VALUES ({}) RETURNING id",
                self.table,
                cols.join(", "),
                placeholders.join(", ")
            )
        };

        #[cfg(feature = "sqlite")]
        let sql = if ignore {
            format!(
                "INSERT INTO {} ({}) VALUES ({}) ON CONFLICT DO NOTHING",
                self.table,
                cols.join(", "),
                placeholders.join(", ")
            )
        } else {
            format!(
                "INSERT INTO {} ({}) VALUES ({})",
                self.table,
                cols.join(", "),
                placeholders.join(", ")
            )
        };

        #[cfg(feature = "mysql")]
        let sql = if ignore {
            // `ON DUPLICATE KEY UPDATE col = col` ignores unique-key conflicts
            // only, matching PostgreSQL and SQLite. `INSERT IGNORE` would also
            // swallow NOT NULL / CHECK errors and silently truncate values.
            format!(
                "INSERT INTO {} ({}) VALUES ({}) ON DUPLICATE KEY UPDATE {} = {}",
                self.table,
                cols.join(", "),
                placeholders.join(", "),
                cols[0],
                cols[0]
            )
        } else {
            format!(
                "INSERT INTO {} ({}) VALUES ({})",
                self.table,
                cols.join(", "),
                placeholders.join(", ")
            )
        };

        Ok((sql, idx))
    }
}
