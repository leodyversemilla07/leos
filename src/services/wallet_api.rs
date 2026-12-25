use crate::support::wallet::{ids::new_id, money::Money, phone::PhoneNumber, pin::derive_secret};
use laravel::http::client::{Client, PendingRequest, reqwest};
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::{Value, json};

use crate::config::wallet::WalletConfig;
use crate::wallet::demo;

const PARTNER_KEY_HEADER: &str = "x-leos-partner-key";

pub(crate) struct WalletApi<'a> {
    request: PendingRequest,
    partner_key: Option<&'a str>,
}

impl<'a> WalletApi<'a> {
    pub(crate) fn new(config: &'a WalletConfig) -> Self {
        let client = Client::new().configure_transport(|transport| {
            // The partner header must not follow a redirect to another host...
            transport.redirect(reqwest::redirect::Policy::none())
        });

        Self {
            request: client.base_url(config.api_url.trim_end_matches('/')).accept_json(),
            partner_key: config.partner_key.as_deref(),
        }
    }

    pub(crate) async fn agents(&self) -> laravel::Result<Vec<Agent>> {
        let list: Agents = send(self.request.get("/v1/agents")).await?;
        Ok(list.agents)
    }

    pub(crate) async fn cash_in(&self, phone: &PhoneNumber, amount: Money, code: &str) -> laravel::Result<Voucher> {
        send(self.partner()?.post("/v1/partner/agents/cash-in").json(json!({
            "agent_code": code,
            "phone": phone.e164(),
            "amount": amount.to_string(),
        })))
        .await
    }

    pub(crate) async fn payouts(&self) -> laravel::Result<Vec<Payout>> {
        send(self.partner()?.get("/v1/partner/agents/payouts")).await
    }

    pub(crate) async fn pay_out(&self, reference: &str, code: &str) -> laravel::Result<Amount> {
        send(
            self.partner()?
                .post("/v1/partner/agents/payouts/confirm")
                .json(json!({ "reference": reference, "agent_code": code })),
        )
        .await
    }

    pub(crate) async fn confirm_topup(&self, reference: &str) -> laravel::Result<Amount> {
        send(
            self.partner()?
                .post("/v1/partner/bank/topups/{reference}/confirm")
                .url_parameters([("reference", reference)]),
        )
        .await
    }

    pub(crate) async fn login(&self, phone: &PhoneNumber, pin: &str) -> laravel::Result<DemoWallet> {
        let pin_secret = derive_secret(pin, demo::DEVICE_SECRET, demo::SALT)
            .map_err(|error| laravel::Error::msg(error.to_string()))?;

        let session: Session = send(self.request.post("/v1/auth/login").json(json!({
            "phone": phone.e164(),
            "pin_secret": pin_secret,
        })))
        .await?;

        Ok(DemoWallet {
            request: self.request.clone().token(session.access_token),
            pin_secret,
        })
    }

    pub(crate) async fn merchant(&self) -> laravel::Result<Merchant> {
        let list: Merchants = send(self.request.get("/v1/merchants")).await?;
        list.merchants
            .into_iter()
            .next()
            .ok_or_else(|| laravel::Error::msg("No merchants found. Seed the wallet database before running the demo."))
    }

    fn partner(&self) -> laravel::Result<PendingRequest> {
        let key = self
            .partner_key
            .ok_or_else(|| laravel::Error::msg("Set LEOS_PARTNER_KEY to use partner commands."))?;
        Ok(self.request.clone().header(PARTNER_KEY_HEADER, key))
    }
}

pub(crate) struct DemoWallet {
    request: PendingRequest,
    pin_secret: String,
}

impl DemoWallet {
    pub(crate) async fn balance(&self) -> laravel::Result<Balance> {
        send(self.request.get("/v1/wallet/balance")).await
    }

    pub(crate) async fn transfer(&self, to: &PhoneNumber, amount: Money) -> laravel::Result<Transaction> {
        send(self.request.post("/v1/transfers").json(json!({
            "to_phone": to.e164(),
            "amount": amount.to_string(),
            "pin_secret": self.pin_secret,
            "idempotency_key": new_id("cli"),
        })))
        .await
    }

    pub(crate) async fn topup(&self, amount: Money) -> laravel::Result<Reference> {
        send(
            self.request
                .post("/v1/topups")
                .json(json!({ "amount": amount.to_string() })),
        )
        .await
    }

    pub(crate) async fn pay_merchant(&self, merchant: &Merchant, amount: Money) -> laravel::Result<()> {
        let _: Transaction = send(self.request.post("/v1/merchants/pay").json(json!({
            "qr_payload": merchant.qr_payload,
            "amount": amount.to_string(),
            "idempotency_key": new_id("cli"),
            "pin_secret": self.pin_secret,
        })))
        .await?;
        Ok(())
    }

    pub(crate) async fn redeem(&self, voucher: &Voucher) -> laravel::Result<()> {
        let _: Value = send(self.request.post("/v1/agents/redeem").json(json!({
            "voucher_code": voucher.voucher_code,
        })))
        .await?;
        Ok(())
    }

    pub(crate) async fn cash_out(&self, amount: Money) -> laravel::Result<Reference> {
        send(self.request.post("/v1/agents/cash-out").json(json!({
            "amount": amount.to_string(),
            "idempotency_key": new_id("cli"),
            "pin_secret": self.pin_secret,
        })))
        .await
    }
}

async fn send<T: DeserializeOwned>(request: PendingRequest) -> laravel::Result<T> {
    let response = request.await?;
    if !response.successful() {
        let status = response.status();
        let body = response.json::<Value>().ok();
        let message = body
            .as_ref()
            .and_then(|body| body.pointer("/error/message").or_else(|| body.get("message")))
            .and_then(Value::as_str);
        return Err(laravel::Error::msg(match message {
            Some(message) => format!("Wallet API returned {status}: {message}"),
            None => format!("Wallet API returned {status}."),
        }));
    }

    response
        .json()
        .map_err(|_| laravel::Error::msg("The wallet API returned an unexpected response."))
}

#[derive(Deserialize)]
struct Agents {
    agents: Vec<Agent>,
}

#[derive(Deserialize)]
pub(crate) struct Agent {
    pub(crate) code: String,
    pub(crate) name: String,
    pub(crate) address: String,
}

#[derive(Deserialize)]
pub(crate) struct Voucher {
    pub(crate) voucher_code: String,
}

#[derive(Deserialize)]
pub(crate) struct Payout {
    pub(crate) reference: String,
    pub(crate) amount: String,
    pub(crate) customer_phone: String,
}

#[derive(Deserialize)]
pub(crate) struct Amount {
    pub(crate) amount: String,
}

#[derive(Deserialize)]
pub(crate) struct Balance {
    pub(crate) balance: String,
}

#[derive(Deserialize)]
pub(crate) struct Reference {
    pub(crate) reference: String,
}

#[derive(Deserialize)]
pub(crate) struct Transaction {
    pub(crate) amount: String,
    pub(crate) reference: String,
}

#[derive(Deserialize)]
struct Merchants {
    merchants: Vec<Merchant>,
}

#[derive(Deserialize)]
pub(crate) struct Merchant {
    pub(crate) name: String,
    qr_payload: String,
}

#[derive(Deserialize)]
struct Session {
    access_token: String,
}
