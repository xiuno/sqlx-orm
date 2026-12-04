#![cfg(feature = "sqlite")]
use sqlx_orm as orm;

#[tokio::test]
async fn set_global_last_wins_and_keeps_in_flight_transaction() {
    // First global pool.
    let old_pool = orm::connect("sqlite::memory:").await.unwrap();
    assert!(orm::set_global(old_pool.clone()).is_none());

    orm::execute("CREATE TABLE users (id INTEGER PRIMARY KEY, name TEXT)")
        .await
        .unwrap();

    // Start a transaction on the old global pool and keep it open.
    let mut tx = orm::Tx::begin().await.unwrap();
    tx.table("users")
        .set("name", "alice")
        .insert()
        .await
        .unwrap();

    // Replace the global pool while the transaction is still open.
    let new_pool = orm::connect("sqlite::memory:").await.unwrap();
    let previous = orm::set_global(new_pool).expect("replacement should return the old pool");

    // The in-flight transaction still commits to the old pool.
    tx.commit().await.unwrap();

    let old_count = orm::table_with(&previous, "users").count().await.unwrap();
    assert_eq!(old_count, 1);

    // New global operations use the new pool, where `users` does not exist.
    assert!(orm::execute("SELECT * FROM users").await.is_err());
}
