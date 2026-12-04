// src/lib.rs
//! A small, readable ORM based on [`sqlx`].
//!
//! `sqlx-orm` is a thin layer over sqlx: [`Pool`], [`Row`], [`Transaction`] and
//! the other database types are sqlx types, so raw sqlx is always one call
//! away. What it adds is a short, chainable CRUD API where each column stays
//! next to its value:
//!
//! ```rust
//! # use sqlx_orm as orm;
//! # async fn example(pool: &orm::Pool) -> Result<(), orm::SqlxOrmError> {
//! let id = orm::table_with(pool, "users")
//!     .set("name", "Alice")
//!     .set("age", 25)
//!     .insert()
//!     .await?;
//!
//! let user = orm::table_with(pool, "users")
//!     .filter("id", id)
//!     .fetch_one::<User>()
//!     .await?;
//! # Ok(())
//! # }
//! # #[derive(sqlx::FromRow)]
//! # struct User { id: i64, name: String, age: i32 }
//! ```
//!
//! The full documentation — MySQL/PostgreSQL setup, custom pools, migrations
//! and more examples — lives on GitHub:
//!
//! - [README (English)](https://github.com/xiuno/sqlx-orm/blob/main/README.md)
//! - [README (简体中文)](https://github.com/xiuno/sqlx-orm/blob/main/README-cn.md)
//! - [Examples](https://github.com/xiuno/sqlx-orm/tree/main/examples)
//!
//! ## Installation
//!
//! `sqlite` is enabled by default. Only one backend may be enabled at a time.
//!
//! `sqlx-orm` 0.8.x targets sqlx 0.8.x; upgrade both together.
//!
//! ```toml
//! [dependencies]
//! sqlx = "0.8"
//! sqlx-orm = "0.8"
//! ```
//!
//! For MySQL or PostgreSQL, turn off the default features:
//!
//! ```toml
//! # MySQL
//! sqlx-orm = { version = "0.8", default-features = false, features = ["mysql"] }
//!
//! # PostgreSQL
//! sqlx-orm = { version = "0.8", default-features = false, features = ["postgres"] }
//! ```
//!
//! ## Quick start
//!
//! ```rust
//! use sqlx_orm as orm;
//!
//! #[derive(Debug, sqlx::FromRow)]
//! struct User {
//!     id: i64,
//!     name: String,
//!     age: i32,
//! }
//!
//! #[tokio::main]
//! async fn main() -> Result<(), orm::SqlxOrmError> {
//!     // Connect and install the pool as the global default.
//!     let pool = orm::connect("sqlite::memory:").await?;
//!     orm::set_global(pool);
//!
//!     // DDL and any other raw SQL.
//!     orm::execute(
//!         "CREATE TABLE users (
//!             id   INTEGER PRIMARY KEY AUTOINCREMENT,
//!             name TEXT    NOT NULL,
//!             age  INTEGER NOT NULL
//!         )",
//!     )
//!     .await?;
//!
//!     // Insert; values are bound as parameters and the new id is returned.
//!     let id = orm::table("users")
//!         .set("name", "Alice")
//!         .set("age", 25)
//!         .insert()
//!         .await?;
//!
//!     // Fetch one row as `Option<T>`, or many as `Vec<T>`.
//!     let alice: Option<User> = orm::table("users").filter("id", id).fetch_one().await?;
//!     assert_eq!(alice.unwrap().name, "Alice");
//!
//!     // Update and delete return the number of affected rows.
//!     orm::table("users").set("age", 26).filter("id", id).update().await?;
//!
//!     // Transactions commit on success and roll back on error.
//!     orm::transaction(async |tx| {
//!         tx.table("users")
//!             .set("name", "Bob")
//!             .set("age", 30)
//!             .insert()
//!             .await?;
//!         Ok(())
//!     })
//!     .await?;
//!
//!     Ok(())
//! }
//! ```
//!
//! ## API at a glance
//!
//! | Task | Methods |
//! | --- | --- |
//! | Entry points | [`table`], [`table_with`], [`connect`], [`set_global`] |
//! | CRUD | [`Query::insert`], [`Query::insert_ignore`], [`Query::update`], [`Query::upsert`], [`Query::delete`], [`Query::count`], [`Query::fetch_one`], [`Query::fetch_optional`], [`Query::fetch_all`] |
//! | Filters | [`Query::filter`], [`Query::filter_op`], [`Query::filter_in`], [`Query::filter_null`], [`Query::filter_not_null`], [`Query::filter_expr`] |
//! | Ordering | [`Query::order_by`], [`Query::limit`], [`Query::offset`] |
//! | Raw SQL | [`execute`], [`execute_script`] |
//! | Transactions | [`transaction`], [`transaction_with`], [`Tx`] |
//!
//! Methods that use the global pool have a `_with` variant taking `&Pool`, for
//! example [`table_with`], [`execute_with`] and [`transaction_with`].
//!
//! ## Features
//!
//! - Backends: `sqlite` (default), `mysql`, `postgres` — choose exactly one.
//! - Runtime: `tokio` only; it is always enabled, no runtime feature is needed.
//!
//! See the [README](https://github.com/xiuno/sqlx-orm/blob/main/README.md) for
//! backend-specific URLs and DDL.

mod connection;
mod db_types;
mod error;
mod query;
mod transaction;
mod types;

pub use connection::{
    connect, execute, execute_script, execute_script_with, execute_with, get_pool, set_global,
};
pub use db_types::{Arguments, ConnectOptions, Pool, PoolOptions, Row, Transaction};
pub use error::SqlxOrmError;
pub use query::Query;
pub use transaction::{Tx, TxQuery, transaction, transaction_with};
pub use types::{IntoValue, NullType, Value};

/// Re-export of `sqlx`, so `sqlx-orm` and direct sqlx usage share one version.
///
/// `#[derive(sqlx::FromRow)]` expands to `::sqlx::...` paths, so `sqlx` must
/// also be a direct dependency of your crate when you use it.
pub use sqlx;

/// Start a query on `table` using the global pool.
///
/// # Panics
///
/// Panics if [`set_global`] has never been called. Use [`table_with`] to pass a
/// pool explicitly.
pub fn table(table: &str) -> Query {
    Query::table(table).with_pool(get_pool())
}

/// Start a query on `table` using an explicit pool.
pub fn table_with(pool: &Pool, table: &str) -> Query {
    Query::table(table).with_pool(pool.clone())
}
