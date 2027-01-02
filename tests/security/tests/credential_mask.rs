//! §12.1 第 2 项：界面只显示凭据配置状态与掩码；不提供“查看完整密钥”能力
//! （docs/16 §4.1–4.3、§3.2）。
//!
//! 独立验收对象：领域端口 `SecretValue` / `CredentialReference` / `CredentialStatus`
//! 的 Debug / Display 掩码契约。前端凭据录入/掩码界面为后续阶段范围，见报告跟踪项。

use domain::port::{CredentialError, CredentialReference, CredentialStatus, SecretValue};

const FORGED_SECRET: &str = "sk-forged-mask-check-5555";
const FORGED_REF: &str = "creator-os/ai/openai/main-key";

#[test]
fn secret_value_debug_and_display_never_expose_plaintext() {
    let secret = SecretValue::from_string(FORGED_SECRET);
    assert_eq!(format!("{secret:?}"), "SecretValue(REDACTED)");
    assert_eq!(format!("{secret}"), "SecretValue(REDACTED)");
    // 明文只能经显式 expose() 取出。
    assert_eq!(secret.expose(), FORGED_SECRET.as_bytes());
    assert!(!format!("{secret:?}").contains(FORGED_SECRET));
}

#[test]
fn credential_reference_is_masked_to_first_four_chars() {
    let reference = CredentialReference::new(FORGED_REF).expect("valid reference");
    let masked = reference.masked();
    assert!(
        masked.starts_with("crea"),
        "掩码应保留前 4 个字符: {masked}"
    );
    assert!(masked.ends_with("***"), "掩码应以 *** 结尾: {masked}");
    assert_eq!(masked, "crea***");
    // Debug / Display 均走掩码，不回显完整引用。
    assert_eq!(format!("{reference:?}"), masked);
    assert_eq!(format!("{reference}"), masked);
    assert!(!format!("{reference:?}").contains("openai/main-key"));
}

#[test]
fn status_enum_carries_no_secret_material() {
    let configured = CredentialStatus::Configured {
        updated_at: Some("2027-01-02T00:00:00Z".to_string()),
    };
    let rendered = format!("{configured:?}");
    assert!(rendered.contains("Configured"));
    assert!(!rendered.contains(FORGED_SECRET));

    let not_configured = CredentialStatus::NotConfigured;
    assert!(format!("{not_configured:?}").contains("NotConfigured"));
}

#[test]
fn invalid_reference_is_rejected() {
    assert!(matches!(
        CredentialReference::new(""),
        Err(CredentialError::InvalidReference)
    ));
    assert!(matches!(
        CredentialReference::new("has\0control"),
        Err(CredentialError::InvalidReference)
    ));
}
