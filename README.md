<p align="center"><a href="https://laravel.com" target="_blank"><img src="https://raw.githubusercontent.com/laravel/art/master/logo-lockup/5%20SVG/2%20CMYK/1%20Full%20Color/laravel-logolockup-cmyk-red.svg" width="400" alt="Laravel Logo"></a></p>

## Leos wallet

Leos is a simulated digital wallet, not a real-money service. The root Laravel
for Rust app serves the Inertia site at `/` and the same wallet API used by
Android, iOS, and the Laravel wallet commands at `/v1/*`. All Rust code lives
in the root package. The default `server` feature runs Laravel; the native
apps build the same package with `--no-default-features --features mobile` so
they use the shared wallet rules without linking Laravel or PostgreSQL.

### Run locally

Use Rust 1.99 or later, Node 24, and PostgreSQL. On a fresh checkout, copy
`.env.example` to `.env`, set `DATABASE_URL` to your PostgreSQL database, then run:

```sh
cargo run -- key:generate
cargo run -- migrate
npm ci
npm run build
cargo run
```

The example environment serves at `http://localhost:8080`. Check
`/health` for the wallet status or run `cargo run -- route:list` to see the routes.
To load the demo data into your local PostgreSQL database, run
`cargo run -- db:seed wallet` after migrating. Set `LEOS_DEV_MODE=true` locally
to receive demo OTPs and set `LEOS_PARTNER_KEY` for partner endpoints. Do not enable development OTPs or use
demo credentials on an exposed deployment.

### Use the wallet console commands

Run `cargo run -- list` and look for the `wallet:` commands that replace `leos-cli`.
They still use the HTTP API, so start a wallet server first. Set `LEOS_API_URL`
to override the default `http://127.0.0.1:8080`, and set `LEOS_PARTNER_KEY` to
match the server to run partner actions.

| Former `leos-cli` command | Laravel command (after `cargo run --`) |
|---|---|
| `agent list` | `wallet:agents` |
| `agent cash-in` | `wallet:cash-in --phone <number> --amount <amount>` |
| `agent payouts` | `wallet:payouts` |
| `agent pay` | `wallet:pay-out --reference <reference>` |
| `bank confirm` | `wallet:confirm-topup --reference <reference>` |
| `wallet balance` | `wallet:balance` |
| `wallet transfer` | `wallet:transfer --to <number> --amount <amount>` |
| `demo` | `wallet:demo` |

Bank confirmation uses the amount already stored for the reference.
The balance, transfer, and demo commands sign in to seeded demo wallets;
do not use them with real credentials.

### Upgrading from the standalone wallet server

Back up the existing PostgreSQL database and stop the old server before
switching. Set Laravel's `DATABASE_URL` to the old wallet database, then run
`cargo run -- migrate` (do not run `migrate:fresh`). The migration moves the old
`users` and `sessions` tables to `wallet_users` and `wallet_sessions` in place
to free those names for Laravel. Existing wallet data and references stay in
the same database. Map the old binding settings to `SERVER_HOST` and
`SERVER_PORT`, and set the same `LEOS_PARTNER_KEY` as your clients. Demo data is
now seeded explicitly rather than automatically at server startup.

### Build the native apps

See the [Android build guide](apps/android/README.md) and
[iOS build guide](apps/ios/README.md). The build steps package the root library
as `libleos_ffi.so` on Android or `libleos_ffi.a` on iOS.

### Test

```sh
cargo test --locked
cargo test --locked --no-default-features --features mobile
```

Framework tests need a PostgreSQL role with `CREATEDB` to create isolated test
databases. Set `LEOS_TEST_DATABASE_URL` to a separate disposable PostgreSQL
database to enable the wallet HTTP tests, which migrate and seed that database.

## About Laravel

Laravel for Rust is a full-stack web framework built for ambitious applications. We believe building software should be a productive, rewarding experience from day one. Laravel gives you everything you need out of the box by handling the foundational pieces of modern web development, such as:

- [Simple, fast routing engine](https://laravel.com/rust/docs/routing).
- Modern frontends in React or Vue with [Inertia](https://laravel.com/rust/docs/inertia).
- Expressive [request validation](https://laravel.com/rust/docs/validation).
- Multiple back-ends for [session](https://laravel.com/rust/docs/session) and [cache](https://laravel.com/rust/docs/cache) storage.
- Expressive, intuitive [database ORM](https://laravel.com/rust/docs/models).
- Database agnostic [schema migrations](https://laravel.com/rust/docs/migrations).
- [Robust background job processing](https://laravel.com/rust/docs/queues).
- [Concurrent task management](https://laravel.com/rust/docs/tasks).
- [Durable, fault-tolerant workflows](https://laravel.com/rust/docs/workflows).
- [Real-time event broadcasting](https://laravel.com/rust/docs/broadcasting).

Laravel is accessible, powerful, and provides tools required for large, robust applications.

## Learning Laravel

Laravel for Rust has extensive and thorough [documentation](https://laravel.com/rust/docs), making it a breeze to get started with the framework. If you're new to Laravel for Rust, start with the [installation guide](https://laravel.com/rust/docs/installation).

## Code of Conduct

In order to ensure that the Laravel community is welcoming to all, please review and abide by the [Code of Conduct](https://laravel.com/docs/contributions#code-of-conduct).

## Security Vulnerabilities

Please review [our security policy](https://github.com/laravel/rust/security/policy) on how to report security vulnerabilities.

## License

Laravel for Rust is open-sourced software licensed under the [MIT license](https://opensource.org/licenses/MIT).
