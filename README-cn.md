
<div align="center">
<pre>
███████  ██████  ██      ██   ██       ██████  ██████  ███    ███
██      ██    ██ ██       ██ ██       ██    ██ ██   ██ ████  ████
███████ ██    ██ ██        ███   ████ ██    ██ ██████  ██ ████ ██
     ██ ██    ██ ██       ██ ██       ██    ██ ██   ██ ██  ██  ██
███████  ██████  ███████ ██   ██       ██████  ██   ██ ██      ██
              ██                                                  
</pre>
<h3>一个轻量、易读的、基于 sqlx 的 ORM。</h3>
<p>
    <a href="https://github.com/xiuno/sqlx-orm/blob/main/README.md">English</a>&nbsp;&nbsp;
    <a href="https://github.com/xiuno/sqlx-orm/blob/main/README-cn.md">简体中文</a>&nbsp;&nbsp;
</p>

[![crates.io](https://img.shields.io/crates/v/sqlx-orm.svg)](https://crates.io/crates/sqlx-orm)
[![docs.rs](https://docs.rs/sqlx-orm/badge.svg)](https://docs.rs/sqlx-orm)
[![Discord](https://img.shields.io/badge/Discord-Join-5865F2?logo=discord&logoColor=white)](https://discord.gg/WVbZw6MVn)
</div>

# 一、简介
### 为什么会有这个库？

在使用 `sqlx` 时，SQL 与 Rust 代码混写会让代码显得零散；字段多的时候，手工对齐 `?` 和变量非常痛苦。`sqlx` 的编译期检查需要连接数据库或使用离线缓存（`.sqlx` 目录），在部署、测试、发布时也常常带来麻烦。

`sqlx-orm` 通过 `.set("column", value)` 让字段名和值成对出现，写起来更直观。

我不想做一个重度 ORM，那会增加大量学习成本。这个库的核心不到 1400 行，方便整体交给 AI 维护，也更省 Token。

它只是对 `sqlx` 的简单封装和扩展，底层的 `Pool`、`Row`、`Transaction` 等都是 `sqlx` 的类型别名，可以完整保留 `sqlx` 的能力。在模型映射上，唯一还需要直接使用 `sqlx` 的地方是 `#[derive(sqlx::FromRow)]`（这个宏会展开为 `::sqlx::...` 路径，所以 `sqlx` 仍需作为直接依赖）；migration 等场景也可以直接使用 sqlx 的 API。

### 目前实现了哪些功能？

API 命名尽量简短一致。主要功能：

- ✅ 链式操作，无需手写 SQL，没有多余的空行，代码紧凑清晰。
- ✅ 常用 CRUD：`insert()`, `insert_ignore()`, `update()`, `upsert()`, `delete()`, `fetch_one()`, `fetch_all()`, `count()`
- ✅ 支持时间类型过滤：`NaiveDate`, `NaiveTime`, `NaiveDateTime`, `DateTime<Utc>`
- ✅ 支持过滤：`=`, `>`, `<`, `>=`, `<=`, `IN`, `IS NULL`, `IS NOT NULL`
- ✅ 支持排序和分页：`filter()`, `filter_op()`, `filter_in()`, `filter_null()`, `filter_not_null()`, `filter_expr()`, `order_by()`, `limit()`, `offset()`
- ✅ 支持执行单条/多条 SQL：`execute()`, `execute_script()`
- ✅ 支持自定义连接参数：`orm::ConnectOptions`, `orm::PoolOptions`
- ✅ 支持事务：`transaction()`、`orm::pool(&pool).transaction()`、`Tx`
- ✅ 参数绑定：`.set()` 通过占位符绑定值，不做字符串拼接
- ✅ 各功能都有测试覆盖

`insert_ignore()` 只忽略主键/唯一键冲突并返回 `0`，原有行保持不变；其它约束错误（例如 `NOT NULL`）在三个后端上都会照常报错。

`insert()`、`insert_ignore()`、`upsert()` 和 `upsert_tx()` 都以 `i64` 返回行 id。

# 二、用法
### SQLite

同时引入 `sqlx` 和 `sqlx-orm`。两者版本保持同步：`sqlx-orm` 0.9.x 对应 sqlx 0.9.x，0.8.x 对应 sqlx 0.8.x。升级时两个一起改，并确认最终只链接了一份 sqlx —— `cargo tree -i sqlx` 应该只输出一个 0.9.x 的依赖树，而不是两个版本各一棵。

`sqlx-orm` 0.9 要求 Rust 1.94 或更高版本（即 sqlx 0.9 的 MSRV）。

`sqlx-orm` 的数据库后端 feature 有 `sqlite`、`mysql`、`postgres`，但**一次只能启用一个后端**。默认启用的是 `sqlite`；使用 MySQL 或 PostgreSQL 时必须加 `default-features = false`，否则默认的 `sqlite` 会和目标后端同时启用，导致编译失败。

Cargo.toml：

```toml
[dependencies]
sqlx = "0.9"
sqlx-orm = { version = "0.9", features = ["sqlite"] }
tokio = { version = "1", features = ["full"] }
chrono = { version = "0.4", features = ["serde"] }
serde = { version = "1", features = ["derive"] }
```

main.rs：

```rust
use chrono::{DateTime, Duration, Utc};
use serde::Serialize;
use sqlx_orm as orm;

// 这个结构体与表结构对应，使用 sqlx::FromRow 自动映射。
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
    // ------------------------------> 初始化

    // 连接；URL 格式与 sqlx 一致。
    let pool = orm::connect("sqlite::memory:").await?;

    // 设置全局连接池（可选）。可以多次调用，最后一次生效。
    orm::set_global(pool);

    // 执行单条 SQL；多条 SQL 使用 execute_script()。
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

    // ------------------------------> 开始使用

    // 插入数据，返回自增主键。
    let alice_id = orm::table("users")
        .set("name", "Alice")
        .set("age", 25)
        .set("email", "alice@example.com")
        .set("created_at", Utc::now())
        .insert()
        .await?;

    // 查询单条，返回 Option<T>。
    let _alice: Option<User> = orm::table("users")
        .filter("id", alice_id)
        .fetch_one()
        .await?;

    // 更新数据，返回影响的行数。
    let _affected_rows = orm::table("users")
        .set("age", 26)
        .filter("id", alice_id)
        .update()
        .await?;

    // 查询列表。
    let _adults: Vec<User> = orm::table("users")
        .filter_op("age", ">=", 18)
        .order_by("age", "ASC")
        .limit(10)
        .fetch_all()
        .await?;

    // 事务：成功自动提交，出错自动回滚。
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

    // 再插入一个用户，然后删除他。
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

    // 按时间类型过滤。
    let seven_days_ago = Utc::now() - Duration::days(7);
    let _affected_rows = orm::table("users")
        .filter_op("created_at", "<", seven_days_ago)
        .delete()
        .await?;

    Ok(())
}
```

### MySQL

连接方式替换后，ORM 的调用方式与 SQLite 一致；但建表 DDL 需要改成 MySQL 语法（例如自增主键使用 `AUTO_INCREMENT`）。`insert()`、`insert_ignore()`、`upsert()` 和 `upsert_tx()` 返回生成的行 id；如果你显式指定了自增值，MySQL 的 `LAST_INSERT_ID()` 会返回 `0`，所以建议让 MySQL 生成 id。

**1. 添加依赖**

```toml
[dependencies]
sqlx = "0.9"
sqlx-orm = { version = "0.9", default-features = false, features = ["mysql"] }
tokio = { version = "1", features = ["full"] }
```

MySQL 8 默认使用 `caching_sha2_password` 认证。在**非 TLS** 连接下，sqlx 需要用 RSA 加密密码；`sqlx-orm` 的 `mysql` feature 已经帮你打开了 sqlx 的 `mysql-rsa`，开箱即用，不需要再给自己的 `sqlx` 依赖加 feature。

**2. 启动 MySQL（Docker）**

```bash
docker run -d \
  --name sqlx_orm_mysql \
  -e MYSQL_ROOT_PASSWORD=pass \
  -e MYSQL_DATABASE=test_sqlx_orm \
  -p 3306:3306 \
  mysql:8.0
```

**3. 连接并使用**

```rust
use sqlx_orm as orm;

#[tokio::main]
async fn main() -> Result<(), orm::SqlxOrmError> {
    let pool = orm::connect("mysql://root:pass@localhost/test_sqlx_orm").await?;
    orm::set_global(pool);

    // 其余 ORM 调用与 SQLite 示例相同，按 MySQL 语法建表即可。
    Ok(())
}
```

---

### PostgreSQL

连接方式替换后，ORM 的调用方式与 SQLite 一致；但建表 DDL 需要改成 PostgreSQL 语法。`insert()`、`insert_ignore()`、`upsert()` 和 `upsert_tx()` 都以 `i64` 返回主键，因此自增主键建议使用 `BIGSERIAL`；如果使用 `SERIAL`（INT4），需要自行处理 `int4` 到 `i64` 的转换。

**1. 添加依赖**

```toml
[dependencies]
sqlx = "0.9"
sqlx-orm = { version = "0.9", default-features = false, features = ["postgres"] }
tokio = { version = "1", features = ["full"] }
```

**2. 启动 PostgreSQL（Docker）**

```bash
docker run -d \
  --name sqlx_orm_postgres \
  -e POSTGRES_PASSWORD=password \
  -e POSTGRES_DB=sqlx_orm_test \
  -p 5432:5432 \
  postgres:16
```

**3. 连接并使用**

```rust
use sqlx_orm as orm;

#[tokio::main]
async fn main() -> Result<(), orm::SqlxOrmError> {
    let pool = orm::connect("postgres://postgres:password@localhost:5432/sqlx_orm_test")
        .await?;
    orm::set_global(pool);

    // 其余 ORM 调用与 SQLite 示例相同，按 PostgreSQL 语法建表即可。
    Ok(())
}
```

# 三、进阶篇

上面的内容通常已经覆盖绝大多数场景。如果需要定制化配置，可以继续看下面的内容。

### 自定义连接池

`sqlx-orm` 封装了 sqlx 的 `ConnectOptions` 和 `PoolOptions`，可以直接使用 sqlx 提供的方法进行设置。

```rust
use std::str::FromStr;
use sqlx_orm as orm;

#[tokio::main]
async fn main() -> Result<(), orm::SqlxOrmError> {
    let opts = orm::ConnectOptions::from_str("sqlite://data/app.db")?
        .create_if_missing(true); // 仅 SqliteConnectOptions 提供

    let pool = orm::PoolOptions::new()
        .max_connections(5)
        .connect_with(opts)
        .await?;

    orm::set_global(pool);
    Ok(())
}
```

### 执行 SQL 与 Migration

`sqlx-orm` 提供了 `execute()` 和 `execute_script()` 来执行单条和多条 SQL，上面的例子已经演示过。`execute_script()` 不会自动包裹事务；如果整个脚本需要原子性，请在脚本中自行加上 `BEGIN; ... COMMIT;`。

这里主要说明 `sqlx::migrate!()`：它的用法与 sqlx 完全一致，接受的 pool 就是 `sqlx-orm` 中生成的 pool。这也是 `sqlx-orm` 的设计哲学：扩展 sqlx，而不是重复造轮子。

```rust
use sqlx_orm as orm;

#[tokio::main]
async fn main() -> Result<(), sqlx::Error> {
    let pool = orm::connect("sqlite::memory:").await?;

    sqlx::migrate!("./migrations")
        .run(&pool) // 直接使用 sqlx-orm 生成的 pool
        .await?;

    Ok(())
}
```

### 指定 pool

推荐使用 `orm::set_global()` 来简化代码。它可以多次调用，以最后一次为准；旧 pool 会作为 `Option<Pool>` 返回，调用方可以自行关闭。已经开始的查询/事务仍使用旧 pool，不会被中断。

如果你有多个连接池，用 `orm::pool(&pool)` 把后续操作都绑定到这个 pool，写法和全局 API 一一对应：

```rust
use sqlx_orm as orm;

async fn examples(pool: &orm::Pool) -> Result<(), orm::SqlxOrmError> {
    let db = orm::pool(pool);

    let _count = db.table("users").count().await?;
    // 单条查询也可以中途用 Query::pool() 指定 pool。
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

`orm::pool(&pool)` 是 `table`、`execute`、`execute_script`、`transaction` 的显式 pool 版本。旧的 `table_with()`、`execute_with()`、`execute_script_with()`、`transaction_with()` 和 `Tx::begin_with()` 仍然可用，但已标记为 deprecated。

# 四、sqlx 和 sqlx-orm 风格对比

### sqlx

字段较少时还可以接受；字段多的时候会出现大量 `?`，手工对齐变量很痛苦。IDE 格式化后，SQL 换行还会产生大量空行，信息密度低，不利于阅读。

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

    // 建表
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

    // 插入
    sqlx::query("INSERT INTO users (name, age, email) VALUES (?, ?, ?)")
        .bind("Alice")
        .bind(25)
        .bind("alice@test.com")
        .execute(&pool)
        .await?;

    // 更新
    sqlx::query("UPDATE users SET age = ? WHERE name = ?")
        .bind(26)
        .bind("Alice")
        .execute(&pool)
        .await?;

    // 查询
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

代码干净了很多。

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

    // 建表
    orm::execute(
        "CREATE TABLE users (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name TEXT NOT NULL,
            age INTEGER NOT NULL,
            email TEXT
        )"
    )
    .await?;

    // 插入
    orm::table("users")
        .set("name", "Alice")
        .set("age", 25)
        .set("email", "alice@test.com")
        .insert()
        .await?;

    // 更新
    orm::table("users")
        .set("age", 26)
        .filter("name", "Alice")
        .update()
        .await?;

    // 查询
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
