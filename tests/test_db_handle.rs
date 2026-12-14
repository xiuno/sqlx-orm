//! The `orm::pool(&pool)` handle mirrors the global API.
//!
//! cargo test --no-default-features --features sqlite --test test_db_handle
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

/// No `set_global()` here: the handle alone must be enough.
#[tokio::test]
async fn db_handle_mirrors_global_api() {
    let pool = users_pool().await;
    let db = orm::pool(&pool);

    db.execute("CREATE TABLE IF NOT EXISTS logs (id INTEGER PRIMARY KEY)")
        .await
        .unwrap();
    db.execute_script(
        "CREATE TABLE IF NOT EXISTS a (id INTEGER);
         CREATE TABLE IF NOT EXISTS b (id INTEGER);",
    )
    .await
    .unwrap();

    let id = db
        .table("users")
        .set("name", "Alice")
        .insert()
        .await
        .unwrap();

    let user: Option<User> = db
        .table("users")
        .filter("id", id)
        .fetch_one()
        .await
        .unwrap();
    let user = user.unwrap();
    assert_eq!(user.id, id);
    assert_eq!(user.name, "Alice");

    db.transaction(async |tx| {
        tx.table("users").set("name", "Bob").insert().await?;
        Ok(())
    })
    .await
    .unwrap();
    assert_eq!(db.table("users").count().await.unwrap(), 2);

    let mut tx = db.begin().await.unwrap();
    tx.table("users")
        .set("name", "Carol")
        .insert()
        .await
        .unwrap();
    tx.commit().await.unwrap();
    assert_eq!(db.table("users").count().await.unwrap(), 3);

    // The handle hands the underlying sqlx pool back.
    orm::sqlx::query("SELECT 1")
        .execute(db.raw())
        .await
        .unwrap();
}
