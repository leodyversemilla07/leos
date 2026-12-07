#![cfg(feature = "server")]

use laravel::foundation::ApplicationBuilder;
use laravel::http::{Method, client};
use laravel::testing::prelude::*;

const API: &str = "https://wallet.example";

fn command_config() -> ApplicationBuilder {
    app::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([("LEOS_API_URL", API), ("CACHE_STORE", "memory")])
}

fn commands() -> Application {
    command_config()
        .with_env("LEOS_PARTNER_KEY", "test-partner-key")
        .create()
}

fn without_partner_key() -> Application {
    command_config().with_env("LEOS_PARTNER_KEY", "").create()
}

#[laravel::test(app = commands)]
async fn cash_in_issues_a_voucher_through_the_partner_api(app: Application) {
    let http = client::fake()
        .with(
            "wallet.example/v1/partner/agents/cash-in",
            json!({"voucher_code": "CASH-123"}),
        )
        .prevent_stray_requests();

    app.command("wallet:cash-in --phone 09171234567 --amount 25")
        .await
        .assert_successful()
        .assert_output_contains("Voucher code: CASH-123");

    http.assert_sent(|request| {
        request.method() == Method::POST
            && request.url() == format!("{API}/v1/partner/agents/cash-in")
            && request.has_header("x-leos-partner-key", "test-partner-key")
            && request.data() == json!({"agent_code": "SMP-001", "phone": "+639171234567", "amount": "25.00"})
    });
}

#[laravel::test(app = commands)]
async fn a_rejected_payout_exits_without_claiming_it_was_paid(app: Application) {
    let http = client::fake()
        .with(
            "wallet.example/v1/partner/agents/payouts/confirm",
            client::response()
                .status(409)
                .json(json!({"error": {"message": "payout already paid"}})),
        )
        .prevent_stray_requests();

    app.command("wallet:pay-out --reference LEOS-123")
        .await
        .assert_failed()
        .assert_error_output_contains("payout already paid")
        .assert_output_missing("Paid");
    http.assert_sent_count(1);
}

#[laravel::test(app = without_partner_key)]
async fn partner_commands_require_an_explicit_key(app: Application) {
    let http = client::fake().prevent_stray_requests();

    app.command("wallet:payouts")
        .await
        .assert_failed()
        .assert_error_output_contains("Set LEOS_PARTNER_KEY");
    http.assert_nothing_sent();
}

#[laravel::test(app = commands)]
async fn bank_confirmation_displays_the_amount_returned_by_the_wallet(app: Application) {
    let http = client::fake()
        .with(
            "wallet.example/v1/partner/bank/topups/LEOS-123/confirm",
            json!({"amount": "75.00"}),
        )
        .prevent_stray_requests();

    app.command("wallet:confirm-topup --reference LEOS-123")
        .await
        .assert_successful()
        .assert_output_contains("Credited LC 75.00 for LEOS-123.");
    http.assert_sent(|request| {
        request.method() == Method::POST && request.has_header("x-leos-partner-key", "test-partner-key")
    });
}

#[laravel::test(app = commands)]
async fn demo_wallet_transfers_use_the_wallet_session_not_the_partner_key(app: Application) {
    let http = client::fake()
        .with(
            "wallet.example/v1/auth/login",
            json!({"access_token": "demo-access-token"}),
        )
        .with(
            "wallet.example/v1/transfers",
            json!({"reference": "LEOS-456", "amount": "20.00"}),
        )
        .prevent_stray_requests();

    app.command("wallet:transfer --to 09171234567 --amount 20")
        .await
        .assert_successful()
        .assert_output_contains("Reference: LEOS-456");
    http.assert_sent(|request| {
        request.url() == format!("{API}/v1/transfers")
            && request.has_header("authorization", "Bearer demo-access-token")
            && request.header("x-leos-partner-key").is_none()
            && request.data()["amount"] == "20.00"
            && request.data()["idempotency_key"]
                .as_str()
                .is_some_and(|key| !key.is_empty())
    });
}
