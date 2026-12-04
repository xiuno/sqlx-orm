#![cfg(feature = "sqlite")]
use sqlx_orm as orm;
use sqlx_orm::sqlx::error::ErrorKind;

#[tokio::test]
async fn unique_violation_kind() {
    let pool = orm::connect("sqlite::memory:").await.unwrap();
    orm::execute_with(
        &pool,
        "CREATE TABLE users (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            email TEXT NOT NULL UNIQUE
        )",
    )
    .await
    .unwrap();

    orm::table_with(&pool, "users")
        .set("email", "alice@example.com")
        .insert()
        .await
        .unwrap();

    let err = orm::table_with(&pool, "users")
        .set("email", "alice@example.com")
        .insert()
        .await
        .unwrap_err();

    assert_eq!(err.kind(), Some(ErrorKind::UniqueViolation));
    assert!(err.to_string().contains("UNIQUE constraint failed"));
}
