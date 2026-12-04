use chrono::{DateTime, Duration, Utc};
use serde::Serialize;
use sqlx_orm as orm;

#[derive(Debug, sqlx::FromRow, Serialize)]
#[serde(default)]
struct User {
    pub id: i64,
    pub name: String,
    pub age: i32,
    pub email: Option<String>,
    #[serde(default = "Utc::now")]
    pub created_at: DateTime<Utc>,
}

#[tokio::main]
async fn main() -> Result<(), orm::SqlxOrmError> {
    // 1. Connect.
    let pool = orm::connect("sqlite::memory:").await?;

    // Set global pool.
    let _ = orm::set_global(pool);

    // 2. DDL through raw SQL.
    orm::execute(
        "CREATE TABLE users (
            id    INTEGER PRIMARY KEY AUTOINCREMENT,
            name  TEXT    NOT NULL,
            age   INTEGER NOT NULL,
            email TEXT,
            created_at      TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%f+00:00', 'now'))
        )",
    )
    .await?;

    // 3. Insert. returns the generated primary key.
    let alice_id = orm::table("users")
        .set("name", "Alice")
        .set("age", 25)
        .set("email", "alice@example.com")
        .set("created_at", Utc::now())
        .insert()
        .await?;

    // NULL is expressed as `Option::None`.
    let bob_id = orm::table("users")
        .set("name", "Bob")
        .set("age", 17)
        .set("email", Option::<String>::None)
        .insert()
        .await?;

    // 4. Fetch a single row; `fetch_one` returns `Option<T>`.
    let alice: User = orm::table("users")
        .filter("id", alice_id)
        .fetch_one()
        .await?
        .expect("Alice was just inserted");
    println!("fetched #{}: {alice:?}", alice.id);

    // 5. Update by filter; returns the number of affected rows.
    let updated = orm::table("users")
        .set("age", 26)
        .filter("id", alice_id)
        .update()
        .await?;
    println!("updated {updated} row(s)");

    // 6. Query a list with comparison, ordering and limit.
    let _adults: Vec<User> = orm::table("users")
        .filter_op("age", ">=", 18)
        .order_by("age", "ASC")
        .limit(10)
        .fetch_all()
        .await?;

    // 7.transaction
    let user_id = orm::transaction(async |tx| {
        let id = tx
            .table("users")
            .set("name", "Carol")
            .set("age", 31)
            .set("email", Option::<String>::None)
            .insert()
            .await?;

        tx.table("users")
            .set("age", 32)
            .filter("id", id)
            .update()
            .await?;

        Ok(id)
    })
    .await?;
    println!("transaction committed, user id = {user_id}");

    // 8. Delete; also returns the number of affected rows.
    let deleted = orm::table("users").filter("id", bob_id).delete().await?;
    println!(
        "deleted {deleted} row(s), {} user(s) left",
        orm::table("users").count().await?
    );

    // 9. Delete by date.
    // let seven_days_ago_ts = Utc::now().timestamp() - 7 * 86400; // seconds
    let seven_days_ago = Utc::now() - Duration::days(7);
    let affected_rows = orm::table("users")
        .filter_op("created_at", "<", seven_days_ago)
        .delete()
        .await?;
    println!("deleted {affected_rows} row(s)");

    Ok(())
}
