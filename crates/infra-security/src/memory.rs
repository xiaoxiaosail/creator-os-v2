//! CI/测试用内存凭据存储（W1-06：CI 使用内存 mock；同时用于不可用分支测试）。
//!
//! 仅用于 CI 与本地测试；生产组合根在 keyring 依赖获批后装配真实 OS 适配器。

use crate::error::CredentialError;
use crate::port::{CredentialReference, CredentialStatus, CredentialStore, SecretValue};
use shared::time::current_timestamp_iso;
use std::collections::HashMap;
use std::sync::Mutex;

#[derive(Debug, Clone)]
struct StoredEntry {
    secret: SecretValue,
    updated_at: String,
}

/// 内存凭据存储。可显式置为「不可用」模式，用于验证 keyring 不可用分支的
/// 明确错误契约（W1-06 验收：keyring 不可用时返回明确错误）。
pub struct InMemoryCredentialStore {
    entries: Mutex<HashMap<String, StoredEntry>>,
    unavailable: Option<String>,
}

impl InMemoryCredentialStore {
    /// 可用的空存储。
    pub fn new() -> Self {
        Self {
            entries: Mutex::new(HashMap::new()),
            unavailable: None,
        }
    }

    /// 不可用模式（模拟 OS keyring 缺失）；`reason` 为静态描述，不含密钥。
    pub fn unavailable(reason: impl Into<String>) -> Self {
        Self {
            entries: Mutex::new(HashMap::new()),
            unavailable: Some(reason.into()),
        }
    }

    fn ensure_available(&self) -> Result<(), CredentialError> {
        match &self.unavailable {
            Some(reason) => Err(CredentialError::Unavailable {
                reason: reason.clone(),
            }),
            None => Ok(()),
        }
    }
}

impl Default for InMemoryCredentialStore {
    fn default() -> Self {
        Self::new()
    }
}

impl CredentialStore for InMemoryCredentialStore {
    fn set(
        &self,
        reference: &CredentialReference,
        secret: SecretValue,
    ) -> Result<(), CredentialError> {
        self.ensure_available()?;
        let mut entries = self.entries.lock().expect("credential map lock");
        entries.insert(
            reference.as_str().to_owned(),
            StoredEntry {
                secret,
                updated_at: current_timestamp_iso(),
            },
        );
        Ok(())
    }

    fn get(&self, reference: &CredentialReference) -> Result<SecretValue, CredentialError> {
        self.ensure_available()?;
        let entries = self.entries.lock().expect("credential map lock");
        entries
            .get(reference.as_str())
            .map(|entry| entry.secret.clone())
            .ok_or(CredentialError::NotFound)
    }

    fn delete(&self, reference: &CredentialReference) -> Result<(), CredentialError> {
        self.ensure_available()?;
        let mut entries = self.entries.lock().expect("credential map lock");
        entries
            .remove(reference.as_str())
            .map(|_| ())
            .ok_or(CredentialError::NotFound)
    }

    fn status(&self, reference: &CredentialReference) -> Result<CredentialStatus, CredentialError> {
        self.ensure_available()?;
        let entries = self.entries.lock().expect("credential map lock");
        Ok(match entries.get(reference.as_str()) {
            Some(entry) => CredentialStatus::Configured {
                updated_at: Some(entry.updated_at.clone()),
            },
            None => CredentialStatus::NotConfigured,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::CredentialError;

    const REF: &str = "creator-os/ai/openai/main-key";
    const SECRET: &str = "sk-test-1234567890abcdef-SECRET";

    fn reference() -> CredentialReference {
        CredentialReference::new(REF).expect("valid reference")
    }

    #[test]
    fn set_get_roundtrip_returns_original_secret() {
        let store = InMemoryCredentialStore::new();
        store
            .set(&reference(), SecretValue::from_string(SECRET))
            .expect("set credential");
        let loaded = store.get(&reference()).expect("get credential");
        assert_eq!(loaded.expose(), SECRET.as_bytes());
    }

    #[test]
    fn set_overwrites_existing_entry() {
        let store = InMemoryCredentialStore::new();
        store
            .set(&reference(), SecretValue::from_string("first"))
            .unwrap();
        store
            .set(&reference(), SecretValue::from_string(SECRET))
            .unwrap();
        assert_eq!(store.get(&reference()).unwrap().expose(), SECRET.as_bytes());
        match store.status(&reference()).unwrap() {
            CredentialStatus::Configured { updated_at } => {
                assert!(updated_at.is_some(), "overwrite records updated_at");
            }
            other => panic!("expected configured, got {other:?}"),
        }
    }

    #[test]
    fn delete_removes_entry_and_status_reports_not_configured() {
        let store = InMemoryCredentialStore::new();
        store
            .set(&reference(), SecretValue::from_string(SECRET))
            .unwrap();
        store.delete(&reference()).expect("delete credential");
        assert!(matches!(
            store.status(&reference()).unwrap(),
            CredentialStatus::NotConfigured
        ));
        assert!(matches!(
            store.get(&reference()),
            Err(CredentialError::NotFound)
        ));
        assert!(matches!(
            store.delete(&reference()),
            Err(CredentialError::NotFound)
        ));
    }

    #[test]
    fn status_before_any_write_is_not_configured() {
        let store = InMemoryCredentialStore::new();
        assert!(matches!(
            store.status(&reference()).unwrap(),
            CredentialStatus::NotConfigured
        ));
    }

    /// 不可用分支（W1-06 验收）：四个操作全部返回明确 Unavailable 错误，
    /// 不伪造成功、不静默降级。
    #[test]
    fn unavailable_store_returns_explicit_unavailable_error_on_all_ops() {
        let store = InMemoryCredentialStore::unavailable("os keyring missing");
        assert_eq!(
            store
                .set(&reference(), SecretValue::from_string(SECRET))
                .err()
                .map(|e| e.code()),
            Some("CREDENTIAL_STORE_UNAVAILABLE")
        );
        assert_eq!(
            store.get(&reference()).err().map(|e| e.code()),
            Some("CREDENTIAL_STORE_UNAVAILABLE")
        );

        assert_eq!(
            store.delete(&reference()).err().map(|e| e.code()),
            Some("CREDENTIAL_STORE_UNAVAILABLE")
        );
        assert_eq!(
            store.status(&reference()).err().map(|e| e.code()),
            Some("CREDENTIAL_STORE_UNAVAILABLE")
        );

        // 不可用错误文本为静态描述，不含密钥与完整引用。
        let rendered = format!("{}", store.get(&reference()).expect_err("unavailable"));
        assert!(!rendered.contains(SECRET));
        assert!(!rendered.contains(REF));
    }

    /// 无效引用在可用存储上同样被拒绝（校验先于后端访问）。
    #[test]
    fn invalid_reference_is_rejected_on_available_store() {
        let _store = InMemoryCredentialStore::new();
        let empty = CredentialReference::new("");
        let control = CredentialReference::new("bad\nref");
        assert!(matches!(empty, Err(CredentialError::InvalidReference)));
        assert!(matches!(control, Err(CredentialError::InvalidReference)));
    }
}
