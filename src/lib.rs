pub mod support;

#[cfg(feature = "mobile")]
pub mod mobile;

#[cfg(feature = "server")]
mod app;
#[cfg(feature = "server")]
pub mod config;
#[cfg(feature = "server")]
mod console;
#[cfg(feature = "server")]
pub mod events;
#[cfg(feature = "server")]
pub mod http;
#[cfg(feature = "server")]
pub mod listeners;
#[cfg(feature = "server")]
pub mod models;
#[cfg(feature = "server")]
pub mod routes;
#[cfg(feature = "server")]
#[path = "../database/seeders/mod.rs"]
pub mod seeders;
#[cfg(feature = "server")]
mod services;
#[cfg(feature = "server")]
pub mod testing;
#[cfg(feature = "server")]
mod wallet;

#[cfg(feature = "server")]
pub use app::{configure, create};
