//! Shared test infrastructure: one place that knows how to build a pool.
//!
//! Schemas stay in the individual test files, because the DDL differs per backend.

use sqlx_orm as orm;
use std::time::Duration;

/// Connection string for the backend selected by the crate features.
///
/// SQLite always uses a private in-memory database so tests stay isolated;
/// MySQL/PostgreSQL read `DATABASE_URL`, falling back to a local server.
fn database_url() -> String {
    #[cfg(feature = "sqlite")]
    {
        "sqlite::memory:".to_string()
    }

    #[cfg(all(feature = "mysql", not(feature = "sqlite")))]
    {
        std::env::var("DATABASE_URL")
            .unwrap_or_else(|_| "mysql://root:pass@localhost:3306/test_sqlx_orm".to_string())
    }

    #[cfg(all(feature = "postgres", not(any(feature = "sqlite", feature = "mysql"))))]
    {
        std::env::var("DATABASE_URL").unwrap_or_else(|_| {
            "postgres://postgres:password@localhost:5432/sqlx_orm_test".to_string()
        })
    }
}

/// The only place tests build a pool.
///
/// Mirrors production, which also configures `PoolOptions` before handing the
/// pool to the ORM. Callers only ever see `orm::Pool`.
pub async fn pool() -> orm::Pool {
    let url = database_url();

    orm::PoolOptions::new()
        .max_connections(5)
        .acquire_timeout(Duration::from_secs(15))
        .connect(&url)
        .await
        .unwrap_or_else(|e| panic!("failed to connect to {url}: {e}"))
}

/// Build a pool and apply the given statements one by one.
///
/// Statements are passed separately because MySQL/PostgreSQL do not accept
/// multiple commands in a single prepared statement.
pub async fn pool_with(schema: &[&str]) -> orm::Pool {
    let pool = pool().await;

    for sql in schema {
        orm::pool(&pool)
            .execute(sql)
            .await
            .unwrap_or_else(|e| panic!("failed to apply schema: {e}\n{sql}"));
    }

    pool
}

/// Empty a table between tests that share one server (MySQL/PostgreSQL).
///
/// SQLite tests do not need this: every `sqlite::memory:` pool is a new database.
#[cfg(any(feature = "mysql", feature = "postgres"))]
pub async fn truncate(pool: &orm::Pool, table: &str) {
    #[cfg(feature = "mysql")]
    let sql = format!("TRUNCATE TABLE {table}");

    #[cfg(feature = "postgres")]
    let sql = format!("TRUNCATE TABLE {table} RESTART IDENTITY CASCADE");

    orm::pool(pool)
        .execute(&sql)
        .await
        .unwrap_or_else(|e| panic!("failed to truncate {table}: {e}"));
}
