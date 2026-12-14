//! The chainable `Query::pool` entry point.
//!
//! cargo test --no-default-features --features sqlite --test test_pool_chain
#![cfg(feature = "sqlite")]
use sqlx_orm as orm;
use sqlx_orm::sqlx::FromRow;

#[derive(Debug, FromRow)]
struct User {
    id: i64,
    name: String,
}

async fn users_pool() -> orm::Pool {
    let pool = orm::connect("sqlite::memory:").await.unwrap();
    orm::pool(&pool)
        .execute("CREATE TABLE users (id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL)")
        .await
        .unwrap();
    pool
}

/// Both scenarios run in one test so the process-wide global pool cannot race
/// with another test in this binary.
#[tokio::test]
async fn query_pool_chain() {
    // 1) No global pool is set: `.pool(&pool)` alone is enough.
    let pool = users_pool().await;

    let id = orm::table("users")
        .pool(&pool)
        .set("name", "Alice")
        .insert()
        .await
        .unwrap();

    let user: Option<User> = orm::table("users")
        .pool(&pool)
        .filter("id", id)
        .fetch_one()
        .await
        .unwrap();
    let user = user.unwrap();
    assert_eq!(user.id, id);
    assert_eq!(user.name, "Alice");
    assert_eq!(orm::table("users").pool(&pool).count().await.unwrap(), 1);

    // 2) An explicit pool wins over the global pool, whichever comes first.
    let global = users_pool().await;
    let _ = orm::set_global(global);

    orm::table("users")
        .pool(&pool)
        .set("name", "Bob")
        .insert()
        .await
        .unwrap();

    assert_eq!(orm::table("users").pool(&pool).count().await.unwrap(), 2);
    assert_eq!(orm::table("users").count().await.unwrap(), 0);
}
