#![cfg(feature = "server")]

use laravel::testing::prelude::*;

#[laravel::test]
async fn the_api_reports_laravels_version(app: Application) {
    app.get("/api/version")
        .await
        .assert_ok()
        .assert_json(json!({ "laravel": laravel::VERSION }));
}

#[laravel::test]
async fn wallet_clients_keep_their_existing_public_urls(app: Application) {
    app.get("/health")
        .await
        .assert_ok()
        .assert_json(json!({"status": "ok", "service": "leos-server", "mode": "simulation"}));

    app.get("/v1/info")
        .await
        .assert_ok()
        .assert_json(json!({"mode": "simulation", "currency": {"code": "LCO"}}));

    app.get("/v1/wallet/balance")
        .await
        .assert_status(401)
        .assert_json(json!({"error": {"code": "unauthorized", "retryable": false}}));
}
