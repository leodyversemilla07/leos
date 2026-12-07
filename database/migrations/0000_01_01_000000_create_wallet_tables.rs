use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    let AnyTransaction::Postgres(tx) = tx else {
        return Err(laravel::Error::msg("The Leos wallet requires PostgreSQL"));
    };
    let mut db = tx.native().await?;

    let legacy: bool = sqlx::query_scalar(
        "SELECT EXISTS (
            SELECT 1 FROM information_schema.columns
            WHERE table_schema = current_schema() AND table_name = 'users'
              AND column_name = 'pin_verifier'
        ) AND EXISTS (
            SELECT 1 FROM information_schema.columns
            WHERE table_schema = current_schema() AND table_name = 'sessions'
              AND column_name = 'refresh_hash'
        )",
    )
    .fetch_one(&mut *db)
    .await?;

    if legacy {
        // PostgreSQL updates foreign keys on rename but keeps the old index names...
        sqlx::raw_sql(
            "ALTER TABLE users RENAME TO wallet_users;
             ALTER TABLE wallet_users RENAME CONSTRAINT users_pkey TO wallet_users_pkey;
             ALTER TABLE wallet_users RENAME CONSTRAINT users_phone_key TO wallet_users_phone_key;
             ALTER TABLE sessions RENAME TO wallet_sessions;
             ALTER TABLE wallet_sessions RENAME CONSTRAINT sessions_pkey TO wallet_sessions_pkey;",
        )
        .execute(&mut *db)
        .await?;
    } else {
        sqlx::raw_sql(include_str!("sql/leos_wallet.sql"))
            .execute(&mut *db)
            .await?;
    }

    Ok(())
}
