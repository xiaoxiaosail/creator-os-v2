//! Credential storage adapters for Creator OS (W1-06).
//!
//! 交付内容：
//! - [`port::CredentialStore`] 端口：set / get / delete / status；
//! - [`InMemoryCredentialStore`]：CI/测试内存 mock，含不可用模式；
//! - [`KeyringCredentialStore`]：Windows 凭据管理器适配器入口（keyring 依赖
//!   待 W0 批准，当前为占位并返回明确不可用错误）。
//!
//! 安全红线（docs/16 §4）：凭据明文不落数据库、日志、事件；完整
//! secure_storage_ref 不进日志与界面（引用以掩码形式渲染）。

mod error;
mod keyring;
mod memory;
mod port;

pub use error::CredentialError;
pub use keyring::{KeyringCredentialStore, UNAVAILABLE_REASON};
pub use memory::InMemoryCredentialStore;
pub use port::{CredentialReference, CredentialStatus, CredentialStore, SecretValue};
