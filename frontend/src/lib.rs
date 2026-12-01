#![recursion_limit = "512"]

pub mod admin;
pub mod api;
pub mod app;
pub mod bootstrap;
pub mod home;
pub mod i18n;
pub mod state;
pub mod ui;

#[cfg(feature = "hydrate")]
pub mod hydrate;

#[cfg(feature = "ssr")]
pub mod ssr;
