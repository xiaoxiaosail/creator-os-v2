//! Windows 凭据管理器（keyring）适配器入口 —— W1-06 依赖裁决后的占位。
//!
//! 裁决（2027-01-01，经用户转达 W0 结论）：`keyring` crate 依赖未获 W0 批准，
//! 本卡不引入该依赖，因此真实 OS 适配器暂不可链接。本模块提供稳定入口与
//! 明确的不可用错误：组合根调用 [`KeyringCredentialStore::try_new`] 时得到
//! [`CredentialError::Unavailable`]，不会伪造成功，也不会静默回退。
//! `keyring` 依赖获批后，在本模块内以真实后端替换 `try_new` 实现即可，
//! [`crate::port::CredentialStore`] 端口契约不变（遗留跟踪项见交付反馈）。

use domain::port::CredentialError;

/// keyring 后端不可用的静态原因（不含密钥、不含完整引用）。
pub const UNAVAILABLE_REASON: &str = "OS keyring backend is not linked in this build \
(keyring crate dependency pending W0 approval; see \
team/W1-平台底座工程师/feedback/W1-06-trial-glm53-flash.md)";

/// Windows Credential Manager 适配器入口（当前为占位实现）。
#[derive(Debug, Clone, Copy)]
pub struct KeyringCredentialStore {
    _private: (),
}

impl KeyringCredentialStore {
    /// 尝试构造 OS keyring 适配器；当前构建未链接 keyring 后端，
    /// 恒定返回明确的 [`CredentialError::Unavailable`]。
    pub fn try_new() -> Result<Self, CredentialError> {
        Err(CredentialError::Unavailable {
            reason: UNAVAILABLE_REASON.to_owned(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 占位入口的不可用分支：构造即返回明确错误（W1-06 验收口径）。
    #[test]
    fn try_new_returns_explicit_unavailable_error() {
        let error = KeyringCredentialStore::try_new().expect_err("backend not linked");
        assert_eq!(error.code(), "CREDENTIAL_STORE_UNAVAILABLE");
        let rendered = format!("{error}");
        assert!(rendered.contains("credential store unavailable"));
        assert!(!rendered.contains("sk-"), "no secret material in reason");
    }
}
