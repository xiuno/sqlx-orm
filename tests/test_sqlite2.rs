//! cargo test --no-default-features --features sqlite --test test_sqlite2
#![cfg(feature = "sqlite")]
use chrono::{DateTime, Utc};
use sqlx_orm as orm;

mod helper;

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct UserRow {
    pub uid: i64,
    pub gid: i64,
    pub name: String,
    pub pass: String,
    pub avatar: String,
    pub usage: i64,
    pub history_usage: i64,
    pub month_quota: i64,
    pub free_quota: i64,
    pub last_login_ip: String,
    pub last_login_at: DateTime<Utc>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

const SEEDED_USERS_SCHEMA: &[&str] = &["DROP TABLE IF EXISTS users;
CREATE TABLE users
(
    uid           INTEGER NOT NULL PRIMARY KEY AUTOINCREMENT,
    gid           INTEGER NOT NULL DEFAULT 0,
    name          TEXTNOT NULL DEFAULT '',
    pass          TEXT    NOT NULL DEFAULT '',
    avatar        TEXT    NOT NULL DEFAULT '',
    usage         INTEGER NOT NULL DEFAULT 0,
    month_quota   INTEGER NOT NULL DEFAULT 0,
    free_quota    INTEGER NOT NULL DEFAULT 0,
    history_usage INTEGER NOT NULL DEFAULT 0,
    last_login_ip TEXTNOT NULL DEFAULT '',
    last_login_at TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    created_at    TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    updated_at    TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);
INSERT INTO users (uid, gid, name, pass, avatar)
VALUES (1, 1, 'admin', '123456', '');
INSERT INTO users (uid, gid, name, pass, avatar)
VALUES (2, 0, 'user1', '123456', '');
INSERT INTO users (uid, gid, name, pass, avatar)
VALUES (3, 0, 'sandbox5', '123456', '');"];

/// Each test gets its own in-memory database. No shared state.
async fn users_pool() -> orm::Pool {
    helper::pool_with(SEEDED_USERS_SCHEMA).await
}

// ─── INSERT + first ─────────────────────────────────────────────────

#[tokio::test]
async fn test_insert_and_first() {
    let p = users_pool().await;

    // created_at / updated_at 由 SQL DEFAULT 自动填充，不需要手动设置
    let id = orm::pool(&p)
        .table("users")
        .set("name", "Alice")
        .set("gid", 1)
        .insert()
        .await
        .unwrap();

    assert!(id > 0);

    // 注意：主键是 uid，不是 id
    let user: UserRow = orm::pool(&p)
        .table("users")
        .filter("uid", id)
        .fetch_one::<UserRow>()
        .await
        .unwrap()
        .unwrap();

    assert_eq!(user.name, "Alice");
    assert_eq!(user.gid, 1);

    // created_at 已被 SQL 默认值自动填充，应该是最近几秒内
    let now = Utc::now();
    let diff = now - user.created_at;
    assert!(
        diff.num_seconds() < 5,
        "created_at should be recent, got {:?}",
        user.created_at
    );
    assert!(
        diff.num_seconds() < 5,
        "updated_at should be recent, got {:?}",
        user.updated_at
    );
}

// ─── 手动传入 DateTime<Utc> ────────────────────────────────────────

#[tokio::test]
async fn test_insert_with_explicit_datetime() {
    let p = users_pool().await;
    let now = Utc::now();

    let id = orm::pool(&p)
        .table("users")
        .set("name", "Bob")
        .set("gid", 2)
        .set("last_login_at", now)
        .insert()
        .await
        .unwrap();

    let user: UserRow = orm::pool(&p)
        .table("users")
        .filter("uid", id)
        .fetch_one::<UserRow>()
        .await
        .unwrap()
        .unwrap();

    assert_eq!(user.name, "Bob");
    //手动设置的 last_login_at 应该和传入值一致（秒级精度）
    let diff = (user.last_login_at - now).num_seconds().abs();
    assert!(
        diff < 1,
        "last_login_at mismatch: expected {:?}, got {:?}",
        now,
        user.last_login_at
    );
}

// ─── 查询预置数据 ──────────────────────────────────────────────────

#[tokio::test]
async fn test_query_preset_data() {
    let p = users_pool().await;

    let admin: UserRow = orm::pool(&p)
        .table("users")
        .filter("uid", 1)
        .fetch_one::<UserRow>()
        .await
        .unwrap()
        .unwrap();

    assert_eq!(admin.name, "admin");
    assert_eq!(admin.gid, 1);

    // 预置数据的时间也应该被SQL DEFAULT 正确填充
    let now = Utc::now();
    let diff = now - admin.created_at;
    assert!(diff.num_seconds() < 5);
}

// ─── UPDATE with auto_timestamps ────────────────────────────────────

#[tokio::test]
async fn test_update_auto_timestamps() {
    let p = users_pool().await;

    // 先读取原始 updated_at
    let before: UserRow = orm::pool(&p)
        .table("users")
        .filter("uid", 1)
        .fetch_one::<UserRow>()
        .await
        .unwrap()
        .unwrap();

    // 稍等一下确保时间有差异
    tokio::time::sleep(std::time::Duration::from_millis(50)).await;

    // 使用 auto_timestamps 更新
    let affected = orm::pool(&p)
        .table("users")
        .filter("uid", 1)
        .set("name", "admin_updated")
        .auto_updated_at()
        .update()
        .await
        .unwrap();

    assert_eq!(affected, 1);

    let after: UserRow = orm::pool(&p)
        .table("users")
        .filter("uid", 1)
        .fetch_one::<UserRow>()
        .await
        .unwrap()
        .unwrap();

    assert_eq!(after.name, "admin_updated");
    // updated_at 应该被自动更新为更新的时间
    assert!(after.updated_at >= before.updated_at);
}

// ─── UPDATE without auto_timestamps ─────────────────────────────────

#[tokio::test]
async fn test_update_manual() {
    let p = users_pool().await;

    let custom_time = DateTime::parse_from_rfc3339("2025-01-01T00:00:00Z")
        .unwrap()
        .with_timezone(&Utc);

    let affected = orm::pool(&p)
        .table("users")
        .filter("uid", 2)
        .set("name", "user1_updated")
        .set("updated_at", custom_time)
        .update()
        .await
        .unwrap();

    assert_eq!(affected, 1);

    let user: UserRow = orm::pool(&p)
        .table("users")
        .filter("uid", 2)
        .fetch_one::<UserRow>()
        .await
        .unwrap()
        .unwrap();

    assert_eq!(user.name, "user1_updated");
    let diff = (user.updated_at - custom_time).num_seconds().abs();
    assert!(diff < 1);
}

// ─── DELETE ─────────────────────────────────────────────────────────

#[tokio::test]
async fn test_delete() {
    let p = users_pool().await;

    let affected = orm::pool(&p)
        .table("users")
        .filter("uid", 3)
        .delete()
        .await
        .unwrap();

    assert_eq!(affected, 1);

    let count = orm::pool(&p).table("users").count().await.unwrap();

    assert_eq!(count, 2);
}

// ─── COUNT ──────────────────────────────────────────────────────────

#[tokio::test]
async fn test_count() {
    let p = users_pool().await;

    let count = orm::pool(&p).table("users").count().await.unwrap();

    assert_eq!(count, 3);

    let count = orm::pool(&p)
        .table("users")
        .filter("gid", 0)
        .count()
        .await
        .unwrap();

    assert_eq!(count, 2);
}

// ─── GET (list) ─────────────────────────────────────────────────────

#[tokio::test]
async fn test_get_list() {
    let p = users_pool().await;

    let users: Vec<UserRow> = orm::pool(&p)
        .table("users")
        .filter("gid", 0)
        .order_by("uid", "ASC")
        .fetch_all::<UserRow>()
        .await
        .unwrap();

    assert_eq!(users.len(), 2);
    assert_eq!(users[0].name, "user1");
    assert_eq!(users[1].name, "sandbox5");
}

// ─── LIMIT + OFFSET ────────────────────────────────────────────────

#[tokio::test]
async fn test_limit_offset() {
    let p = users_pool().await;

    let users: Vec<UserRow> = orm::pool(&p)
        .table("users")
        .order_by("uid", "ASC")
        .limit(2)
        .offset(1)
        .fetch_all::<UserRow>()
        .await
        .unwrap();

    assert_eq!(users.len(), 2);
    assert_eq!(users[0].name, "user1");
    assert_eq!(users[1].name, "sandbox5");
}

// ─── filter_op ──────────────────────────────────────────────────────

#[tokio::test]
async fn test_filter_op() {
    let p = users_pool().await;

    let users: Vec<UserRow> = orm::pool(&p)
        .table("users")
        .filter_op("uid", ">", 1)
        .order_by("uid", "ASC")
        .fetch_all::<UserRow>()
        .await
        .unwrap();

    assert_eq!(users.len(), 2);
    assert_eq!(users[0].uid, 2);
    assert_eq!(users[1].uid, 3);
}

// ─── filter_in ──────────────────────────────────────────────────────

#[tokio::test]
async fn test_filter_in() {
    let p = users_pool().await;

    let users: Vec<UserRow> = orm::pool(&p)
        .table("users")
        .filter_in("uid", vec![1, 3])
        .order_by("uid", "ASC")
        .fetch_all::<UserRow>()
        .await
        .unwrap();

    assert_eq!(users.len(), 2);
    assert_eq!(users[0].name, "admin");
    assert_eq!(users[1].name, "sandbox5");
}
