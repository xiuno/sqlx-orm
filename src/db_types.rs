// src/db_types.rs
/// The pool type of the enabled backend.
#[cfg(feature = "sqlite")]
pub type Pool = sqlx::SqlitePool;
/// The pool builder of the enabled backend.
#[cfg(feature = "sqlite")]
pub type PoolOptions = sqlx::pool::PoolOptions<sqlx::Sqlite>;
/// The connect options of the enabled backend.
#[cfg(feature = "sqlite")]
pub type ConnectOptions = sqlx::sqlite::SqliteConnectOptions;
/// The row type of the enabled backend.
#[cfg(feature = "sqlite")]
pub type Row = sqlx::sqlite::SqliteRow;
/// The arguments type of the enabled backend.
#[cfg(feature = "sqlite")]
pub type Arguments = sqlx::sqlite::SqliteArguments<'static>;
/// The transaction type of the enabled backend.
#[cfg(feature = "sqlite")]
pub type Transaction<'a> = sqlx::Transaction<'a, sqlx::Sqlite>;

/// The pool type of the enabled backend.
#[cfg(all(feature = "mysql", not(feature = "sqlite")))]
pub type Pool = sqlx::MySqlPool;
/// The pool builder of the enabled backend.
#[cfg(all(feature = "mysql", not(feature = "sqlite")))]
pub type PoolOptions = sqlx::pool::PoolOptions<sqlx::MySql>;
/// The connect options of the enabled backend.
#[cfg(all(feature = "mysql", not(feature = "sqlite")))]
pub type ConnectOptions = sqlx::mysql::MySqlConnectOptions;
/// The row type of the enabled backend.
#[cfg(all(feature = "mysql", not(feature = "sqlite")))]
pub type Row = sqlx::mysql::MySqlRow;
/// The arguments type of the enabled backend.
#[cfg(all(feature = "mysql", not(feature = "sqlite")))]
pub type Arguments = sqlx::mysql::MySqlArguments;
/// The transaction type of the enabled backend.
#[cfg(all(feature = "mysql", not(feature = "sqlite")))]
pub type Transaction<'a> = sqlx::Transaction<'a, sqlx::MySql>;

/// The pool type of the enabled backend.
#[cfg(all(feature = "postgres", not(any(feature = "sqlite", feature = "mysql"))))]
pub type Pool = sqlx::PgPool;
/// The pool builder of the enabled backend.
#[cfg(all(feature = "postgres", not(any(feature = "sqlite", feature = "mysql"))))]
pub type PoolOptions = sqlx::pool::PoolOptions<sqlx::Postgres>;
/// The connect options of the enabled backend.
#[cfg(all(feature = "postgres", not(any(feature = "sqlite", feature = "mysql"))))]
pub type ConnectOptions = sqlx::postgres::PgConnectOptions;
/// The row type of the enabled backend.
#[cfg(all(feature = "postgres", not(any(feature = "sqlite", feature = "mysql"))))]
pub type Row = sqlx::postgres::PgRow;
/// The arguments type of the enabled backend.
#[cfg(all(feature = "postgres", not(any(feature = "sqlite", feature = "mysql"))))]
pub type Arguments = sqlx::postgres::PgArguments;
/// The transaction type of the enabled backend.
#[cfg(all(feature = "postgres", not(any(feature = "sqlite", feature = "mysql"))))]
pub type Transaction<'a> = sqlx::Transaction<'a, sqlx::Postgres>;
