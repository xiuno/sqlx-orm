#![cfg(feature = "sqlite")]
use sqlx_orm as orm;
use sqlx_orm::sqlx::error::ErrorKind;

#[tokio::test]
async fn unique_violation_kind() {
    let pool = orm::connect("sqlite::memory:").await.unwrap();
    orm::pool(&pool)
        .execute(
            "CREATE TABLE users (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            email TEXT NOT NULL UNIQUE
        )",
        )
        .await
        .unwrap();

    orm::pool(&pool)
        .table("users")
        .set("email", "alice@example.com")
        .insert()
        .await
        .unwrap();

    let err = orm::pool(&pool)
        .table("users")
        .set("email", "alice@example.com")
        .insert()
        .await
        .unwrap_err();

    assert_eq!(err.kind(), Some(ErrorKind::UniqueViolation));
    assert!(err.to_string().contains("UNIQUE constraint failed"));
}
