// src/error.rs
use std::fmt;

const SQL_PREVIEW_CHARS: usize = 500;

/// Error returned by every fallible `sqlx-orm` operation.
///
/// It wraps the underlying [`sqlx::Error`] and keeps a preview of the SQL that
/// failed, so the message points at the statement as well as the database
/// error. Use [`SqlxOrmError::source`](std::error::Error::source) or the public
/// [`source`](SqlxOrmError::source) field when you need the original error.
#[derive(Debug)]
pub struct SqlxOrmError {
    /// The SQL statement that failed, truncated to a short preview.
    pub sql: String,
    /// The underlying sqlx error.
    pub source: sqlx::Error,
}

impl SqlxOrmError {
    pub fn new(source: sqlx::Error, sql: impl Into<String>) -> Self {
        Self {
            sql: truncate_sql(sql.into()),
            source,
        }
    }

    /// The database-level error kind, when the failure came from the database.
    ///
    /// This is a thin passthrough to [`sqlx::error::ErrorKind`]; it does not
    /// assign a log level or replace the underlying `sqlx::Error`.
    pub fn kind(&self) -> Option<sqlx::error::ErrorKind> {
        match &self.source {
            sqlx::Error::Database(db) => Some(db.kind()),
            _ => None,
        }
    }
}

fn truncate_sql(sql: String) -> String {
    if sql.chars().count() <= SQL_PREVIEW_CHARS {
        return sql;
    }
    let mut out: String = sql.chars().take(SQL_PREVIEW_CHARS).collect();
    out.push_str("\n  … (SQL was cut off)");
    out
}

impl fmt::Display for SqlxOrmError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.sql.is_empty() {
            write!(f, "{}", self.source)
        } else {
            write!(f, "{}\n  SQL: {}", self.source, self.sql)
        }
    }
}

impl std::error::Error for SqlxOrmError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.source)
    }
}

impl From<sqlx::Error> for SqlxOrmError {
    fn from(err: sqlx::Error) -> Self {
        Self {
            sql: String::new(),
            source: err,
        }
    }
}
