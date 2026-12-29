<p align="center">
  <img src="apps/android/app/src/main/res/mipmap-xxxhdpi/ic_launcher.png" alt="Leos wallet icon" width="96">
</p>

<h1 align="center">Leos</h1>

<p align="center">A simulated digital wallet built with Laravel for Rust, PostgreSQL, and a shared Rust core for Android and iOS.</p>

<p align="center">
  <a href="https://github.com/leodyversemilla07/leos/actions/workflows/ci.yml"><img src="https://github.com/leodyversemilla07/leos/actions/workflows/ci.yml/badge.svg?branch=main" alt="CI"></a>
</p>

> [!IMPORTANT]
> Leos uses **Leos Credits (LCO)**, an invented currency with no monetary value. No real money moves, and no bank, payment processor, or SMS gateway is connected.

## What it does

- Registers wallets, signs customers in, and serves balance and transaction history.
- Simulates transfers, merchant QR payments, bank top-ups, cash-in vouchers, and cash payouts.
- Records money movements as balanced double-entry journals in PostgreSQL, with idempotency for retry-safe operations.
- Shares wallet rules, PIN derivation, QR parsing, and an HTTP client with native Android and iOS apps.
- Includes Laravel console commands for local demo and partner operations.

## Run locally

You’ll need Rust **1.99+**, Node.js **24.x** with npm, and PostgreSQL. Create an empty database and a role that can create tables, then configure `.env`:

```sh
cp .env.example .env
```

Set `DATABASE_URL` to your PostgreSQL database. Build the frontend, migrate, and start the Laravel server:

```sh
cargo run -- key:generate
npm ci
npm run build
cargo run -- migrate
cargo run
```

The server listens at `http://localhost:8080`. Check it with:

```sh
curl -fsS http://localhost:8080/health
```

The wallet API is under `/v1/*`; `GET /v1/info` reports the simulation mode and currency. Run `cargo run -- route:list` to see all registered routes.

## Try the demo

For local partner flows, set a non-empty `LEOS_PARTNER_KEY` in `.env` before starting the server. In a second terminal, seed the demo data and run the end-to-end walkthrough:

```sh
cargo run -- db:seed wallet
cargo run -- wallet:demo
```

The demo uses Ana Reyes and Bello Santos, with the local-only six-digit demo PIN `482103`. Do not use demo credentials outside a local simulation. If you seeded the old demo accounts, use a fresh local database for the CLI demo; reseeding does not overwrite existing PINs.

Useful commands (run as `cargo run -- <command>`):

| Command | Purpose |
| --- | --- |
| `wallet:balance` | Show a seeded wallet’s balance |
| `wallet:transfer --to <phone> --amount <amount>` | Send a demo transfer |
| `wallet:agents` | List partner agents |
| `wallet:cash-in --phone <phone> --amount <amount>` | Issue a simulated cash-in voucher |
| `wallet:payouts` | List pending cash payouts |
| `wallet:pay-out --reference <reference>` | Confirm a cash payout |
| `wallet:confirm-topup --reference <reference>` | Confirm a simulated bank top-up |

Set `LEOS_DEV_MODE=true` only when locally testing registration or PIN reset; in that mode the development OTP is returned by the API. SMS delivery is not implemented.

## Mobile apps

Both native apps use the same Rust core, built with `--no-default-features --features mobile`.

- **[Android](apps/android/README.md):** Kotlin, Jetpack Compose, JNI, and an Android NDK build. Configure the server URL with `leos.api.baseUrl` in `apps/android/local.properties` or `LEOS_API_BASE_URL`.
- **[iOS](apps/ios/README.md):** SwiftUI and a C ABI bridge. The guide covers building the Rust library and wiring the sources into an Xcode target; the iOS app has not yet been compiled.

## Checks

```sh
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo test --no-default-features --features mobile
npm run types:check
npm run check
npm run build
```

The Laravel test suite needs PostgreSQL and a role with `CREATEDB` permission. Set `DATABASE_URL` to a test server/database and `LEOS_TEST_DATABASE_URL` to a separate disposable database for wallet flow and migration tests. The tests in `tests/wallet_flows.rs` skip when `LEOS_TEST_DATABASE_URL` is unset. Do not point test settings at a database containing data you need.

## Project layout

| Path | Purpose |
| --- | --- |
| `src/routes/`, `src/http/handlers/` | Web/API routes and request handlers |
| `src/wallet/`, `src/support/wallet/` | Wallet application logic and shared wallet types/rules |
| `database/migrations/`, `database/seeders/` | Schema migrations and local demo data |
| `src/mobile/`, `apps/android/`, `apps/ios/` | Shared Rust client/bridge and native apps |
| `resources/js/` | Inertia, React, and TypeScript frontend |
| `docs/` | [Architecture](docs/ARCHITECTURE.md) and [security notes](docs/SECURITY.md) |

> [!WARNING]
> The current wallet migration creates a fresh wallet schema; it does **not** import or rename tables from older standalone-wallet databases. Back up existing data and plan a separate migration before upgrading one of those databases.
