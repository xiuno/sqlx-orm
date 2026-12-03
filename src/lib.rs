// src/lib.rs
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
pub use types::{IntoValue, Value};

pub use sqlx;
pub fn db(table: &str) -> Query {
    Query::table(table).with_pool(get_pool())
}

pub fn db_with(pool: &Pool, table: &str) -> Query {
    Query::table(table).with_pool(pool.clone())
}
