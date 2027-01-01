//! Credential storage adapters for Creator OS (W1-06).
//!
//! 整改 03（W10 意见）：CredentialStore 端口契约（trait、CredentialError、
//! SecretValue、CredentialReference、CredentialStatus）已下沉 domain
//! （`domain::port`，见 M0-N-08 与 docs/08 §6.1）；本 crate 仅作为适配器
//! 实现层，不再承载端口定义。
//!
//! 交付内容：
//! - [`InMemoryCredentialStore`]：CI/测试内存 mock（含不可用与锁中毒分支）；
//! - [`KeyringCredentialStore`]：Windows 凭据管理器适配器入口（keyring 依赖
//!   待 W0 批准，当前为占位并返回明确不可用错误）。
//!
//! 安全红线（docs/16 §4）：凭据明文不落数据库、日志、事件；完整
//! secure_storage_ref 不进日志与界面（引用以掩码形式渲染）。

mod keyring;
mod memory;

pub use domain::port::{
    CredentialError, CredentialReference, CredentialStatus, CredentialStore, SecretValue,
};
pub use keyring::{KeyringCredentialStore, UNAVAILABLE_REASON};
pub use memory::InMemoryCredentialStore;
