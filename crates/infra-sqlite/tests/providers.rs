//! W3-10 Provider 管理、模型目录与凭据引用集成测试（临时 SQLite 库 + 全部迁移）。
//!
//! 覆盖任务卡 §5/§6：
//! - Provider 生命周期（创建 / 读取 / 列表 / 启停更新）与编码 / 地址校验；
//! - 模型目录创建 / 读取，定价未知保持 NULL、有价格必填币种；
//! - 凭据只存引用：密钥不落库、不进引用元数据；删除引用先解除默认凭据引用；
//! - 连接测试结果落健康检查表并回写凭据状态（成功 valid / 失败 invalid + 错误码）。

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use application::{
    CreateModelInput, CreateProviderInput, ProviderService, SetCredentialInput, UpdateProviderInput,
};
use domain::port::SecretValue;
use domain::provider::{
    CredentialRefRecord, HealthCheckResult, ProviderAuditPort, ProviderHealthPort, ProviderRecord,
};
use infra_security::InMemoryCredentialStore;
use infra_sqlite::connection::connect;
use infra_sqlite::migrations::MigrationRunner;
use infra_sqlite::repository::SqliteProviderRepository;
use shared::audit::AuditEntry;
use shared::error::AppError;
use shared::trace::TraceId;
use sqlx::SqlitePool;
use uuid::Uuid;

struct FakeAudit {
    entries: Mutex<Vec<AuditEntry>>,
}

impl ProviderAuditPort for FakeAudit {
    async fn record(&self, entry: AuditEntry) -> Result<(), AppError> {
        self.entries.lock().unwrap().push(entry);
        Ok(())
    }
}

struct FakeHealth {
    result: Arc<Mutex<Option<HealthCheckResult>>>,
}

impl ProviderHealthPort for FakeHealth {
    async fn check(
        &self,
        _provider: &ProviderRecord,
        _credential: Option<&CredentialRefRecord>,
    ) -> Result<HealthCheckResult, AppError> {
        Ok(self
            .result
            .lock()
            .unwrap()
            .clone()
            .expect("health result configured"))
    }
}

type Service =
    ProviderService<SqliteProviderRepository, FakeAudit, InMemoryCredentialStore, FakeHealth>;

fn temp_db() -> PathBuf {
    let mut base = std::env::temp_dir();
    base.push(format!("creator-os-w3-10-{}.db", Uuid::new_v4()));
    base
}

fn success_result() -> HealthCheckResult {
    HealthCheckResult {
        success: true,
        latency_ms: Some(12),
        error_code: None,
        safe_detail: None,
    }
}

fn failure_result() -> HealthCheckResult {
    HealthCheckResult {
        success: false,
        latency_ms: Some(34),
        error_code: Some("PROVIDER_TIMEOUT".to_owned()),
        safe_detail: Some("timeout reaching endpoint".to_owned()),
    }
}

async fn setup() -> (SqlitePool, Service, Arc<Mutex<Option<HealthCheckResult>>>) {
    let pool = connect(temp_db())
        .await
        .expect("open temporary sqlite database");
    MigrationRunner::new("0.0.0-test")
        .run(&pool)
        .await
        .expect("apply migrations");
    let repo = SqliteProviderRepository::new(pool.clone());
    let audit = FakeAudit {
        entries: Mutex::new(Vec::new()),
    };
    let store = InMemoryCredentialStore::new();
    let result = Arc::new(Mutex::new(Some(success_result())));
    let health = FakeHealth {
        result: result.clone(),
    };
    let service = ProviderService::new(repo, audit, store, health);
    (pool, service, result)
}

async fn seed_provider(service: &Service, trace: &TraceId, code: &str) -> ProviderRecord {
    service
        .create_provider(
            CreateProviderInput {
                provider_code: code.to_owned(),
                provider_name: "OpenAI".to_owned(),
                provider_type: "hosted_api".to_owned(),
                api_base_url: "https://api.openai.com".to_owned(),
                protocol_type: "openai_compatible".to_owned(),
                default_credential_ref_id: None,
            },
            trace,
        )
        .await
        .expect("create provider")
}

#[tokio::test]
async fn provider_crud_and_validation() {
    let trace = TraceId::generate();
    let (_pool, service, _health) = setup().await;

    let created = seed_provider(&service, &trace, "openai").await;
    let listed = service
        .list_providers(&trace)
        .await
        .expect("list providers");
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].id, created.id);

    let fetched = service
        .get_provider(&created.id, &trace)
        .await
        .expect("get provider");
    assert_eq!(fetched.provider_code, "openai");
    assert_eq!(fetched.status, domain::provider::ProviderStatus::Enabled);

    // 重复编码冲突。
    let dup = service
        .create_provider(
            CreateProviderInput {
                provider_code: "openai".to_owned(),
                provider_name: "重复".to_owned(),
                provider_type: "hosted_api".to_owned(),
                api_base_url: "https://dup.example.com".to_owned(),
                protocol_type: "openai_compatible".to_owned(),
                default_credential_ref_id: None,
            },
            &trace,
        )
        .await;
    assert!(dup.is_err());
    assert_eq!(dup.expect_err("conflict").code, "CONFLICT");

    // 非法类型 / 非 https 地址拒绝。
    let bad_type = service
        .create_provider(
            CreateProviderInput {
                provider_code: "bad_type".to_owned(),
                provider_name: "X".to_owned(),
                provider_type: "not_a_type".to_owned(),
                api_base_url: "https://x.example.com".to_owned(),
                protocol_type: "openai_compatible".to_owned(),
                default_credential_ref_id: None,
            },
            &trace,
        )
        .await;
    assert_eq!(bad_type.expect_err("validation").code, "VALIDATION_FAILED");

    let bad_url = service
        .create_provider(
            CreateProviderInput {
                provider_code: "bad_url".to_owned(),
                provider_name: "Y".to_owned(),
                provider_type: "hosted_api".to_owned(),
                api_base_url: "http://insecure.example.com".to_owned(),
                protocol_type: "openai_compatible".to_owned(),
                default_credential_ref_id: None,
            },
            &trace,
        )
        .await;
    assert_eq!(bad_url.expect_err("validation").code, "VALIDATION_FAILED");

    // 停用更新。
    let disabled = service
        .update_provider(
            &created.id,
            UpdateProviderInput {
                provider_name: None,
                api_base_url: None,
                protocol_type: None,
                status: Some("disabled".to_owned()),
                default_credential_ref_id: None,
            },
            &trace,
        )
        .await
        .expect("disable provider");
    assert_eq!(disabled.status, domain::provider::ProviderStatus::Disabled);
}

#[tokio::test]
async fn model_catalog_pricing_rules() {
    let trace = TraceId::generate();
    let (_pool, service, _health) = setup().await;
    let provider = seed_provider(&service, &trace, "openai").await;

    let priced = service
        .create_model(
            CreateModelInput {
                provider_id: provider.id.clone(),
                model_code: "gpt-4o".to_owned(),
                model_name: "GPT-4o".to_owned(),
                model_type: "multimodal".to_owned(),
                supported_capabilities_json: Some(r#"["text","vision"]"#.to_owned()),
                context_window: Some(128_000),
                max_output_tokens: Some(16_384),
                input_price_per_million: Some(2.5),
                output_price_per_million: Some(10.0),
                cached_input_price_per_million: Some(1.25),
                currency_code: Some("USD".to_owned()),
                pricing_unit: None,
                model_metadata_json: None,
                status: "enabled".to_owned(),
            },
            &trace,
        )
        .await
        .expect("create priced model");
    assert_eq!(priced.currency_code.as_deref(), Some("USD"));

    let listed = service
        .list_models(&provider.id, &trace)
        .await
        .expect("list models");
    assert_eq!(listed.len(), 1);

    // 有价格但缺币种拒绝。
    let missing_currency = service
        .create_model(
            CreateModelInput {
                provider_id: provider.id.clone(),
                model_code: "cheap".to_owned(),
                model_name: "Cheap".to_owned(),
                model_type: "text".to_owned(),
                supported_capabilities_json: None,
                context_window: None,
                max_output_tokens: None,
                input_price_per_million: Some(0.5),
                output_price_per_million: None,
                cached_input_price_per_million: None,
                currency_code: None,
                pricing_unit: None,
                model_metadata_json: None,
                status: "enabled".to_owned(),
            },
            &trace,
        )
        .await;
    assert_eq!(
        missing_currency.expect_err("validation").code,
        "VALIDATION_FAILED"
    );

    // 未知价格保持 NULL，不填 0 伪装免费；计价单位默认 per_million_tokens。
    let unknown_price = service
        .create_model(
            CreateModelInput {
                provider_id: provider.id.clone(),
                model_code: "unknown-price".to_owned(),
                model_name: "Unknown".to_owned(),
                model_type: "text".to_owned(),
                supported_capabilities_json: None,
                context_window: None,
                max_output_tokens: None,
                input_price_per_million: None,
                output_price_per_million: None,
                cached_input_price_per_million: None,
                currency_code: None,
                pricing_unit: None,
                model_metadata_json: None,
                status: "enabled".to_owned(),
            },
            &trace,
        )
        .await
        .expect("create unknown-price model");
    assert!(unknown_price.input_price_per_million.is_none());
    assert!(unknown_price.output_price_per_million.is_none());
    assert_eq!(
        unknown_price.pricing_unit.as_deref(),
        Some("per_million_tokens")
    );
}

#[tokio::test]
async fn credential_ref_lifecycle_no_secret_in_db() {
    let trace = TraceId::generate();
    let (pool, service, _health) = setup().await;
    let provider = seed_provider(&service, &trace, "openai").await;

    let secret = "sk-secret-xyz-123";
    let credential = service
        .set_credential(
            SetCredentialInput {
                provider_id: provider.id.clone(),
                credential_name: "default".to_owned(),
                secure_storage_type: None,
            },
            SecretValue::from_string(secret),
            &trace,
        )
        .await
        .expect("set credential");
    assert_eq!(
        credential.credential_status,
        domain::provider::CredentialRefStatus::Unconfigured
    );

    let listed = service
        .list_credentials(&provider.id, &trace)
        .await
        .expect("list credentials");
    assert_eq!(listed.len(), 1);

    // 密钥本体不得出现在任何凭据引用行中（库内只存引用元数据）。
    let rows: Vec<(String, String, String)> =
        sqlx::query_as("SELECT id, credential_name, secure_storage_ref FROM ai_credentials_refs")
            .fetch_all(&pool)
            .await
            .expect("query credential refs");
    for (_id, name, reference) in &rows {
        assert!(!reference.contains(secret));
        assert!(!name.contains(secret));
    }
    let all_refs: String = rows
        .into_iter()
        .map(|(_, _, r)| r)
        .collect::<Vec<_>>()
        .join(" ");
    assert!(!all_refs.contains(secret));

    // 删除前被设为默认凭据时拒绝删除。
    let provider2 = service
        .create_provider(
            CreateProviderInput {
                provider_code: "openai2".to_owned(),
                provider_name: "OpenAI 2".to_owned(),
                provider_type: "hosted_api".to_owned(),
                api_base_url: "https://api2.openai.com".to_owned(),
                protocol_type: "openai_compatible".to_owned(),
                default_credential_ref_id: Some(credential.id.clone()),
            },
            &trace,
        )
        .await
        .expect("create provider 2");
    let referenced = service.delete_credential(&credential.id, &trace).await;
    assert_eq!(referenced.expect_err("conflict").code, "CONFLICT");
    assert_eq!(
        provider2.default_credential_ref_id.as_deref(),
        Some(credential.id.as_str())
    );

    // 解除默认引用后可删除。
    service
        .update_provider(
            &provider2.id,
            UpdateProviderInput {
                provider_name: None,
                api_base_url: None,
                protocol_type: None,
                status: None,
                default_credential_ref_id: Some(None),
            },
            &trace,
        )
        .await
        .expect("update provider 2");
    // 同时解除凭据所属 Provider 的默认凭据绑定。
    service
        .update_provider(
            &provider.id,
            UpdateProviderInput {
                provider_name: None,
                api_base_url: None,
                protocol_type: None,
                status: None,
                default_credential_ref_id: Some(None),
            },
            &trace,
        )
        .await
        .expect("update provider 1");
    service
        .delete_credential(&credential.id, &trace)
        .await
        .expect("delete credential");
    let remaining = service
        .list_credentials(&provider.id, &trace)
        .await
        .expect("list after delete");
    assert!(remaining.is_empty());
}

#[tokio::test]
async fn health_check_updates_credential_status() {
    let trace = TraceId::generate();
    let (pool, service, health) = setup().await;
    let provider = seed_provider(&service, &trace, "openai").await;

    let credential = service
        .set_credential(
            SetCredentialInput {
                provider_id: provider.id.clone(),
                credential_name: "default".to_owned(),
                secure_storage_type: None,
            },
            SecretValue::from_string("sk-other-secret"),
            &trace,
        )
        .await
        .expect("set credential");

    // 成功：凭据状态 valid，记录一条 success 健康检查。
    let ok = service
        .test_provider(&provider.id, &trace)
        .await
        .expect("health check ok");
    assert!(ok.success);
    let refreshed = service
        .list_credentials(&provider.id, &trace)
        .await
        .expect("list credentials");
    assert_eq!(
        refreshed[0].credential_status,
        domain::provider::CredentialRefStatus::Valid
    );
    assert!(refreshed[0].last_verified_at.is_some());

    let success_rows: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM ai_provider_health_checks WHERE provider_id = ?1 AND check_status = 'success'",
    )
    .bind(&provider.id)
    .fetch_one(&pool)
    .await
    .expect("count success rows");
    assert_eq!(success_rows, 1);

    // 失败：凭据状态 invalid，回写错误码，记录 failure 健康检查。
    *health.lock().unwrap() = Some(failure_result());
    let failed = service
        .test_provider(&provider.id, &trace)
        .await
        .expect("health check failure recorded");
    assert!(!failed.success);
    let after_fail = service
        .list_credentials(&provider.id, &trace)
        .await
        .expect("list credentials after fail");
    assert_eq!(
        after_fail[0].credential_status,
        domain::provider::CredentialRefStatus::Invalid
    );
    assert_eq!(
        after_fail[0].last_error_code.as_deref(),
        Some("PROVIDER_TIMEOUT")
    );
    let failure_rows: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM ai_provider_health_checks WHERE provider_id = ?1 AND check_status = 'failure'",
    )
    .bind(&provider.id)
    .fetch_one(&pool)
    .await
    .expect("count failure rows");
    assert_eq!(failure_rows, 1);
    assert_eq!(credential.id, refreshed[0].id);
}
