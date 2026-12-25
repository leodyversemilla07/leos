use laravel::prelude::*;
use serde_json::json;

use crate::http::handlers::wallet::{account, auth, cash, merchant, partner, topup, transfer};
use crate::support::wallet::currency::{LEOS_CREDITS, SIMULATION_BADGE, SIMULATION_NOTICE};

pub fn routes(route: &mut Router) {
    route.get("/health", health);
    route.prefix("/v1").group(|route| {
        route.get("/info", info);
        route.post("/auth/register/start", auth::start_registration);
        route.post("/auth/register/verify", auth::verify_registration);
        route.post("/auth/login", auth::login);
        route.post("/auth/pin/reset/start", auth::start_pin_reset);
        route.post("/auth/pin/reset/verify", auth::verify_pin_reset);
        route.post("/auth/refresh", auth::refresh);
        route.post("/auth/logout", auth::logout);
        route.get("/me", account::me);
        route.get("/wallet/balance", account::balance);
        route.get("/transactions", account::history);
        route.post("/transfers", transfer::transfer);
        route.get("/agents", cash::list_agents);
        route.post("/agents/cash-out", cash::cash_out);
        route.post("/agents/redeem", cash::redeem_voucher);
        route.get("/merchants", merchant::list_merchants);
        route.post("/merchants/pay", merchant::pay);
        route.post("/topups", topup::create_topup);
        route.get("/topups", topup::list_topups);
        route.post("/partner/agents/cash-in", partner::issue_cash_in);
        route.get("/partner/agents/payouts", partner::list_pending_payouts);
        route.post("/partner/agents/payouts/confirm", partner::confirm_payout);
        route.post("/partner/bank/topups/{reference}/confirm", partner::confirm_bank_topup);
    });
}

async fn health() -> Json<serde_json::Value> {
    Json(json!({
        "status": "ok",
        "service": "leos-server",
        "version": env!("CARGO_PKG_VERSION"),
        "mode": "simulation",
        "currency": LEOS_CREDITS.code,
        "notice": SIMULATION_NOTICE,
    }))
}

async fn info() -> Json<serde_json::Value> {
    Json(json!({
        "mode": "simulation",
        "notice": SIMULATION_NOTICE,
        "badge": SIMULATION_BADGE,
        "currency": {
            "code": LEOS_CREDITS.code,
            "name": LEOS_CREDITS.name,
            "symbol": LEOS_CREDITS.symbol,
        },
    }))
}
