#![cfg(feature = "mysql")]
use chrono::{NaiveDate, NaiveDateTime, NaiveTime};
use sqlx_orm as orm;

mod helper;

#[derive(Debug, sqlx::FromRow, PartialEq)]
struct User {
    id: i64,
    name: String,
    age: i32,
    email: Option<String>,
}

#[derive(Debug, sqlx::FromRow, PartialEq)]
struct Event {
    id: i64,
    title: String,
    event_date: NaiveDate,
    event_time: Option<NaiveTime>,
    created_at: NaiveDateTime,
}

const SCHEMA: &[&str] = &[
    "CREATE TABLE IF NOT EXISTS users (
        id    BIGINT PRIMARY KEY AUTO_INCREMENT,
        name  VARCHAR(255) NOT NULL,
        age   INT NOT NULL DEFAULT 0,
        email VARCHAR(255) DEFAULT NULL
    )",
    "CREATE TABLE IF NOT EXISTS events (
        id         BIGINT PRIMARY KEY AUTO_INCREMENT,
        title      VARCHAR(255) NOT NULL,
        event_date DATE NOT NULL,
        event_time TIME         DEFAULT NULL,
        created_at DATETIME NOT NULL
    )",
];

#[tokio::test(flavor = "multi_thread")]
async fn test_all_mysql() {
    let p = helper::pool_with(SCHEMA).await;
    helper::truncate(&p, "users").await;
    helper::truncate(&p, "events").await;

    //── User tests ──────────────────────────────────────────────
    test_insert_and_first_impl(&p).await;
    helper::truncate(&p, "users").await;
    test_update_impl(&p).await;
    helper::truncate(&p, "users").await;
    test_delete_and_count_impl(&p).await;
    helper::truncate(&p, "users").await;
    test_get_with_conditions_impl(&p).await;
    helper::truncate(&p, "users").await;
    test_filter_in_impl(&p).await;
    helper::truncate(&p, "users").await;
    test_null_filter_impl(&p).await;
    helper::truncate(&p, "users").await;
    test_limit_offset_impl(&p).await;
    helper::truncate(&p, "users").await;
    test_option_null_insert_impl(&p).await;
    helper::truncate(&p, "users").await;
    test_upsert_impl(&p).await;
    helper::truncate(&p, "users").await;
    test_upsert_tx_impl(&p).await;
    helper::truncate(&p, "users").await;
    test_insert_ignore_impl(&p).await;
    helper::truncate(&p, "users").await;

    // ── Date/Time tests ─────────────────────────────────────────
    test_date_insert_and_query_impl(&p).await;
    helper::truncate(&p, "events").await;
    test_date_filter_impl(&p).await;
    helper::truncate(&p, "events").await;
    test_datetime_filter_impl(&p).await;
    helper::truncate(&p, "events").await;
    test_optional_time_null_impl(&p).await;
    helper::truncate(&p, "events").await;
    test_update_date_impl(&p).await;
    helper::truncate(&p, "events").await;
}

// ─── User tests ─────────────────────────────────────────────────────

async fn test_insert_and_first_impl(p: &orm::Pool) {
    let id = orm::pool(p)
        .table("users")
        .set("name", "Alice")
        .set("age", 25)
        .set("email", "alice@test.com")
        .insert()
        .await
        .unwrap();

    assert!(id > 0);

    let user: User = orm::pool(p)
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

async fn test_update_impl(p: &orm::Pool) {
    let id = orm::pool(p)
        .table("users")
        .set("name", "Bob")
        .set("age", 30)
        .insert()
        .await
        .unwrap();

    let affected = orm::pool(p)
        .table("users")
        .set("age", 31)
        .set("email", "bob@test.com")
        .filter("id", id)
        .update()
        .await
        .unwrap();

    assert_eq!(affected, 1);

    let user: User = orm::pool(p)
        .table("users")
        .filter("id", id)
        .fetch_one::<User>()
        .await
        .unwrap()
        .unwrap();
    assert_eq!(user.age, 31);
    assert_eq!(user.email, Some("bob@test.com".to_string()));
}

async fn test_delete_and_count_impl(p: &orm::Pool) {
    orm::pool(p)
        .table("users")
        .set("name", "A")
        .set("age", 1)
        .insert()
        .await
        .unwrap();
    orm::pool(p)
        .table("users")
        .set("name", "B")
        .set("age", 2)
        .insert()
        .await
        .unwrap();
    orm::pool(p)
        .table("users")
        .set("name", "C")
        .set("age", 3)
        .insert()
        .await
        .unwrap();

    assert_eq!(orm::pool(p).table("users").count().await.unwrap(), 3);
    orm::pool(p)
        .table("users")
        .filter("name", "B")
        .delete()
        .await
        .unwrap();
    assert_eq!(orm::pool(p).table("users").count().await.unwrap(), 2);
}

async fn test_get_with_conditions_impl(p: &orm::Pool) {
    for i in 1..=5 {
        orm::pool(p)
            .table("users")
            .set("name", format!("User{}", i))
            .set("age", i * 10)
            .insert()
            .await
            .unwrap();
    }

    let users: Vec<User> = orm::pool(p)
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

async fn test_filter_in_impl(p: &orm::Pool) {
    for i in 1..=5 {
        orm::pool(p)
            .table("users")
            .set("name", format!("U{}", i))
            .set("age", i)
            .insert()
            .await
            .unwrap();
    }

    let users: Vec<User> = orm::pool(p)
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

async fn test_null_filter_impl(p: &orm::Pool) {
    orm::pool(p)
        .table("users")
        .set("name", "NoEmail")
        .set("age", 20)
        .insert()
        .await
        .unwrap();
    orm::pool(p)
        .table("users")
        .set("name", "HasEmail")
        .set("age", 20)
        .set("email", "a@b.com")
        .insert()
        .await
        .unwrap();

    let null: Vec<User> = orm::pool(p)
        .table("users")
        .filter_null("email")
        .fetch_all()
        .await
        .unwrap();
    assert_eq!(null.len(), 1);
    assert_eq!(null[0].name, "NoEmail");

    let not_null: Vec<User> = orm::pool(p)
        .table("users")
        .filter_not_null("email")
        .fetch_all()
        .await
        .unwrap();
    assert_eq!(not_null.len(), 1);
    assert_eq!(not_null[0].name, "HasEmail");
}

async fn test_limit_offset_impl(p: &orm::Pool) {
    for i in 1..=10 {
        orm::pool(p)
            .table("users")
            .set("name", format!("P{}", i))
            .set("age", i)
            .insert()
            .await
            .unwrap();
    }

    let page: Vec<User> = orm::pool(p)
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

async fn test_option_null_insert_impl(p: &orm::Pool) {
    let email: Option<&str> = None;
    orm::pool(p)
        .table("users")
        .set("name", "Test")
        .set("age", 1)
        .set("email", email)
        .insert()
        .await
        .unwrap();

    let user: User = orm::pool(p)
        .table("users")
        .filter("name", "Test")
        .fetch_one::<User>()
        .await
        .unwrap()
        .unwrap();
    assert_eq!(user.email, None);
}

async fn test_upsert_impl(p: &orm::Pool) {
    // Let MySQL generate the id: LAST_INSERT_ID() is 0 for explicit values.
    let id = orm::pool(p)
        .table("users")
        .set("name", "Bob")
        .set("age", 30)
        .upsert(&["id"])
        .await
        .unwrap();
    assert!(id > 0);

    // Second upsert must update the same row and return the same id.
    let updated = orm::pool(p)
        .table("users")
        .set("id", id)
        .set("name", "Bob2")
        .set("age", 31)
        .upsert(&["id"])
        .await
        .unwrap();
    assert_eq!(updated, id);

    let user: User = orm::pool(p)
        .table("users")
        .filter("id", id)
        .fetch_one()
        .await
        .unwrap()
        .unwrap();
    assert_eq!(user.name, "Bob2");
    assert_eq!(user.age, 31);
}

async fn test_upsert_tx_impl(p: &orm::Pool) {
    let id = orm::pool(p)
        .transaction(async |tx| {
            tx.table("users")
                .set("name", "InTx")
                .set("age", 40)
                .upsert(&["id"])
                .await
        })
        .await
        .unwrap();
    assert!(id > 0);

    let count = orm::pool(p).table("users").count().await.unwrap();
    assert_eq!(count, 1);
}

async fn test_insert_ignore_impl(p: &orm::Pool) {
    let id = orm::pool(p)
        .table("users")
        .set("name", "Alice")
        .set("age", 20)
        .insert_ignore()
        .await
        .unwrap();
    assert!(id > 0);

    let ignored = orm::pool(p)
        .table("users")
        .set("id", id)
        .set("name", "Other")
        .set("age", 30)
        .insert_ignore()
        .await
        .unwrap();
    assert_eq!(ignored, 0);

    let count = orm::pool(p).table("users").count().await.unwrap();
    assert_eq!(count, 1);
}

// ─── Date/Time tests ────────────────────────────────────────────────

async fn test_date_insert_and_query_impl(p: &orm::Pool) {
    let date = NaiveDate::from_ymd_opt(2025, 6, 15).unwrap();
    let time = NaiveTime::from_hms_opt(14, 30, 0).unwrap();
    let created = NaiveDateTime::new(
        NaiveDate::from_ymd_opt(2025, 1, 1).unwrap(),
        NaiveTime::from_hms_opt(10, 0, 0).unwrap(),
    );

    let id = orm::pool(p)
        .table("events")
        .set("title", "Conference")
        .set("event_date", date)
        .set("event_time", time)
        .set("created_at", created)
        .insert()
        .await
        .unwrap();

    assert!(id > 0);

    let event: Event = orm::pool(p)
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

async fn test_date_filter_impl(p: &orm::Pool) {
    let dates = vec![
        NaiveDate::from_ymd_opt(2025, 1, 10).unwrap(),
        NaiveDate::from_ymd_opt(2025, 3, 20).unwrap(),
        NaiveDate::from_ymd_opt(2025, 6, 15).unwrap(),
    ];

    for (i, date) in dates.iter().enumerate() {
        let created = NaiveDateTime::new(*date, NaiveTime::from_hms_opt(9, 0, 0).unwrap());
        orm::pool(p)
            .table("events")
            .set("title", format!("Event{}", i + 1))
            .set("event_date", *date)
            .set("created_at", created)
            .insert()
            .await
            .unwrap();
    }

    // Filter by exact date
    let events: Vec<Event> = orm::pool(p)
        .table("events")
        .filter("event_date", NaiveDate::from_ymd_opt(2025, 3, 20).unwrap())
        .fetch_all()
        .await
        .unwrap();

    assert_eq!(events.len(), 1);
    assert_eq!(events[0].title, "Event2");

    // Filter by date range
    let cutoff = NaiveDate::from_ymd_opt(2025, 2, 1).unwrap();
    let events: Vec<Event> = orm::pool(p)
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

async fn test_datetime_filter_impl(p: &orm::Pool) {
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
        orm::pool(p)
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

    let events: Vec<Event> = orm::pool(p)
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

async fn test_optional_time_null_impl(p: &orm::Pool) {
    let date = NaiveDate::from_ymd_opt(2025, 7, 4).unwrap();
    let created = NaiveDateTime::new(date, NaiveTime::from_hms_opt(0, 0, 0).unwrap());

    // Insert without event_time (NULL)
    let time: Option<NaiveTime> = None;
    orm::pool(p)
        .table("events")
        .set("title", "NoTime")
        .set("event_date", date)
        .set("event_time", time)
        .set("created_at", created)
        .insert()
        .await
        .unwrap();

    // Insert with event_time
    orm::pool(p)
        .table("events")
        .set("title", "WithTime")
        .set("event_date", date)
        .set("event_time", NaiveTime::from_hms_opt(18, 0, 0).unwrap())
        .set("created_at", created)
        .insert()
        .await
        .unwrap();

    let null_time: Vec<Event> = orm::pool(p)
        .table("events")
        .filter_null("event_time")
        .fetch_all()
        .await
        .unwrap();
    assert_eq!(null_time.len(), 1);
    assert_eq!(null_time[0].title, "NoTime");
    assert_eq!(null_time[0].event_time, None);

    let has_time: Vec<Event> = orm::pool(p)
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

async fn test_update_date_impl(p: &orm::Pool) {
    let date = NaiveDate::from_ymd_opt(2025, 1, 1).unwrap();
    let created = NaiveDateTime::new(date, NaiveTime::from_hms_opt(0, 0, 0).unwrap());

    let id = orm::pool(p)
        .table("events")
        .set("title", "Original")
        .set("event_date", date)
        .set("created_at", created)
        .insert()
        .await
        .unwrap();

    let new_date = NaiveDate::from_ymd_opt(2025, 12, 25).unwrap();
    let affected = orm::pool(p)
        .table("events")
        .set("event_date", new_date)
        .filter("id", id)
        .update()
        .await
        .unwrap();

    assert_eq!(affected, 1);

    let event: Event = orm::pool(p)
        .table("events")
        .filter("id", id)
        .fetch_one::<Event>()
        .await
        .unwrap()
        .unwrap();

    assert_eq!(event.event_date, new_date);
}
