// src/db_types.rs
#[cfg(feature = "sqlite")]
pub type Pool = sqlx::SqlitePool;
#[cfg(feature = "sqlite")]
pub type PoolOptions = sqlx::pool::PoolOptions<sqlx::Sqlite>;
#[cfg(feature = "sqlite")]
pub type ConnectOptions = sqlx::sqlite::SqliteConnectOptions;
#[cfg(feature = "sqlite")]
pub type Row = sqlx::sqlite::SqliteRow;
#[cfg(feature = "sqlite")]
pub type Arguments = sqlx::sqlite::SqliteArguments<'static>;
#[cfg(feature = "sqlite")]
pub type Transaction<'a> = sqlx::Transaction<'a, sqlx::Sqlite>;

#[cfg(all(feature = "mysql", not(feature = "sqlite")))]
pub type Pool = sqlx::MySqlPool;
#[cfg(all(feature = "mysql", not(feature = "sqlite")))]
pub type PoolOptions = sqlx::pool::PoolOptions<sqlx::MySql>;
#[cfg(all(feature = "mysql", not(feature = "sqlite")))]
pub type ConnectOptions = sqlx::mysql::MySqlConnectOptions;
#[cfg(all(feature = "mysql", not(feature = "sqlite")))]
pub type Row = sqlx::mysql::MySqlRow;
#[cfg(all(feature = "mysql", not(feature = "sqlite")))]
pub type Arguments = sqlx::mysql::MySqlArguments;
#[cfg(all(feature = "mysql", not(feature = "sqlite")))]
pub type Transaction<'a> = sqlx::Transaction<'a, sqlx::MySql>;

#[cfg(all(feature = "postgres", not(any(feature = "sqlite", feature = "mysql"))))]
pub type Pool = sqlx::PgPool;
#[cfg(all(feature = "postgres", not(any(feature = "sqlite", feature = "mysql"))))]
pub type PoolOptions = sqlx::pool::PoolOptions<sqlx::Postgres>;
#[cfg(all(feature = "postgres", not(any(feature = "sqlite", feature = "mysql"))))]
pub type ConnectOptions = sqlx::postgres::PgConnectOptions;
#[cfg(all(feature = "postgres", not(any(feature = "sqlite", feature = "mysql"))))]
pub type Row = sqlx::postgres::PgRow;
#[cfg(all(feature = "postgres", not(any(feature = "sqlite", feature = "mysql"))))]
pub type Arguments = sqlx::postgres::PgArguments;
#[cfg(all(feature = "postgres", not(any(feature = "sqlite", feature = "mysql"))))]
pub type Transaction<'a> = sqlx::Transaction<'a, sqlx::Postgres>;
