//! CredentialStore 端口（W1-06 卡面白名单归属 infra-security）。
//!
//! docs/16 §4：Windows 使用凭据管理器（keyring 适配器），数据库只存
//! ai_credentials_refs 引用；只有 Provider Adapter 在发起模型请求前经本端口
//! 读取密钥，密钥只在内存中持有，不写回数据库、不进入 Prompt、不进入日志。
//!
//! 归属说明：M0-N-08 将业务端口归 domain；本端口是适配器层端口且本卡白名单
//! 限定 infra-security（domain 边界脚本同时禁止 keyring 出现在 domain 依赖中），
//! 故按卡面放在 infra-security。偏差已在交付反馈申报。

use crate::error::CredentialError;
use std::fmt;

/// 凭据条目状态（status 查询结果；不存在是正常状态而非错误）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CredentialStatus {
    /// 已配置；`updated_at` 为最近一次写入时间（UTC ISO-8601，可为空）。
    Configured {
        /// Latest write timestamp (UTC ISO-8601) when the backend records it.
        updated_at: Option<String>,
    },
    /// 未配置。
    NotConfigured,
}

/// 密钥载体：`Debug`/`Display` 永不暴露明文；明文只能经 [`SecretValue::expose`]
/// 显式取出（docs/16 §4.2：只有 Provider Adapter 发起请求前持有）。
#[derive(Clone, PartialEq, Eq)]
pub struct SecretValue {
    bytes: Vec<u8>,
}

impl SecretValue {
    /// 从字符串构造。
    pub fn from_string(secret: impl Into<String>) -> Self {
        Self {
            bytes: secret.into().into_bytes(),
        }
    }

    /// 从字节构造（密钥本质是字节序列）。
    pub fn from_bytes(bytes: Vec<u8>) -> Self {
        Self { bytes }
    }

    /// 显式取出明文；调用方负责不落日志/数据库/事件（docs/16 §4.2）。
    pub fn expose(&self) -> &[u8] {
        &self.bytes
    }

    /// 是否为空密钥。
    pub fn is_empty(&self) -> bool {
        self.bytes.is_empty()
    }
}

impl fmt::Debug for SecretValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SecretValue(REDACTED)")
    }
}

impl fmt::Display for SecretValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SecretValue(REDACTED)")
    }
}

/// 凭据引用：指向安全存储中的条目（对应 ai_credentials_refs.secure_storage_ref）。
/// 完整值不写入日志与界面（docs/16 §4.1）；`Debug`/`Display` 输出掩码形式。
#[derive(Clone, PartialEq, Eq)]
pub struct CredentialReference {
    value: String,
}

impl CredentialReference {
    /// 校验并构造引用（非空且不含控制字符）。
    pub fn new(value: impl Into<String>) -> Result<Self, CredentialError> {
        let value = value.into();
        if value.is_empty() || value.chars().any(char::is_control) {
            return Err(CredentialError::InvalidReference);
        }
        Ok(Self { value })
    }

    /// 完整引用值；仅限适配器内部与需要真实寻址的调用方使用。
    pub fn as_str(&self) -> &str {
        &self.value
    }

    /// 掩码形式：保留前 4 个字符，其余以 *** 代替。
    pub fn masked(&self) -> String {
        let prefix: String = self.value.chars().take(4).collect();
        format!("{prefix}***")
    }
}

impl fmt::Debug for CredentialReference {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.masked())
    }
}

impl fmt::Display for CredentialReference {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.masked())
    }
}

/// Credential storage 端口：set / get / delete / status（W1-06 验收口径）。
///
/// 实现约定：
/// - keyring 后端不可用时必须返回 [`CredentialError::Unavailable`] 明确错误，
///   不静默降级、不伪造成功；
/// - `get`/`delete` 对不存在的条目返回 [`CredentialError::NotFound`]；
/// - 任何实现不得把明文或完整引用写入错误、日志、数据库或事件。
pub trait CredentialStore: Send + Sync {
    /// 写入（或覆盖）一个凭据条目。
    fn set(
        &self,
        reference: &CredentialReference,
        secret: SecretValue,
    ) -> Result<(), CredentialError>;

    /// 读取凭据明文；仅 Provider Adapter 发起请求前调用（docs/16 §4.2）。
    fn get(&self, reference: &CredentialReference) -> Result<SecretValue, CredentialError>;

    /// 删除凭据条目（docs/16 §4.3：删除前由上层确认无引用与进行中任务）。
    fn delete(&self, reference: &CredentialReference) -> Result<(), CredentialError>;

    /// 查询条目状态（已配置/未配置）；后端不可用返回明确错误。
    fn status(&self, reference: &CredentialReference) -> Result<CredentialStatus, CredentialError>;
}
