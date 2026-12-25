use laravel::db::{self, Transaction};

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {

    tx.schema()
        .create("wallet_users", |table| {
            table.string("id").primary();
            table.string("phone").unique();
            table.string("display_name").nullable();
            table.string("status").default("pending");
            table.text("pin_verifier");
            table.text("pin_salt");
            table.integer("failed_attempts").default(0);
            table.timestamp_tz("locked_until").nullable();
            table.timestamp_tz("created_at").use_current();
            table.timestamp_tz("updated_at").use_current();
        })
        .await?;

    tx.schema()
        .create("auth_challenges", |table| {
            table.string("id").primary();
            table.string("phone");
            table.string("code_hash");
            table.string("purpose");
            table.integer("attempts").default(0);
            table.timestamp_tz("expires_at");
            table.timestamp_tz("consumed_at").nullable();
            table.timestamp_tz("created_at").use_current();
            table.index("phone");
        })
        .await?;

    tx.schema()
        .create("wallet_sessions", |table| {
            table.string("id").primary();
            table.string("user_id");
            table.string("refresh_hash");
            table.string("device_label").nullable();
            table.timestamp_tz("expires_at");
            table.timestamp_tz("revoked_at").nullable();
            table.timestamp_tz("created_at").use_current();
            table.foreign(["user_id"])
                .references("wallet_users", ["id"])
                .cascade_on_delete();
            table.index("user_id");
        })
        .await?;

    tx.schema()
        .create("accounts", |table| {
            table.string("id").primary();
            table.string("kind");
            table.string("owner_user_id").nullable();
            table.timestamp_tz("created_at").use_current();
            table.foreign(["owner_user_id"])
                .references("wallet_users", ["id"])
                .cascade_on_delete();
            table.index("owner_user_id");
        })
        .await?;

    tx.schema()
        .create("journals", |table| {
            table.string("id").primary();
            table.string("tx_type");
            table.string("status");
            table.string("reference").unique();
            table.text("memo").nullable();
            table.jsonb("metadata").default(db::raw!("'{{}}'::jsonb"));
            table.timestamp_tz("created_at").use_current();
            table.index("created_at").name("journals_created_idx");
        })
        .await?;

    tx.schema()
        .create("postings", |table| {
            table.big_increments("id");
            table.string("journal_id");
            table.string("account_id");
            table.enumeration("direction", ["debit", "credit"]);
            table.big_integer("amount");
            table.timestamp_tz("created_at").use_current();
            table.foreign(["journal_id"])
                .references("journals", ["id"])
                .cascade_on_delete();
            table.foreign(["account_id"]).references("accounts", ["id"]);
            table.check("postings_amount_check", db::col("amount").gt(0));
            table.index("account_id");
            table.index("journal_id");
        })
        .await?;

    tx.schema()
        .create("account_balances", |table| {
            table.string("account_id").primary();
            table.big_integer("balance").default(0);
            table.boolean("allow_negative").default(false);
            table.timestamp_tz("updated_at").use_current();
            table.foreign(["account_id"]).references("accounts", ["id"]);
            table.check(
                "account_balances_balance_check",
                db::col("allow_negative").eq(true) | db::col("balance").ge(0),
            );
        })
        .await?;

    tx.schema()
        .create("idempotency_keys", |table| {
            table.string("key");
            table.string("user_id");
            table.string("endpoint");
            table.jsonb("response").nullable();
            table.timestamp_tz("created_at").use_current();
            table.primary(["user_id", "endpoint", "key"]);
            table.foreign(["user_id"])
                .references("wallet_users", ["id"])
                .cascade_on_delete();
        })
        .await?;

    tx.schema()
        .create("agents", |table| {
            table.string("id").primary();
            table.string("code").unique();
            table.string("name");
            table.string("address");
            table.big_integer("cash_balance").default(0);
            table.boolean("active").default(true);
            table.timestamp_tz("created_at").use_current();
            table.check("agents_cash_balance_check", db::col("cash_balance").ge(0));
        })
        .await?;

    tx.schema()
        .create("merchants", |table| {
            table.string("id").primary();
            table.string("name");
            table.string("city");
            table.text("qr_payload");
            table.boolean("active").default(true);
            table.timestamp_tz("created_at").use_current();
        })
        .await?;

    tx.schema()
        .create("topups", |table| {
            table.string("id").primary();
            table.string("user_id");
            table.string("reference").unique();
            table.big_integer("amount");
            table.string("status").default("pending");
            table.string("bank_code");
            table.timestamp_tz("expires_at");
            table.timestamp_tz("credited_at").nullable();
            table.timestamp_tz("created_at").use_current();
            table.foreign(["user_id"])
                .references("wallet_users", ["id"])
                .cascade_on_delete();
            table.check("topups_amount_check", db::col("amount").gt(0));
            table.index(["user_id", "created_at"]).name("topups_user_idx");
        })
        .await?;

    tx.schema()
        .create("vouchers", |table| {
            table.string("id").primary();
            table.string("agent_id");
            table.string("user_id").nullable();
            table.string("reference").unique();
            table.big_integer("amount");
            table.string("status").default("issued");
            table.timestamp_tz("redeemed_at").nullable();
            table.timestamp_tz("created_at").use_current();
            table.foreign(["agent_id"]).references("agents", ["id"]);
            table.foreign(["user_id"])
                .references("wallet_users", ["id"])
                .cascade_on_delete();
            table.check("vouchers_amount_check", db::col("amount").gt(0));
        })
        .await?;

    tx.schema()
        .create("payouts", |table| {
            table.string("id").primary();
            table.string("user_id");
            table.string("reference").unique();
            table.big_integer("amount");
            table.big_integer("fee").default(0);
            table.string("status").default("pending");
            table.string("agent_id").nullable();
            table.timestamp_tz("completed_at").nullable();
            table.timestamp_tz("created_at").use_current();
            table.foreign(["user_id"])
                .references("wallet_users", ["id"])
                .cascade_on_delete();
            table.foreign(["agent_id"]).references("agents", ["id"]);
            table.check("payouts_amount_check", db::col("amount").gt(0));
            table.index(["user_id", "created_at"]).name("payouts_user_idx");
        })
        .await?;

    tx.query(
        "INSERT INTO accounts (id, kind) VALUES
            ('cash:agents', 'agent_cash'),
            ('cash:bank', 'bank_funding'),
            ('fee:cash_out', 'platform_fee'),
            ('fee:transfer', 'platform_fee'),
            ('fee:merchant', 'platform_fee'),
            ('suspense:cash_out', 'suspense'),
            ('platform:capital', 'suspense'),
            ('merchant:settlement', 'merchant')",
    )
    .insert()
    .await?;

    Ok(())
}
