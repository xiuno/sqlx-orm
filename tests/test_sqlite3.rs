#![cfg(feature = "sqlite")]
use sqlx_orm as orm;

#[tokio::test]
async fn test1() {
    // Connect to in-memory database
    let pool = orm::connect("sqlite::memory:").await.unwrap();

    // Initialize global pool
    let _ = orm::set_global(pool);

    // Create table
    orm::execute(
        "CREATE TABLE users (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name TEXT NOT NULL,
            age INTEGER NOT NULL
        )",
    )
    .await
    .unwrap();

    // Insert
    let id = orm::table("users")
        .set("name", "Alice")
        .set("age", 25)
        .insert()
        .await
        .unwrap();

    // Query
    #[derive(sqlx::FromRow)]
    struct User {
        id: i64,
        name: String,
        age: i32,
    }

    let user: User = orm::table("users")
        .filter("id", id)
        .fetch_one()
        .await
        .unwrap()
        .unwrap();

    println!("{}: {}, age {}", user.id, user.name, user.age);
}
