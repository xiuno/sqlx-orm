//! cargo test --no-default-features --features sqlite --test test_sqlite
#![cfg(feature = "sqlite")]
use chrono::{NaiveDate, NaiveDateTime, NaiveTime};
use sqlx_orm as orm;
use sqlx_orm::sqlx::FromRow;

mod helper;

#[derive(Debug, FromRow, PartialEq)]
struct User {
    id: i64,
    name: String,
    age: i32,
    email: Option<String>,
}

#[derive(Debug, FromRow, PartialEq)]
struct Event {
    id: i64,
    title: String,
    event_date: NaiveDate,
    event_time: Option<NaiveTime>,
    created_at: NaiveDateTime,
}

const USERS_SCHEMA: &[&str] = &["CREATE TABLE users (
    id    INTEGER PRIMARY KEY AUTOINCREMENT,
    name  TEXT    NOT NULL,
    age   INTEGER NOT NULL DEFAULT 0,
    email TEXT    DEFAULT NULL
)"];

const EVENTS_SCHEMA: &[&str] = &["CREATE TABLE events (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    title      TEXT     NOT NULL,
    event_date DATE     NOT NULL,
    event_time TIME     DEFAULT NULL,
    created_at DATETIME NOT NULL
)"];

/// Each test gets its own in-memory database. No shared state.
async fn users_pool() -> orm::Pool {
    helper::pool_with(USERS_SCHEMA).await
}

async fn events_pool() -> orm::Pool {
    helper::pool_with(EVENTS_SCHEMA).await
}

#[tokio::test]
async fn test_insert_and_first() {
    let p = users_pool().await;

    let id = orm::pool(&p)
        .table("users")
        .set("name", "Alice")
        .set("age", 25)
        .set("email", "alice@test.com")
        .insert()
        .await
        .unwrap();

    assert_eq!(id, 1);

    let user: User = orm::pool(&p)
        .table("users")
        .filter("id", id)
        .fetch_one::<User>()
        .await
        .unwrap()
        .unwrap();

    assert_eq!(user.name, "Alice");
    assert_eq!(user.age, 25);
    assert_eq!(user.email, Some("alice@test.com".to_string()));
}

#[tokio::test]
async fn test_update() {
    let p = users_pool().await;

    let id = orm::pool(&p)
        .table("users")
        .set("name", "Bob")
        .set("age", 30)
        .insert()
        .await
        .unwrap();

    let affected = orm::pool(&p)
        .table("users")
        .set("age", 31)
        .set("email", "bob@test.com")
        .filter("id", id)
        .update()
        .await
        .unwrap();

    assert_eq!(affected, 1);

    let user: User = orm::pool(&p)
        .table("users")
        .filter("id", id)
        .fetch_one::<User>()
        .await
        .unwrap()
        .unwrap();
    assert_eq!(user.age, 31);
    assert_eq!(user.email, Some("bob@test.com".to_string()));
}

#[tokio::test]
async fn test_upsert() {
    let p = users_pool().await;

    // sqlx_orm::set_global(p); // you can't use set_global() in unit testing

    let id = orm::pool(&p)
        .table("users")
        .set("id", 1)
        .set("name", "Bob")
        .set("age", 30)
        .upsert(&["id"])
        .await
        .unwrap();

    assert_eq!(id, 1);

    let user: User = orm::pool(&p)
        .table("users")
        .filter("id", 1)
        .fetch_one()
        .await
        .unwrap()
        .unwrap();
    assert_eq!(user.name, "Bob");
}

#[tokio::test]
async fn test_delete_and_count() {
    let p = users_pool().await;

    orm::pool(&p)
        .table("users")
        .set("name", "A")
        .set("age", 1)
        .insert()
        .await
        .unwrap();
    orm::pool(&p)
        .table("users")
        .set("name", "B")
        .set("age", 2)
        .insert()
        .await
        .unwrap();
    orm::pool(&p)
        .table("users")
        .set("name", "C")
        .set("age", 3)
        .insert()
        .await
        .unwrap();

    assert_eq!(orm::pool(&p).table("users").count().await.unwrap(), 3);

    orm::pool(&p)
        .table("users")
        .filter("name", "B")
        .delete()
        .await
        .unwrap();

    assert_eq!(orm::pool(&p).table("users").count().await.unwrap(), 2);
}

#[tokio::test]
async fn test_get_with_conditions() {
    let p = users_pool().await;

    for i in 1..=5 {
        orm::pool(&p)
            .table("users")
            .set("name", format!("User{}", i))
            .set("age", i * 10)
            .insert()
            .await
            .unwrap();
    }

    let users: Vec<User> = orm::pool(&p)
        .table("users")
        .filter_op("age", ">", 20)
        .order_by("age", "ASC")
        .fetch_all()
        .await
        .unwrap();

    assert_eq!(users.len(), 3);
    assert_eq!(users[0].name, "User3");
    assert_eq!(users[2].name, "User5");
}

#[tokio::test]
async fn test_filter_in() {
    let p = users_pool().await;

    for i in 1..=5 {
        orm::pool(&p)
            .table("users")
            .set("name", format!("U{}", i))
            .set("age", i)
            .insert()
            .await
            .unwrap();
    }

    let users: Vec<User> = orm::pool(&p)
        .table("users")
        .filter_in("age", vec![1, 3, 5])
        .order_by("age", "ASC")
        .fetch_all()
        .await
        .unwrap();

    assert_eq!(users.len(), 3);
    assert_eq!(users[0].age, 1);
    assert_eq!(users[1].age, 3);
    assert_eq!(users[2].age, 5);
}

#[tokio::test]
async fn test_null_filter() {
    let p = users_pool().await;

    orm::pool(&p)
        .table("users")
        .set("name", "NoEmail")
        .set("age", 20)
        .insert()
        .await
        .unwrap();
    orm::pool(&p)
        .table("users")
        .set("name", "HasEmail")
        .set("age", 20)
        .set("email", "a@b.com")
        .insert()
        .await
        .unwrap();

    let null: Vec<User> = orm::pool(&p)
        .table("users")
        .filter_null("email")
        .fetch_all()
        .await
        .unwrap();
    assert_eq!(null.len(), 1);
    assert_eq!(null[0].name, "NoEmail");

    let not_null: Vec<User> = orm::pool(&p)
        .table("users")
        .filter_not_null("email")
        .fetch_all()
        .await
        .unwrap();
    assert_eq!(not_null.len(), 1);
    assert_eq!(not_null[0].name, "HasEmail");
}

#[tokio::test]
async fn test_limit_offset() {
    let p = users_pool().await;

    for i in 1..=10 {
        orm::pool(&p)
            .table("users")
            .set("name", format!("P{}", i))
            .set("age", i)
            .insert()
            .await
            .unwrap();
    }

    let page: Vec<User> = orm::pool(&p)
        .table("users")
        .order_by("age", "ASC")
        .limit(3)
        .offset(2)
        .fetch_all()
        .await
        .unwrap();

    assert_eq!(page.len(), 3);
    assert_eq!(page[0].age, 3);
    assert_eq!(page[2].age, 5);
}

#[tokio::test]
async fn test_option_null_insert() {
    let p = users_pool().await;

    let email: Option<&str> = None;
    orm::pool(&p)
        .table("users")
        .set("name", "Test")
        .set("age", 1)
        .set("email", email)
        .insert()
        .await
        .unwrap();

    let user: User = orm::pool(&p)
        .table("users")
        .filter("name", "Test")
        .fetch_one::<User>()
        .await
        .unwrap()
        .unwrap();
    assert_eq!(user.email, None);
}

//─── Date/Time tests ────────────────────────────────────────────────

#[tokio::test]
async fn test_date_insert_and_query() {
    let p = events_pool().await;

    let date = NaiveDate::from_ymd_opt(2025, 6, 15).unwrap();
    let time = NaiveTime::from_hms_opt(14, 30, 0).unwrap();
    let created = NaiveDateTime::new(
        NaiveDate::from_ymd_opt(2025, 1, 1).unwrap(),
        NaiveTime::from_hms_opt(10, 0, 0).unwrap(),
    );

    let id = orm::pool(&p)
        .table("events")
        .set("title", "Conference")
        .set("event_date", date)
        .set("event_time", time)
        .set("created_at", created)
        .insert()
        .await
        .unwrap();

    assert_eq!(id, 1);

    let event: Event = orm::pool(&p)
        .table("events")
        .filter("id", id)
        .fetch_one::<Event>()
        .await
        .unwrap()
        .unwrap();

    assert_eq!(event.title, "Conference");
    assert_eq!(event.event_date, date);
    assert_eq!(event.event_time, Some(time));
    assert_eq!(event.created_at, created);
}

#[tokio::test]
async fn test_date_filter() {
    let p = events_pool().await;

    let dates = [
        NaiveDate::from_ymd_opt(2025, 1, 10).unwrap(),
        NaiveDate::from_ymd_opt(2025, 3, 20).unwrap(),
        NaiveDate::from_ymd_opt(2025, 6, 15).unwrap(),
    ];

    for (i, date) in dates.iter().enumerate() {
        let created = NaiveDateTime::new(*date, NaiveTime::from_hms_opt(9, 0, 0).unwrap());
        orm::pool(&p)
            .table("events")
            .set("title", format!("Event{}", i + 1))
            .set("event_date", *date)
            .set("created_at", created)
            .insert()
            .await
            .unwrap();
    }

    // Filter by exact date
    let events: Vec<Event> = orm::pool(&p)
        .table("events")
        .filter("event_date", NaiveDate::from_ymd_opt(2025, 3, 20).unwrap())
        .fetch_all()
        .await
        .unwrap();

    assert_eq!(events.len(), 1);
    assert_eq!(events[0].title, "Event2");

    // Filter by date range
    let cutoff = NaiveDate::from_ymd_opt(2025, 2, 1).unwrap();
    let events: Vec<Event> = orm::pool(&p)
        .table("events")
        .filter_op("event_date", ">=", cutoff)
        .order_by("event_date", "ASC")
        .fetch_all()
        .await
        .unwrap();

    assert_eq!(events.len(), 2);
    assert_eq!(events[0].title, "Event2");
    assert_eq!(events[1].title, "Event3");
}

#[tokio::test]
async fn test_datetime_filter() {
    let p = events_pool().await;

    let dt1 = NaiveDateTime::new(
        NaiveDate::from_ymd_opt(2025, 1, 1).unwrap(),
        NaiveTime::from_hms_opt(8, 0, 0).unwrap(),
    );
    let dt2 = NaiveDateTime::new(
        NaiveDate::from_ymd_opt(2025, 6, 1).unwrap(),
        NaiveTime::from_hms_opt(12, 0, 0).unwrap(),
    );
    let dt3 = NaiveDateTime::new(
        NaiveDate::from_ymd_opt(2025, 12, 31).unwrap(),
        NaiveTime::from_hms_opt(23, 59, 59).unwrap(),
    );

    for (i, dt) in [dt1, dt2, dt3].iter().enumerate() {
        orm::pool(&p)
            .table("events")
            .set("title", format!("Evt{}", i + 1))
            .set("event_date", dt.date())
            .set("created_at", *dt)
            .insert()
            .await
            .unwrap();
    }

    let cutoff = NaiveDateTime::new(
        NaiveDate::from_ymd_opt(2025, 5, 1).unwrap(),
        NaiveTime::from_hms_opt(0, 0, 0).unwrap(),
    );

    let events: Vec<Event> = orm::pool(&p)
        .table("events")
        .filter_op("created_at", ">", cutoff)
        .order_by("created_at", "ASC")
        .fetch_all()
        .await
        .unwrap();

    assert_eq!(events.len(), 2);
    assert_eq!(events[0].title, "Evt2");
    assert_eq!(events[1].title, "Evt3");
}

#[tokio::test]
async fn test_optional_time_null() {
    let p = events_pool().await;

    let date = NaiveDate::from_ymd_opt(2025, 7, 4).unwrap();
    let created = NaiveDateTime::new(date, NaiveTime::from_hms_opt(0, 0, 0).unwrap());

    // Insert without event_time (NULL)
    let time: Option<NaiveTime> = None;
    orm::pool(&p)
        .table("events")
        .set("title", "NoTime")
        .set("event_date", date)
        .set("event_time", time)
        .set("created_at", created)
        .insert()
        .await
        .unwrap();

    // Insert with event_time
    orm::pool(&p)
        .table("events")
        .set("title", "WithTime")
        .set("event_date", date)
        .set("event_time", NaiveTime::from_hms_opt(18, 0, 0).unwrap())
        .set("created_at", created)
        .insert()
        .await
        .unwrap();

    let null_time: Vec<Event> = orm::pool(&p)
        .table("events")
        .filter_null("event_time")
        .fetch_all()
        .await
        .unwrap();
    assert_eq!(null_time.len(), 1);
    assert_eq!(null_time[0].title, "NoTime");
    assert_eq!(null_time[0].event_time, None);

    let has_time: Vec<Event> = orm::pool(&p)
        .table("events")
        .filter_not_null("event_time")
        .fetch_all()
        .await
        .unwrap();
    assert_eq!(has_time.len(), 1);
    assert_eq!(has_time[0].title, "WithTime");
    assert_eq!(
        has_time[0].event_time,
        Some(NaiveTime::from_hms_opt(18, 0, 0).unwrap())
    );
}

#[tokio::test]
async fn test_update_date() {
    let p = events_pool().await;

    let date = NaiveDate::from_ymd_opt(2025, 1, 1).unwrap();
    let created = NaiveDateTime::new(date, NaiveTime::from_hms_opt(0, 0, 0).unwrap());

    let id = orm::pool(&p)
        .table("events")
        .set("title", "Original")
        .set("event_date", date)
        .set("created_at", created)
        .insert()
        .await
        .unwrap();

    let new_date = NaiveDate::from_ymd_opt(2025, 12, 25).unwrap();
    let affected = orm::pool(&p)
        .table("events")
        .set("event_date", new_date)
        .filter("id", id)
        .update()
        .await
        .unwrap();

    assert_eq!(affected, 1);

    let event: Event = orm::pool(&p)
        .table("events")
        .filter("id", id)
        .fetch_one::<Event>()
        .await
        .unwrap()
        .unwrap();

    assert_eq!(event.event_date, new_date);
}

// ─── Edge cases ─────────────────────────────────────────────────────

#[tokio::test]
async fn test_insert_ignore() {
    let p = users_pool().await;

    let id = orm::pool(&p)
        .table("users")
        .set("id", 1)
        .set("name", "Alice")
        .set("age", 20)
        .insert_ignore()
        .await
        .unwrap();
    assert_eq!(id, 1);

    // Duplicate primary key: ignored, row unchanged, returns 0.
    let ignored = orm::pool(&p)
        .table("users")
        .set("id", 1)
        .set("name", "Bob")
        .set("age", 30)
        .insert_ignore()
        .await
        .unwrap();
    assert_eq!(ignored, 0);

    let user: User = orm::pool(&p)
        .table("users")
        .filter("id", 1)
        .fetch_one()
        .await
        .unwrap()
        .unwrap();
    assert_eq!(user.name, "Alice");

    // NOT NULL violations are not swallowed any more.
    let err = orm::pool(&p)
        .table("users")
        .set("age", 1)
        .insert_ignore()
        .await;
    assert!(err.is_err());
}

#[tokio::test]
async fn test_upsert_tx() {
    let p = users_pool().await;

    let (inserted, updated) = orm::pool(&p)
        .transaction(async |tx| {
            let inserted = tx
                .table("users")
                .set("id", 1)
                .set("name", "Alice")
                .set("age", 20)
                .upsert(&["id"])
                .await?;
            let updated = tx
                .table("users")
                .set("id", 1)
                .set("name", "Alice2")
                .set("age", 21)
                .upsert(&["id"])
                .await?;
            Ok((inserted, updated))
        })
        .await
        .unwrap();

    assert_eq!(inserted, 1);
    assert_eq!(updated, 1);

    let user: User = orm::pool(&p)
        .table("users")
        .filter("id", 1)
        .fetch_one()
        .await
        .unwrap()
        .unwrap();
    assert_eq!(user.name, "Alice2");
    assert_eq!(user.age, 21);
}

#[tokio::test]
async fn test_debug_select() {
    let p = users_pool().await;

    let sql = orm::pool(&p)
        .table("users")
        .filter("id", 1)
        .debug_select()
        .unwrap();
    assert_eq!(sql, "SELECT * FROM users WHERE id = ?");

    // Empty IN lists must not become `IN ()`.
    let sql = orm::pool(&p)
        .table("users")
        .filter_in("id", Vec::<i64>::new())
        .debug_select()
        .unwrap();
    assert!(sql.contains("1 = 0"), "{sql}");

    // SQLite needs a LIMIT when OFFSET is used.
    let sql = orm::pool(&p)
        .table("users")
        .offset(5)
        .debug_select()
        .unwrap();
    assert!(sql.contains("LIMIT -1 OFFSET 5"), "{sql}");
}

#[tokio::test]
async fn test_set_expr() {
    let p = users_pool().await;

    let id = orm::pool(&p)
        .table("users")
        .set("name", "Alice")
        .set("age", 20)
        .set_expr("email", "'set-by-expr'")
        .insert()
        .await
        .unwrap();

    let user: User = orm::pool(&p)
        .table("users")
        .filter("id", id)
        .fetch_one()
        .await
        .unwrap()
        .unwrap();
    assert_eq!(user.email.as_deref(), Some("set-by-expr"));
}

#[tokio::test]
async fn test_filter_expr() {
    let p = users_pool().await;

    for (name, age) in [("a", 10), ("b", 20), ("c", 30)] {
        orm::pool(&p)
            .table("users")
            .set("name", name)
            .set("age", age)
            .insert()
            .await
            .unwrap();
    }

    let users: Vec<User> = orm::pool(&p)
        .table("users")
        .filter_expr("age > 20")
        .fetch_all()
        .await
        .unwrap();
    assert_eq!(users.len(), 1);
    assert_eq!(users[0].name, "c");
}

#[tokio::test]
async fn test_empty_filter_in() {
    let p = users_pool().await;

    orm::pool(&p)
        .table("users")
        .set("name", "Alice")
        .set("age", 20)
        .insert()
        .await
        .unwrap();

    let users: Vec<User> = orm::pool(&p)
        .table("users")
        .filter_in("id", Vec::<i64>::new())
        .fetch_all()
        .await
        .unwrap();
    assert!(users.is_empty());

    let count = orm::pool(&p)
        .table("users")
        .filter_in("id", Vec::<i64>::new())
        .count()
        .await
        .unwrap();
    assert_eq!(count, 0);
}

#[tokio::test]
async fn test_offset_without_limit() {
    let p = users_pool().await;

    for age in 1..=3 {
        orm::pool(&p)
            .table("users")
            .set("name", format!("u{age}"))
            .set("age", age)
            .insert()
            .await
            .unwrap();
    }

    let users: Vec<User> = orm::pool(&p)
        .table("users")
        .order_by("id", "ASC")
        .offset(1)
        .fetch_all()
        .await
        .unwrap();
    assert_eq!(users.len(), 2);
    assert_eq!(users[0].age, 2);
    assert_eq!(users[1].age, 3);
}

#[tokio::test]
async fn test_filter_none_is_null() {
    let p = users_pool().await;

    orm::pool(&p)
        .table("users")
        .set("name", "no-mail")
        .set("age", 1)
        .set("email", Option::<String>::None)
        .insert()
        .await
        .unwrap();
    orm::pool(&p)
        .table("users")
        .set("name", "mail")
        .set("age", 2)
        .set("email", "a@b.com")
        .insert()
        .await
        .unwrap();

    let users: Vec<User> = orm::pool(&p)
        .table("users")
        .filter("email", None::<String>)
        .fetch_all()
        .await
        .unwrap();
    assert_eq!(users.len(), 1);
    assert_eq!(users[0].name, "no-mail");
}

#[tokio::test]
async fn test_builder_errors() {
    let p = users_pool().await;

    assert!(orm::pool(&p).table("users").insert().await.is_err());
    assert!(
        orm::pool(&p)
            .table("users")
            .filter("id", 1)
            .update()
            .await
            .is_err()
    );
    assert!(
        orm::pool(&p)
            .table("users")
            .set("id", 1)
            .upsert(&["id"])
            .await
            .is_err()
    );
}

#[allow(deprecated)]
#[tokio::test]
async fn test_tx_aliases_and_count() {
    let p = users_pool().await;

    orm::pool(&p)
        .table("users")
        .set("name", "Alice")
        .set("age", 20)
        .insert()
        .await
        .unwrap();

    orm::pool(&p)
        .transaction(async |tx| {
            let all: Vec<User> = tx.table("users").get().await?;
            assert_eq!(all.len(), 1);

            let one: Option<User> = tx.table("users").first().await?;
            assert_eq!(one.unwrap().name, "Alice");

            let all: Vec<User> = tx.table("users").fetch_all().await?;
            assert_eq!(all.len(), 1);

            let one: Option<User> = tx.table("users").fetch_one().await?;
            assert_eq!(one.unwrap().name, "Alice");

            let count = tx.table("users").count().await?;
            assert_eq!(count, 1);

            Ok(())
        })
        .await
        .unwrap();
}

#[allow(deprecated)]
#[tokio::test]
async fn test_debug_sql_alias() {
    let p = users_pool().await;

    let sql = orm::pool(&p)
        .table("users")
        .filter("id", 1)
        .debug_sql()
        .unwrap();
    assert_eq!(sql, "SELECT * FROM users WHERE id = ?");
}
