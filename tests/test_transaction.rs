// tests/test_transaction.rs
#![cfg(feature = "sqlite")]

mod helper;

#[cfg(test)]
mod tests {
    use crate::helper;
    use sqlx_orm as orm;
    use sqlx_orm::*;

    const SCHEMA: &[&str] = &[
        "CREATE TABLE users (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name TEXT NOT NULL,
            balance INTEGER NOT NULL
        )",
        "CREATE TABLE orders (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            user_id INTEGER NOT NULL,
            amount INTEGER NOT NULL
        )",
    ];

    /// Each test gets its own in-memory database. No shared state.
    async fn test_pool() -> Pool {
        helper::pool_with(SCHEMA).await
    }

    #[tokio::test]
    async fn test_transaction_commit() {
        let pool = test_pool().await;
        let user_id = orm::pool(&pool)
            .transaction(async |tx| {
                let id = tx
                    .table("users")
                    .set("name", "Alice")
                    .set("balance", 1000)
                    .insert()
                    .await?;

                tx.table("orders")
                    .set("user_id", id)
                    .set("amount", 100)
                    .insert()
                    .await?;

                Ok(id)
            })
            .await
            .unwrap();

        assert!(user_id > 0);

        #[derive(sqlx::FromRow)]
        struct User {
            #[allow(dead_code)]
            id: i64,
            name: String,
            balance: i64,
        }

        let user: Option<User> = orm::pool(&pool)
            .table("users")
            .filter("id", user_id)
            .fetch_one()
            .await
            .unwrap();

        assert!(user.is_some());
        let user = user.unwrap();
        assert_eq!(user.name, "Alice");
        assert_eq!(user.balance, 1000);

        #[derive(sqlx::FromRow)]
        struct Order {
            #[allow(dead_code)]
            user_id: i64,
            amount: i64,
        }

        let orders: Vec<Order> = orm::pool(&pool)
            .table("orders")
            .filter("user_id", user_id)
            .fetch_all()
            .await
            .unwrap();

        assert_eq!(orders.len(), 1);
        assert_eq!(orders[0].amount, 100);
    }

    #[tokio::test]
    async fn test_transaction_rollback() {
        let pool = test_pool().await;

        let result = orm::pool(&pool)
            .transaction(async |tx| {
                let id = tx
                    .table("users")
                    .set("name", "Bob")
                    .set("balance", 500)
                    .insert()
                    .await?;

                tx.table("non_existent_table")
                    .set("user_id", id)
                    .set("amount", 100)
                    .insert()
                    .await?;

                Ok(id)
            })
            .await;

        assert!(result.is_err());

        let count = orm::pool(&pool).table("users").count().await.unwrap();
        assert_eq!(count, 0);
    }

    #[tokio::test]
    async fn test_transaction_update() {
        let pool = test_pool().await;

        let user_id = orm::pool(&pool)
            .table("users")
            .set("name", "Charlie")
            .set("balance", 1000)
            .insert()
            .await
            .unwrap();

        orm::pool(&pool)
            .transaction(async |tx| {
                tx.table("users")
                    .filter("id", user_id)
                    .set("balance", 800)
                    .update()
                    .await?;

                tx.table("orders")
                    .set("user_id", user_id)
                    .set("amount", 200)
                    .insert()
                    .await?;

                Ok(())
            })
            .await
            .unwrap();

        #[derive(sqlx::FromRow)]
        struct User {
            balance: i64,
        }

        let user: Option<User> = orm::pool(&pool)
            .table("users")
            .filter("id", user_id)
            .fetch_one()
            .await
            .unwrap();

        assert_eq!(user.unwrap().balance, 800);
    }

    #[tokio::test]
    async fn test_transaction_constraint_violation() {
        let pool = test_pool().await;

        let user_id = orm::pool(&pool)
            .table("users")
            .set("name", "David")
            .set("balance", 1000)
            .insert()
            .await
            .unwrap();

        let result = orm::pool(&pool)
            .transaction(async |tx| {
                sqlx::query(sqlx::AssertSqlSafe(format!(
                    "INSERT INTO users (id, name, balance) VALUES ({}, 'Eve', 500)",
                    user_id
                )))
                .execute(&mut **tx.raw())
                .await?;

                tx.table("orders")
                    .set("user_id", user_id)
                    .set("amount", 100)
                    .insert()
                    .await?;

                Ok(())
            })
            .await;

        assert!(result.is_err());

        let count = orm::pool(&pool).table("users").count().await.unwrap();
        assert_eq!(count, 1);
    }

    /// The no-argument variants mirror `table()`: after one `set_global()`,
    /// `transaction` and `Tx::begin` use the global pool.
    #[tokio::test]
    async fn test_global_transaction() {
        let pool = test_pool().await;
        let _ = set_global(pool.clone());

        let user_id = transaction(async |tx| {
            let id = tx
                .table("users")
                .set("name", "Frank")
                .set("balance", 100)
                .insert()
                .await?;

            tx.table("orders")
                .set("user_id", id)
                .set("amount", 10)
                .insert()
                .await?;

            Ok(id)
        })
        .await
        .unwrap();

        assert_eq!(table("users").count().await.unwrap(), 1);
        assert_eq!(table("orders").count().await.unwrap(), 1);

        // Manual mode on the global pool, too.
        let mut tx = Tx::begin().await.unwrap();
        tx.table("users")
            .filter("id", user_id)
            .set("balance", 200)
            .update()
            .await
            .unwrap();
        tx.commit().await.unwrap();

        #[derive(sqlx::FromRow)]
        struct Balance {
            balance: i64,
        }

        let user: Option<Balance> = table("users")
            .filter("id", user_id)
            .fetch_one()
            .await
            .unwrap();

        assert_eq!(user.unwrap().balance, 200);
    }
}
