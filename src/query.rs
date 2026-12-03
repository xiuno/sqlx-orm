// src/query.rs
use crate::db_types::{Arguments, Pool, Row, Transaction};
use crate::error::SqlxOrmError;
use crate::types::{IntoValue, SetValue, Value, Where};
use chrono::Utc;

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

    pub(crate) fn with_pool(mut self, pool: Pool) -> Self {
        self.pool = Some(pool);
        self
    }

    fn get_pool(&self) -> &Pool {
        self.pool
            .as_ref()
            .expect("Pool not set. Use db() or db_with() instead of db_tx()")
    }

    // ... 其他 builder 方法保持不变 ...
    pub fn set(mut self, col: &str, val: impl IntoValue) -> Self {
        self.sets
            .push((col.to_owned(), SetValue::Bind(val.into_value())));
        self
    }

    pub fn set_expr(mut self, col: &str, expr: &str) -> Self {
        self.sets
            .push((col.to_owned(), SetValue::Expr(expr.to_owned())));
        self
    }

    pub fn filter(self, col: &str, val: impl IntoValue) -> Self {
        self.filter_op(col, "=", val)
    }

    pub fn filter_op(mut self, col: &str, op: &'static str, val: impl IntoValue) -> Self {
        self.wheres.push(Where::Cmp {
            col: col.to_owned(),
            op,
            val: val.into_value(),
        });
        self
    }

    pub fn filter_in(mut self, col: &str, vals: Vec<impl IntoValue>) -> Self {
        let vals: Vec<Value> = vals.into_iter().map(|v| v.into_value()).collect();
        self.wheres.push(Where::In {
            col: col.to_owned(),
            vals,
        });
        self
    }

    pub fn filter_null(mut self, col: &str) -> Self {
        self.wheres.push(Where::IsNull(col.to_owned()));
        self
    }

    pub fn filter_not_null(mut self, col: &str) -> Self {
        self.wheres.push(Where::IsNotNull(col.to_owned()));
        self
    }

    pub fn filter_expr(mut self, expr: &str) -> Self {
        self.wheres.push(Where::Expr(expr.to_owned()));
        self
    }

    pub fn order_by(mut self, col: &str, dir: &str) -> Self {
        self.order = Some((col.to_owned(), dir.to_uppercase()));
        self
    }

    pub fn offset(mut self, n: i64) -> Self {
        self.offset_val = Some(n);
        self
    }

    pub fn limit(mut self, n: i64) -> Self {
        self.limit_val = Some(n);
        self
    }

    pub fn auto_updated_at(mut self) -> Self {
        self.auto_updated_at = true;
        self
    }

    fn bind_value(args: &mut Arguments, val: &Value) -> Result<(), SqlxOrmError> {
        use sqlx::Arguments;
        let result = match val {
            Value::Null => args.add(Option::<String>::None),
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
        if let Some(n) = self.limit_val {
            tail.push_str(&format!(" LIMIT {}", n));
        }
        if let Some(n) = self.offset_val {
            tail.push_str(&format!(" OFFSET {}", n));
        }
        tail
    }

    pub fn debug_sql(&self) -> Result<String, SqlxOrmError> {
        let mut args = Arguments::default();
        let where_clause = self.build_where(&mut args, 1)?;
        let tail = self.build_tail();
        Ok(format!(
            "SELECT * FROM {}{}{}",
            self.table, where_clause, tail
        ))
    }

    // Pool 版本的方法
    pub async fn insert(self) -> Result<i64, SqlxOrmError> {
        let pool = self.get_pool();
        let mut args = Arguments::default();
        let (sql, _) = self.build_insert_sql(&mut args)?;

        #[cfg(feature = "postgres")]
        {
            use sqlx::Row as _;
            let row = sqlx::query_with(&sql, args)
                .fetch_one(pool)
                .await
                .map_err(|e| SqlxOrmError::new(e, &sql))?;
            row.try_get::<i64, _>("id")
                .map_err(|e| SqlxOrmError::new(e, &sql))
        }
        #[cfg(not(feature = "postgres"))]
        {
            let result = sqlx::query_with(&sql, args)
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

    // Transaction
    pub async fn insert_tx(self, tx: &mut Transaction<'_>) -> Result<i64, SqlxOrmError> {
        let mut args = Arguments::default();
        let (sql, _) = self.build_insert_sql(&mut args)?;

        #[cfg(feature = "postgres")]
        {
            use sqlx::Row as _;
            let row = sqlx::query_with(&sql, args)
                .fetch_one(&mut **tx)
                .await
                .map_err(|e| SqlxOrmError::new(e, &sql))?;
            row.try_get::<i64, _>("id")
                .map_err(|e| SqlxOrmError::new(e, &sql))
        }
        #[cfg(not(feature = "postgres"))]
        {
            let result = sqlx::query_with(&sql, args)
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

    pub async fn insert_ignore(self) -> Result<i64, SqlxOrmError> {
        let pool = self.get_pool();
        let mut args = Arguments::default();
        let (sql, _) = self.build_insert_ignore_sql(&mut args)?;

        #[cfg(feature = "postgres")]
        {
            use sqlx::Row as _;
            let row = sqlx::query_with(&sql, args)
                .fetch_optional(pool)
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
            let result = sqlx::query_with(&sql, args)
                .execute(pool)
                .await
                .map_err(|e| SqlxOrmError::new(e, &sql))?;

            if result.rows_affected() == 0 {
                return Ok(0);
            }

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

    pub async fn insert_ignore_tx(self, tx: &mut Transaction<'_>) -> Result<i64, SqlxOrmError> {
        let mut args = Arguments::default();
        let (sql, _) = self.build_insert_ignore_sql(&mut args)?;

        #[cfg(feature = "postgres")]
        {
            use sqlx::Row as _;
            let row = sqlx::query_with(&sql, args)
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
            let result = sqlx::query_with(&sql, args)
                .execute(&mut **tx)
                .await
                .map_err(|e| SqlxOrmError::new(e, &sql))?;

            if result.rows_affected() == 0 {
                return Ok(0);
            }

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
        let result = sqlx::query_with(&sql, args)
            .execute(pool)
            .await
            .map_err(|e| SqlxOrmError::new(e, &sql))?;
        Ok(result.rows_affected())
    }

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
        let result = sqlx::query_with(&sql, args)
            .execute(&mut **tx)
            .await
            .map_err(|e| SqlxOrmError::new(e, &sql))?;
        Ok(result.rows_affected())
    }

    fn build_update_sql(&self, args: &mut Arguments) -> Result<String, SqlxOrmError> {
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

    pub async fn delete(self) -> Result<u64, SqlxOrmError> {
        let pool = self.get_pool();
        let mut args = Arguments::default();
        let where_clause = self.build_where(&mut args, 1)?;
        let sql = format!("DELETE FROM {}{}", self.table, where_clause);
        let result = sqlx::query_with(&sql, args)
            .execute(pool)
            .await
            .map_err(|e| SqlxOrmError::new(e, &sql))?;
        Ok(result.rows_affected())
    }

    pub async fn delete_tx(self, tx: &mut Transaction<'_>) -> Result<u64, SqlxOrmError> {
        let mut args = Arguments::default();
        let where_clause = self.build_where(&mut args, 1)?;
        let sql = format!("DELETE FROM {}{}", self.table, where_clause);
        let result = sqlx::query_with(&sql, args)
            .execute(&mut **tx)
            .await
            .map_err(|e| SqlxOrmError::new(e, &sql))?;
        Ok(result.rows_affected())
    }

    pub async fn count(self) -> Result<i64, SqlxOrmError> {
        let pool = self.get_pool();
        let mut args = Arguments::default();
        let where_clause = self.build_where(&mut args, 1)?;
        let sql = format!("SELECT COUNT(*) as cnt FROM {}{}", self.table, where_clause);
        let row = sqlx::query_with(&sql, args)
            .fetch_one(pool)
            .await
            .map_err(|e| SqlxOrmError::new(e, &sql))?;
        use sqlx::Row as _;
        row.try_get::<i64, _>("cnt")
            .map_err(|e| SqlxOrmError::new(e, &sql))
    }

    pub async fn count_tx(self, tx: &mut Transaction<'_>) -> Result<i64, SqlxOrmError> {
        let mut args = Arguments::default();
        let where_clause = self.build_where(&mut args, 1)?;
        let sql = format!("SELECT COUNT(*) as cnt FROM {}{}", self.table, where_clause);
        let row = sqlx::query_with(&sql, args)
            .fetch_one(&mut **tx)
            .await
            .map_err(|e| SqlxOrmError::new(e, &sql))?;
        use sqlx::Row as _;
        row.try_get::<i64, _>("cnt")
            .map_err(|e| SqlxOrmError::new(e, &sql))
    }

    pub async fn fetch_all<T>(self) -> Result<Vec<T>, SqlxOrmError>
    where
        T: for<'r> sqlx::FromRow<'r, Row> + Send + Unpin,
    {
        let pool = self.get_pool();
        let mut args = Arguments::default();
        let where_clause = self.build_where(&mut args, 1)?;
        let tail = self.build_tail();
        let sql = format!("SELECT * FROM {}{}{}", self.table, where_clause, tail);
        sqlx::query_as_with::<_, T, _>(&sql, args)
            .fetch_all(pool)
            .await
            .map_err(|e| SqlxOrmError::new(e, &sql))
    }

    pub async fn fetch_all_tx<T>(self, tx: &mut Transaction<'_>) -> Result<Vec<T>, SqlxOrmError>
    where
        T: for<'r> sqlx::FromRow<'r, Row> + Send + Unpin,
    {
        let mut args = Arguments::default();
        let where_clause = self.build_where(&mut args, 1)?;
        let tail = self.build_tail();
        let sql = format!("SELECT * FROM {}{}{}", self.table, where_clause, tail);
        sqlx::query_as_with::<_, T, _>(&sql, args)
            .fetch_all(&mut **tx)
            .await
            .map_err(|e| SqlxOrmError::new(e, &sql))
    }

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
        sqlx::query_as_with::<_, T, _>(&sql, args)
            .fetch_optional(pool)
            .await
            .map_err(|e| SqlxOrmError::new(e, &sql))
    }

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
        sqlx::query_as_with::<_, T, _>(&sql, args)
            .fetch_optional(&mut **tx)
            .await
            .map_err(|e| SqlxOrmError::new(e, &sql))
    }

    pub async fn upsert(self, conflict_cols: &[&str]) -> Result<u64, SqlxOrmError> {
        let pool = self.get_pool();
        let mut args = Arguments::default();
        let sql = self.build_upsert_sql(&mut args, conflict_cols)?;
        let result = sqlx::query_with(&sql, args)
            .execute(pool)
            .await
            .map_err(|e| SqlxOrmError::new(e, &sql))?;

        Ok(result.rows_affected())
    }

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
            let row = sqlx::query_with(&sql, args)
                .fetch_one(&mut **tx)
                .await
                .map_err(|e| SqlxOrmError::new(e, &sql))?;
            row.try_get::<i64, _>("id")
                .map_err(|e| SqlxOrmError::new(e, &sql))
        }
        #[cfg(feature = "mysql")]
        {
            let result = sqlx::query_with(&sql, args)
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

        let update_clause: Vec<String> = self
            .sets
            .iter()
            .filter(|(col, _)| !conflict_cols.contains(&col.as_str()))
            .map(|(col, _)| {
                #[cfg(feature = "postgres")]
                {
                    format!("{} = EXCLUDED.{}", col, col)
                }
                #[cfg(feature = "mysql")]
                {
                    format!("{} = VALUES({})", col, col)
                }
                #[cfg(feature = "sqlite")]
                {
                    format!("{} = excluded.{}", col, col)
                }
            })
            .collect();

        #[cfg(feature = "postgres")]
        let sql = format!(
            "INSERT INTO {} ({}) VALUES ({}) ON CONFLICT ({}) DO UPDATE SET {}",
            self.table,
            cols.join(", "),
            placeholders.join(", "),
            conflict_cols.join(", "),
            update_clause.join(", ")
        );
        #[cfg(feature = "sqlite")]
        let sql = format!(
            "INSERT INTO {} ({}) VALUES ({}) ON CONFLICT ({}) DO UPDATE SET {}",
            self.table,
            cols.join(", "),
            placeholders.join(", "),
            conflict_cols.join(", "),
            update_clause.join(", ")
        );
        // MySQL 保持不变
        #[cfg(feature = "mysql")]
        let sql = format!(
            "INSERT INTO {} ({}) VALUES ({}) ON DUPLICATE KEY UPDATE {}",
            self.table,
            cols.join(", "),
            placeholders.join(", "),
            update_clause.join(", ")
        );
        Ok(sql)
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

        #[cfg(not(feature = "postgres"))]
        let sql = {
            #[cfg(feature = "sqlite")]
            let prefix = if ignore {
                "INSERT OR IGNORE INTO"
            } else {
                "INSERT INTO"
            };

            #[cfg(feature = "mysql")]
            let prefix = if ignore {
                "INSERT IGNORE INTO"
            } else {
                "INSERT INTO"
            };

            format!(
                "{} {} ({}) VALUES ({})",
                prefix,
                self.table,
                cols.join(", "),
                placeholders.join(", ")
            )
        };

        Ok((sql, idx))
    }
}
