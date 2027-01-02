//! W3-12 模型路由与运行快照集成测试（临时 SQLite 库 + 全部迁移）。
//!
//! 覆盖任务卡 §5/§6 与 docs/08 §7：
//! - 路由 CRUD、默认路由唯一性（同 task_type+purpose 仅一条有效默认）；
//! - 四步解析：手动覆盖 → task_type+purpose 默认 → purpose 落空兜底空 purpose → 全局默认；
//! - 无可用路由返回 `ROUTE_NOT_CONFIGURED`，不静默切换；能力不匹配返回 `MODEL_CAPABILITY_MISMATCH`；
//! - 运行快照写入 `connection_snapshot_json`，路由后续变更不回改历史快照。

use std::path::PathBuf;
use std::sync::Mutex;

use application::{
    CreateModelInput, CreateProviderInput, CreateRouteInput, ProviderService, ResolveRouteInput,
    RouteService,
};
use domain::provider::{HealthCheckResult, ProviderAuditPort, ProviderModelRecord, ProviderRecord};
use domain::route::RouteSource;
use infra_security::InMemoryCredentialStore;
use infra_sqlite::connection::connect;
use infra_sqlite::migrations::MigrationRunner;
use infra_sqlite::repository::{SqliteModelRouteRepository, SqliteProviderRepository};
use shared::audit::AuditEntry;
use shared::error::{AppError, ErrorCode};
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

struct FakeHealth;

impl domain::provider::ProviderHealthPort for FakeHealth {
    async fn check(
        &self,
        _provider: &ProviderRecord,
        _credential: Option<&domain::provider::CredentialRefRecord>,
    ) -> Result<HealthCheckResult, AppError> {
        Ok(HealthCheckResult {
            success: true,
            latency_ms: Some(12),
            error_code: None,
            safe_detail: None,
        })
    }
}

type ProviderSvc =
    ProviderService<SqliteProviderRepository, FakeAudit, InMemoryCredentialStore, FakeHealth>;
type RouteSvc = RouteService<SqliteModelRouteRepository, SqliteProviderRepository, FakeAudit>;

fn temp_db() -> PathBuf {
    let mut base = std::env::temp_dir();
    base.push(format!("creator-os-w3-12-{}.db", Uuid::new_v4()));
    base
}

async fn setup() -> (SqlitePool, ProviderSvc, RouteSvc) {
    let pool = connect(temp_db())
        .await
        .expect("open temporary sqlite database");
    MigrationRunner::new("0.0.0-test")
        .run(&pool)
        .await
        .expect("apply migrations");

    let provider_repo = SqliteProviderRepository::new(pool.clone());
    let route_repo = SqliteModelRouteRepository::new(pool.clone());
    let provider_audit = FakeAudit {
        entries: Mutex::new(Vec::new()),
    };
    let route_audit = FakeAudit {
        entries: Mutex::new(Vec::new()),
    };
    let store = InMemoryCredentialStore::new();
    let health = FakeHealth;
    let provider_service =
        ProviderService::new(provider_repo.clone(), provider_audit, store, health);
    let route_service = RouteService::new(route_repo, provider_repo, route_audit);
    (pool, provider_service, route_service)
}

async fn seed_provider(service: &ProviderSvc, trace: &TraceId, code: &str) -> ProviderRecord {
    service
        .create_provider(
            CreateProviderInput {
                provider_code: code.to_owned(),
                provider_name: "OpenAI".to_owned(),
                provider_type: "hosted_api".to_owned(),
                api_base_url: "https://api.openai".to_owned(),
                protocol_type: "openai_compatible".to_owned(),
                default_credential_ref_id: None,
            },
            trace,
        )
        .await
        .expect("create provider")
}

async fn seed_model(
    service: &ProviderSvc,
    trace: &TraceId,
    provider: &ProviderRecord,
    model_code: &str,
    caps: &[&str],
) -> ProviderModelRecord {
    service
        .create_model(
            CreateModelInput {
                provider_id: provider.id.clone(),
                model_code: model_code.to_owned(),
                model_name: model_code.to_owned(),
                model_type: "text".to_owned(),
                supported_capabilities_json: Some(serde_json::to_string(caps).expect("caps json")),
                context_window: Some(32000),
                max_output_tokens: Some(4000),
                input_price_per_million: Some(2.0),
                output_price_per_million: Some(8.0),
                cached_input_price_per_million: None,
                currency_code: Some("CNY".to_owned()),
                pricing_unit: Some("per_million_tokens".to_owned()),
                model_metadata_json: None,
                status: "enabled".to_owned(),
            },
            trace,
        )
        .await
        .expect("create model")
}

#[tokio::test]
async fn route_crud_and_default_uniqueness() {
    let trace = TraceId::generate();
    let (_pool, provider_service, route_service) = setup().await;
    let provider = seed_provider(&provider_service, &trace, "openai").await;
    let model = seed_model(
        &provider_service,
        &trace,
        &provider,
        "gpt-x",
        &["text_generation"],
    )
    .await;

    let first = route_service
        .create_route(
            CreateRouteInput {
                route_code: "copywriting_a".to_owned(),
                task_type: "copywriting".to_owned(),
                purpose: Some("".to_owned()),
                provider_id: provider.id.clone(),
                model_id: model.id.clone(),
                priority: 10,
                is_default: true,
                route_config_json: None,
                status: None,
            },
            &trace,
        )
        .await
        .expect("create first route");

    let second = route_service
        .create_route(
            CreateRouteInput {
                route_code: "copywriting_b".to_owned(),
                task_type: "copywriting".to_owned(),
                purpose: Some("".to_owned()),
                provider_id: provider.id.clone(),
                model_id: model.id.clone(),
                priority: 20,
                is_default: true,
                route_config_json: None,
                status: None,
            },
            &trace,
        )
        .await
        .expect("create second route");

    let listed = route_service
        .list_routes(&trace)
        .await
        .expect("list routes");
    assert_eq!(listed.len(), 2);

    // 同 task_type+purpose 仅一条有效默认：新默认置换旧默认。
    let refreshed_first = route_service
        .get_route(&first.id, &trace)
        .await
        .expect("reload first");
    let refreshed_second = route_service
        .get_route(&second.id, &trace)
        .await
        .expect("reload second");
    assert!(!refreshed_first.is_default);
    assert!(refreshed_second.is_default);

    // 编码唯一冲突。
    let dup = route_service
        .create_route(
            CreateRouteInput {
                route_code: "copywriting_a".to_owned(),
                task_type: "copy_revision".to_owned(),
                purpose: None,
                provider_id: provider.id.clone(),
                model_id: model.id.clone(),
                priority: 0,
                is_default: false,
                route_config_json: None,
                status: None,
            },
            &trace,
        )
        .await;
    assert!(dup.is_err());
    assert_eq!(dup.expect_err("conflict").code, "CONFLICT");
}

#[tokio::test]
async fn resolve_exact_purpose_default_route() {
    let trace = TraceId::generate();
    let (_pool, provider_service, route_service) = setup().await;
    let provider = seed_provider(&provider_service, &trace, "openai").await;
    let model = seed_model(
        &provider_service,
        &trace,
        &provider,
        "gpt-x",
        &["text_generation"],
    )
    .await;

    route_service
        .create_route(
            CreateRouteInput {
                route_code: "copywriting_outline".to_owned(),
                task_type: "copywriting".to_owned(),
                purpose: Some("outline".to_owned()),
                provider_id: provider.id.clone(),
                model_id: model.id.clone(),
                priority: 0,
                is_default: true,
                route_config_json: Some(
                    r#"{"temperature":0.7,"max_output_tokens":4000,"timeout_ms":120000}"#
                        .to_owned(),
                ),
                status: None,
            },
            &trace,
        )
        .await
        .expect("create route");

    let resolved = route_service
        .resolve(
            &ResolveRouteInput {
                task_type: "copywriting".to_owned(),
                purpose: Some("outline".to_owned()),
                explicit_model_id: None,
                required_capabilities: vec!["text_generation".to_owned()],
            },
            &trace,
        )
        .await
        .expect("resolve exact default");

    assert_eq!(resolved.route_source, RouteSource::DefaultRoute);
    assert_eq!(resolved.model.id, model.id);
    assert_eq!(resolved.parameters.temperature, Some(0.7));
    assert_eq!(resolved.parameters.max_output_tokens, Some(4000));
}

#[tokio::test]
async fn resolve_purpose_falls_back_to_empty_purpose() {
    let trace = TraceId::generate();
    let (_pool, provider_service, route_service) = setup().await;
    let provider = seed_provider(&provider_service, &trace, "openai").await;
    let model = seed_model(
        &provider_service,
        &trace,
        &provider,
        "gpt-x",
        &["text_generation"],
    )
    .await;

    route_service
        .create_route(
            CreateRouteInput {
                route_code: "copywriting_default".to_owned(),
                task_type: "copywriting".to_owned(),
                purpose: None,
                provider_id: provider.id.clone(),
                model_id: model.id.clone(),
                priority: 0,
                is_default: true,
                route_config_json: None,
                status: None,
            },
            &trace,
        )
        .await
        .expect("create empty-purpose route");

    // purpose 无精确匹配时，兜底 task_type 下空 purpose 默认路由。
    let resolved = route_service
        .resolve(
            &ResolveRouteInput {
                task_type: "copywriting".to_owned(),
                purpose: Some("full_text".to_owned()),
                explicit_model_id: None,
                required_capabilities: vec![],
            },
            &trace,
        )
        .await
        .expect("resolve purpose fallback");

    assert_eq!(resolved.route_source, RouteSource::DefaultRoute);
    assert_eq!(resolved.model.id, model.id);
}

#[tokio::test]
async fn resolve_uses_global_default_when_no_task_route() {
    let trace = TraceId::generate();
    let (_pool, provider_service, route_service) = setup().await;
    let provider = seed_provider(&provider_service, &trace, "openai").await;
    let model = seed_model(
        &provider_service,
        &trace,
        &provider,
        "gpt-x",
        &["text_generation"],
    )
    .await;

    route_service
        .create_route(
            CreateRouteInput {
                route_code: "global_default".to_owned(),
                task_type: "".to_owned(),
                purpose: None,
                provider_id: provider.id.clone(),
                model_id: model.id.clone(),
                priority: 0,
                is_default: true,
                route_config_json: None,
                status: None,
            },
            &trace,
        )
        .await
        .expect("create global default route");

    let resolved = route_service
        .resolve(
            &ResolveRouteInput {
                task_type: "data_analysis".to_owned(),
                purpose: None,
                explicit_model_id: None,
                required_capabilities: vec![],
            },
            &trace,
        )
        .await
        .expect("resolve global default");

    assert_eq!(resolved.route_source, RouteSource::GlobalDefault);
    assert_eq!(resolved.model.id, model.id);
}

#[tokio::test]
async fn resolve_fails_when_no_route_available() {
    let trace = TraceId::generate();
    let (_pool, provider_service, route_service) = setup().await;
    let _provider = seed_provider(&provider_service, &trace, "openai").await;

    let err = route_service
        .resolve(
            &ResolveRouteInput {
                task_type: "copywriting".to_owned(),
                purpose: None,
                explicit_model_id: None,
                required_capabilities: vec![],
            },
            &trace,
        )
        .await
        .expect_err("no route configured");
    assert_eq!(err.code, ErrorCode::ROUTE_NOT_CONFIGURED.code);
}

#[tokio::test]
async fn resolve_manual_override_and_capability_mismatch() {
    let trace = TraceId::generate();
    let (pool, provider_service, route_service) = setup().await;
    let provider = seed_provider(&provider_service, &trace, "openai").await;
    let text_model = seed_model(
        &provider_service,
        &trace,
        &provider,
        "text-only",
        &["text_generation"],
    )
    .await;
    let vision_model = seed_model(
        &provider_service,
        &trace,
        &provider,
        "vision-model",
        &["vision", "text_generation"],
    )
    .await;

    // 手动指定文本模型，要求 vision 能力 → 能力不匹配。
    let mismatch = route_service
        .resolve(
            &ResolveRouteInput {
                task_type: "storyboard_analysis".to_owned(),
                purpose: None,
                explicit_model_id: Some(text_model.id.clone()),
                required_capabilities: vec!["vision".to_owned()],
            },
            &trace,
        )
        .await;
    assert!(mismatch.is_err());
    assert_eq!(
        mismatch.expect_err("capability mismatch").code,
        ErrorCode::MODEL_CAPABILITY_MISMATCH.code
    );

    // 手动指定满足能力的模型 → manual_override，无路由编码。
    let resolved = route_service
        .resolve(
            &ResolveRouteInput {
                task_type: "storyboard_analysis".to_owned(),
                purpose: None,
                explicit_model_id: Some(vision_model.id.clone()),
                required_capabilities: vec!["vision".to_owned()],
            },
            &trace,
        )
        .await
        .expect("manual override");
    assert_eq!(resolved.route_source, RouteSource::ManualOverride);
    assert!(resolved.route_code.is_none());
    assert_eq!(resolved.model.id, vision_model.id);

    // 未配置路由时手动指定仍可直接使用（不依赖路由表）。
    let _ = pool;
}

#[tokio::test]
async fn run_snapshot_is_persisted_and_immutable_after_route_change() {
    let trace = TraceId::generate();
    let (pool, provider_service, route_service) = setup().await;
    let provider = seed_provider(&provider_service, &trace, "openai").await;
    let model = seed_model(
        &provider_service,
        &trace,
        &provider,
        "gpt-x",
        &["text_generation"],
    )
    .await;

    let route = route_service
        .create_route(
            CreateRouteInput {
                route_code: "copywriting_default".to_owned(),
                task_type: "copywriting".to_owned(),
                purpose: None,
                provider_id: provider.id.clone(),
                model_id: model.id.clone(),
                priority: 0,
                is_default: true,
                route_config_json: Some(r#"{"temperature":0.7}"#.to_owned()),
                status: None,
            },
            &trace,
        )
        .await
        .expect("create route");

    // 构造一条任务与待派发 run。
    let task_id = Uuid::new_v4().to_string();
    let run_id = Uuid::new_v4().to_string();
    sqlx::query(
        "INSERT INTO ai_tasks (id, task_name, task_type, connection_type, source_module, task_status)
         VALUES (?1, '快照测试', 'copywriting', 'direct_api', 'test', 'submitted')",
    )
    .bind(&task_id)
    .execute(&pool)
    .await
    .expect("insert task");
    sqlx::query(
        "INSERT INTO ai_task_runs (id, ai_task_id, run_number, execution_status)
         VALUES (?1, ?2, 1, 'pending')",
    )
    .bind(&run_id)
    .bind(&task_id)
    .execute(&pool)
    .await
    .expect("insert run");

    let resolved = route_service
        .resolve(
            &ResolveRouteInput {
                task_type: "copywriting".to_owned(),
                purpose: None,
                explicit_model_id: None,
                required_capabilities: vec![],
            },
            &trace,
        )
        .await
        .expect("resolve");
    route_service
        .record_run_snapshot(&run_id, &resolved, &trace)
        .await
        .expect("record snapshot");

    let snapshot: Option<String> =
        sqlx::query_scalar("SELECT connection_snapshot_json FROM ai_task_runs WHERE id = ?1")
            .bind(&run_id)
            .fetch_optional(&pool)
            .await
            .expect("read snapshot");
    let snapshot = snapshot.expect("snapshot present");
    let before: serde_json::Value = serde_json::from_str(&snapshot).expect("snapshot json");
    assert_eq!(before["model_code"], serde_json::json!(model.model_code));
    assert_eq!(
        before["provider_code"],
        serde_json::json!(provider.provider_code)
    );
    assert_eq!(before["route_source"], serde_json::json!("default_route"));
    assert_eq!(before["pricing"]["currency_code"], serde_json::json!("CNY"));
    assert_eq!(before["parameters"]["temperature"], serde_json::json!(0.7));

    // 路由配置后续变更：历史 run 快照不回改。
    route_service
        .update_route(
            &route.id,
            application::UpdateRouteInput {
                purpose: None,
                provider_id: None,
                model_id: None,
                priority: None,
                is_default: None,
                route_config_json: Some(Some(r#"{"temperature":0.2}"#.to_owned())),
                status: None,
            },
            &trace,
        )
        .await
        .expect("update route");

    let after: Option<String> =
        sqlx::query_scalar("SELECT connection_snapshot_json FROM ai_task_runs WHERE id = ?1")
            .bind(&run_id)
            .fetch_optional(&pool)
            .await
            .expect("read snapshot after update");
    let after: serde_json::Value =
        serde_json::from_str(&after.expect("snapshot still present")).expect("snapshot json");
    assert_eq!(before, after);
    assert_eq!(after["parameters"]["temperature"], serde_json::json!(0.7));
}
