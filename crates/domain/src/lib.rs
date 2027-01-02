//! Domain layer for Creator OS: entities, value objects, rules, ports and domain errors.
//!
//! This crate must never depend on sqlx, tokio, tauri, reqwest, keyring, rmcp or other
//! infrastructure crates (docs/06 §5.1, M0-N-08).

pub mod acceptance;
pub mod account;
pub mod ai_provider;
pub mod ai_task;
pub mod asset;
pub mod asset_import;
pub mod experiments;
pub mod ops;
pub mod port;
pub mod prediction;
pub mod production;
pub mod project;
pub mod provider;
pub mod repository;
pub mod research;
pub mod scoring;
pub mod script;
pub mod skill;
pub mod status;
pub mod storyboard;
pub mod topic;
pub mod writeback;
