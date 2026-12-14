
<div align="center">
<pre>
███████  ██████  ██      ██   ██       ██████  ██████  ███    ███
██      ██    ██ ██       ██ ██       ██    ██ ██   ██ ████  ████
███████ ██    ██ ██        ███   ████ ██    ██ ██████  ██ ████ ██
     ██ ██    ██ ██       ██ ██       ██    ██ ██   ██ ██  ██  ██
███████  ██████  ███████ ██   ██       ██████  ██   ██ ██      ██
              ██                                                  
</pre>
<h3>A small, readable ORM, based on sqlx.</h3>
<p>
    <a href="https://github.com/xiuno/sqlx-orm/blob/main/README.md">English</a>&nbsp;&nbsp;
    <a href="https://github.com/xiuno/sqlx-orm/blob/main/README-cn.md">简体中文</a>&nbsp;&nbsp;
</p>

[![crates.io](https://img.shields.io/crates/v/sqlx-orm.svg)](https://crates.io/crates/sqlx-orm)
[![docs.rs](https://docs.rs/sqlx-orm/badge.svg)](https://docs.rs/sqlx-orm)
[![Discord](https://img.shields.io/badge/Discord-Join-5865F2?logo=discord&logoColor=white)](https://discord.gg/WVbZw6MVn)

</div>

## 1. Introduction

### Why does this library exist?

When using `sqlx`, mixing SQL with Rust code makes the code feel scattered; with many columns, aligning `?` placeholders and variables by hand is painful. sqlx's compile-time checks also require a database connection or an offline cache (the `.sqlx` directory), which often complicates deployment, testing, and releases.

`sqlx-orm` lets you write `.set("column", value)` so each column and its value stay together.

I did not want a heavy ORM, because that adds a lot of learning cost. The core of this library is under 1,400 lines, which makes it easy to hand to an AI and is token-efficient.

It is a thin wrapper and extension around `sqlx`. The underlying `Pool`, `Row`, `Transaction`, and related types are sqlx type aliases, so all of sqlx's capabilities remain available. For model mapping, the only place where you still need sqlx directly is `#[derive(sqlx::FromRow)]` (the macro expands to `::sqlx::...` paths, so `sqlx` must still be a direct dependency). Migrations and other scenarios can also use sqlx APIs directly.

### Features

The API is intentionally short and consistent. Main features:

- ✅ Chainable API; no hand-written SQL, no extra blank lines, compact and readable code.
- ✅ Common CRUD methods: `insert()`, `insert_ignore()`, `update()`, `upsert()`, `delete()`, `fetch_one()`, `fetch_all()`, `count()`
- ✅ Filtering with time types: `NaiveDate`, `NaiveTime`, `NaiveDateTime`, `DateTime<Utc>`
- ✅ Filter operators: `=`, `>`, `<`, `>=`, `<=`, `IN`, `IS NULL`, `IS NOT NULL`
- ✅ Sorting and pagination: `filter()`, `filter_op()`, `filter_in()`, `filter_null()`, `filter_not_null()`, `filter_expr()`, `order_by()`, `limit()`, `offset()`
- ✅ Single- and multi-statement SQL: `execute()`, `execute_script()`
- ✅ Custom connection options: `orm::ConnectOptions`, `orm::PoolOptions`
- ✅ Transactions: `transaction()`, `orm::pool(&pool).transaction()`, `Tx`
- ✅ Parameter binding: `.set()` binds values through placeholders instead of concatenating strings
- ✅ Test coverage for the features above

`insert_ignore()` ignores primary-key / unique-key conflicts and returns `0`, leaving the existing row untouched. Other constraint errors (for example `NOT NULL`) are still returned as errors on every backend.

`insert()`, `insert_ignore()`, `upsert()` and `upsert_tx()` return the row id as `i64`.

## 2. Usage

### SQLite

Add both `sqlx` and `sqlx-orm`. Their versions are kept in lockstep: `sqlx-orm` 0.9.x targets sqlx 0.9.x, and 0.8.x targets sqlx 0.8.x. Upgrade both together, and make sure the build contains exactly one sqlx version — `cargo tree -i sqlx` should print a single 0.9.x tree, not one tree per version.

`sqlx-orm` 0.9 requires Rust 1.94 or newer, the MSRV of sqlx 0.9.

`sqlx-orm` has `sqlite`, `mysql`, and `postgres` backend features, but **only one backend can be enabled at a time**. `sqlite` is enabled by default. When using MySQL or PostgreSQL, you must also set `default-features = false`; otherwise the default `sqlite` feature and the target backend are enabled together, which fails to compile.

Cargo.toml:

```toml
[dependencies]
sqlx = "0.9"
sqlx-orm = { version = "0.9", features = ["sqlite"] }
tokio = { version = "1", features = ["full"] }
chrono = { version = "0.4", features = ["serde"] }
serde = { version = "1", features = ["derive"] }
```

main.rs:

```rust
use chrono::{DateTime, Duration, Utc};
use serde::Serialize;
use sqlx_orm as orm;

// This struct maps to the table; sqlx::FromRow handles the mapping.
#[derive(Debug, sqlx::FromRow, Serialize)]
struct User {
    pub id: i64,
    pub name: String,
    pub age: i32,
    pub email: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[tokio::main]
async fn main() -> Result<(), orm::SqlxOrmError> {
    // ------------------------------> Setup

    // Connect; the URL format is the same as in sqlx.
    let pool = orm::connect("sqlite::memory:").await?;

    // Set the global pool (optional). It may be called multiple times; the last call wins.
    orm::set_global(pool);

    // Execute one statement; use execute_script() for multiple statements.
    orm::execute(
        "CREATE TABLE users (
            id         INTEGER PRIMARY KEY AUTOINCREMENT,
            name       TEXT    NOT NULL,
            age        INTEGER NOT NULL,
            email      TEXT,
            created_at TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%f+00:00', 'now'))
        )",
    )
    .await?;

    // ------------------------------> Use it

    // Insert and return the generated primary key.
    let alice_id = orm::table("users")
        .set("name", "Alice")
        .set("age", 25)
        .set("email", "alice@example.com")
        .set("created_at", Utc::now())
        .insert()
        .await?;

    // Fetch one row, returning Option<T>.
    let _alice: Option<User> = orm::table("users")
        .filter("id", alice_id)
        .fetch_one()
        .await?;

    // Update and return the number of affected rows.
    let _affected_rows = orm::table("users")
        .set("age", 26)
        .filter("id", alice_id)
        .update()
        .await?;

    // Fetch a list.
    let _adults: Vec<User> = orm::table("users")
        .filter_op("age", ">=", 18)
        .order_by("age", "ASC")
        .limit(10)
        .fetch_all()
        .await?;

    // Transaction: commits on success, rolls back on error.
    let _user_id = orm::transaction(async |tx| {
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

    // Insert another user, then delete them.
    let bob_id = orm::table("users")
        .set("name", "Bob")
        .set("age", 40)
        .set("email", Option::<String>::None)
        .set("created_at", Utc::now())
        .insert()
        .await?;

    let _affected_rows = orm::table("users")
        .filter("id", bob_id)
        .delete()
        .await?;

    // Filter with a time value.
    let seven_days_ago = Utc::now() - Duration::days(7);
    let _affected_rows = orm::table("users")
        .filter_op("created_at", "<", seven_days_ago)
        .delete()
        .await?;

    Ok(())
}
```

### MySQL

After replacing the connection settings, the ORM calls are the same as in the SQLite example. The table DDL must use MySQL syntax (for example, `AUTO_INCREMENT` for auto-increment primary keys). `insert()`, `insert_ignore()`, `upsert()` and `upsert_tx()` return the generated id; MySQL's `LAST_INSERT_ID()` is `0` when you supply an explicit auto-increment value, so prefer letting MySQL generate ids.

**1. Add the dependency**

```toml
[dependencies]
sqlx = "0.9"
sqlx-orm = { version = "0.9", default-features = false, features = ["mysql"] }
tokio = { version = "1", features = ["full"] }
```

MySQL 8 authenticates with `caching_sha2_password` by default. Over a **non-TLS** connection sqlx has to encrypt the password with RSA. The `mysql` feature of `sqlx-orm` already enables sqlx's `mysql-rsa`, so this works out of the box; no extra feature on your own `sqlx` dependency is needed.

**2. Start MySQL (Docker)**

```bash
docker run -d \
  --name sqlx_orm_mysql \
  -e MYSQL_ROOT_PASSWORD=pass \
  -e MYSQL_DATABASE=test_sqlx_orm \
  -p 3306:3306 \
  mysql:8.0
```

**3. Connect and use it**

```rust
use sqlx_orm as orm;

#[tokio::main]
async fn main() -> Result<(), orm::SqlxOrmError> {
    let pool = orm::connect("mysql://root:pass@localhost/test_sqlx_orm").await?;
    orm::set_global(pool);

    // The remaining ORM calls are the same as in the SQLite example.
    // Set up your tables with MySQL DDL.
    Ok(())
}
```

---

### PostgreSQL

After replacing the connection settings, the ORM calls are the same as in the SQLite example. The table DDL must use PostgreSQL syntax. `insert()`, `insert_ignore()`, `upsert()` and `upsert_tx()` return the primary key as `i64`, so use `BIGSERIAL` for auto-increment primary keys; with `SERIAL` (INT4), you need to handle the `int4` to `i64` conversion yourself.

**1. Add the dependency**

```toml
[dependencies]
sqlx = "0.9"
sqlx-orm = { version = "0.9", default-features = false, features = ["postgres"] }
tokio = { version = "1", features = ["full"] }
```

**2. Start PostgreSQL (Docker)**

```bash
docker run -d \
  --name sqlx_orm_postgres \
  -e POSTGRES_PASSWORD=password \
  -e POSTGRES_DB=sqlx_orm_test \
  -p 5432:5432 \
  postgres:16
```

**3. Connect and use it**

```rust
use sqlx_orm as orm;

#[tokio::main]
async fn main() -> Result<(), orm::SqlxOrmError> {
    let pool = orm::connect("postgres://postgres:password@localhost:5432/sqlx_orm_test")
        .await?;
    orm::set_global(pool);

    // The remaining ORM calls are the same as in the SQLite example.
    // Set up your tables with PostgreSQL DDL.
    Ok(())
}
```

## 3. Advanced

The sections above cover most use cases. Continue reading if you need more customization.

### Custom pool

`sqlx-orm` re-exports sqlx's `ConnectOptions` and `PoolOptions`, so you can use the methods sqlx provides.

```rust
use std::str::FromStr;
use sqlx_orm as orm;

#[tokio::main]
async fn main() -> Result<(), orm::SqlxOrmError> {
    let opts = orm::ConnectOptions::from_str("sqlite://data/app.db")?
        .create_if_missing(true); // only available on SqliteConnectOptions

    let pool = orm::PoolOptions::new()
        .max_connections(5)
        .connect_with(opts)
        .await?;

    orm::set_global(pool);
    Ok(())
}
```

### Raw SQL and migrations

`sqlx-orm` provides `execute()` and `execute_script()` for single and multiple statements; the examples above demonstrate both. `execute_script()` does not wrap the script in a transaction; if the whole script needs to be atomic, add `BEGIN; ... COMMIT;` yourself.

`sqlx::migrate!()` works exactly as it does in sqlx. The pool it accepts is the pool produced by `sqlx-orm`. This is the design philosophy of `sqlx-orm`: extend sqlx rather than reinvent it.

```rust
use sqlx_orm as orm;

#[tokio::main]
async fn main() -> Result<(), sqlx::Error> {
    let pool = orm::connect("sqlite::memory:").await?;

    sqlx::migrate!("./migrations")
        .run(&pool) // use the pool produced by sqlx-orm directly
        .await?;

    Ok(())
}
```

### Explicit pool

Using `orm::set_global()` is recommended for convenience. It may be called multiple times; the last call wins. The previous pool is returned as `Option<Pool>`, so the caller can close it if needed. Queries and transactions that already started keep using the old pool and are not interrupted.

If you have multiple pools, `orm::pool(&pool)` binds every following operation to that pool, mirroring the global API:

```rust
use sqlx_orm as orm;

async fn examples(pool: &orm::Pool) -> Result<(), orm::SqlxOrmError> {
    let db = orm::pool(pool);

    let _count = db.table("users").count().await?;
    // For a single query, `Query::pool()` selects the pool mid-chain.
    let _count = orm::table("users").pool(pool).count().await?;

    db.execute("CREATE TABLE IF NOT EXISTS a (id INTEGER)").await?;

    db.execute_script(
        "CREATE TABLE IF NOT EXISTS b (id INTEGER);
         CREATE TABLE IF NOT EXISTS c (id INTEGER);",
    )
    .await?;

    let _id = db.transaction(async |tx| {
        tx.table("users").set("name", "Alice").insert().await
    })
    .await?;

    Ok(())
}
```

`orm::pool(&pool)` is the explicit-pool counterpart of `table`, `execute`, `execute_script` and `transaction`. The older `table_with()`, `execute_with()`, `execute_script_with()`, `transaction_with()` and `Tx::begin_with()` still work but are deprecated.

## 4. sqlx vs. sqlx-orm

### sqlx

With a few columns this is still acceptable. With many columns you end up with a wall of `?` placeholders, and aligning the variables by hand is painful. After formatting, the SQL also spreads across many lines, which lowers information density and makes the code harder to scan.

```rust
use sqlx::SqlitePool;

#[derive(Debug, sqlx::FromRow)]
struct User {
    id: i64,
    name: String,
    age: i32,
    email: Option<String>,
}

#[tokio::main]
async fn main() -> Result<(), sqlx::Error> {
    let pool = SqlitePool::connect("sqlite::memory:").await?;

    // Create the table
    sqlx::query(
        "CREATE TABLE users (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name TEXT NOT NULL,
            age INTEGER NOT NULL,
            email TEXT
        )"
    )
    .execute(&pool)
    .await?;

    // Insert
    sqlx::query("INSERT INTO users (name, age, email) VALUES (?, ?, ?)")
        .bind("Alice")
        .bind(25)
        .bind("alice@test.com")
        .execute(&pool)
        .await?;

    // Update
    sqlx::query("UPDATE users SET age = ? WHERE name = ?")
        .bind(26)
        .bind("Alice")
        .execute(&pool)
        .await?;

    // Query
    let _users: Vec<User> = sqlx::query_as::<_, User>(
        "SELECT * FROM users WHERE age > ? ORDER BY age ASC LIMIT 10",
    )
    .bind(20)
    .fetch_all(&pool)
    .await?;

    Ok(())
}
```

### sqlx-orm

The code is much cleaner.

```rust
use sqlx_orm as orm;

#[derive(Debug, sqlx::FromRow)]
struct User {
    id: i64,
    name: String,
    age: i32,
    email: Option<String>,
}

#[tokio::main]
async fn main() -> Result<(), orm::SqlxOrmError> {
    let pool = orm::connect("sqlite::memory:").await?;
    orm::set_global(pool);

    // Create the table
    orm::execute(
        "CREATE TABLE users (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name TEXT NOT NULL,
            age INTEGER NOT NULL,
            email TEXT
        )"
    )
    .await?;

    // Insert
    orm::table("users")
        .set("name", "Alice")
        .set("age", 25)
        .set("email", "alice@test.com")
        .insert()
        .await?;

    // Update
    orm::table("users")
        .set("age", 26)
        .filter("name", "Alice")
        .update()
        .await?;

    // Query
    let _users: Vec<User> = orm::table("users")
        .filter_op("age", ">", 20)
        .order_by("age", "ASC")
        .limit(10)
        .fetch_all()
        .await?;

    Ok(())
}
```

# License

MIT
