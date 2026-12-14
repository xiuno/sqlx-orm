//! 多语句脚本执行（`execute_script`）与错误里 SQL 截断的测试。
//!
//! cargo test --no-default-features --features sqlite --test test_sqlite_script
#![cfg(feature = "sqlite")]
use sqlx_orm as orm;

mod helper;

const TABLE: &str = "DROP TABLE IF EXISTS scripts;
CREATE TABLE scripts
(
    id   INTEGER NOT NULL PRIMARY KEY AUTOINCREMENT,
    name TEXT    NOT NULL DEFAULT ''
);";

async fn scripts_pool() -> orm::Pool {
    helper::pool_with(&[TABLE]).await
}

#[tokio::test]
async fn execute_script_runs_every_statement() {
    let pool = scripts_pool().await;

    // 一个脚本里三条语句，全部都要执行（不是只执行第一条）
    let rows = orm::pool(&pool)
        .execute_script(
            "
        INSERT INTO scripts (name) VALUES ('a');
        INSERT INTO scripts (name) VALUES ('b');
        INSERT INTO scripts (name) VALUES ('c');
        ",
        )
        .await
        .unwrap();

    assert_eq!(rows, 3);
    assert_eq!(orm::pool(&pool).table("scripts").count().await.unwrap(), 3);
}

#[tokio::test]
async fn execute_script_aborts_at_the_bad_statement() {
    let pool = scripts_pool().await;

    // 失败前已执行的语句会保留（脚本不是包在一个事务里的）
    let err = orm::pool(&pool)
        .execute_script(
            "INSERT INTO scripts (name) VALUES ('kept');
         INSERT INTO missing_table (x) VALUES (1);",
        )
        .await
        .unwrap_err();

    assert!(err.to_string().contains("missing_table"), "{err}");
    assert_eq!(orm::pool(&pool).table("scripts").count().await.unwrap(), 1);
}

#[tokio::test]
async fn long_script_error_keeps_sql_short() {
    let pool = scripts_pool().await;

    // 模拟真实的 manual/*.sql：几 KB 的脚本，最后一句写错
    let mut script = String::from("INSERT INTO scripts (name) VALUES ('ok');\n");
    for _ in 0..200 {
        script.push_str("-- padding padding padding padding padding padding padding padding\n");
    }
    script.push_str("INSERT INTO missing_table (x) VALUES (1);");

    assert!(script.chars().count() > 10_000);

    let err = orm::pool(&pool).execute_script(&script).await.unwrap_err();

    assert!(
        err.sql.chars().count() <= 500 + 32,
        "SQL in error should be truncated, got {} chars",
        err.sql.chars().count()
    );
    assert!(
        err.to_string().chars().count() < script.chars().count(),
        "Display should not dump the whole script"
    );
}

#[test]
fn error_without_sql_prints_cleanly() {
    // 不带 SQL 的错误（例如 migrate / 事务错误）不应该打印一个空的 "SQL: "
    let err = orm::SqlxOrmError::from(sqlx::Error::RowNotFound);
    let rendered = err.to_string();

    assert!(!rendered.contains("SQL:"), "{rendered}");
}
