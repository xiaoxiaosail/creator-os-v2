//! Tauri application shell and composition root for Creator OS.

mod commands;
mod health;
mod state;

use std::sync::Arc;

use application::{BackupRestoreService, SystemService};
use infra_sqlite::connection;
use infra_sqlite::migrations::MigrationRunner;
use infra_sqlite::repository::{
    SqliteAuditLogRepository, SqliteBackupRepository, SqliteMigrationRepository,
    SqliteNotificationRepository, SqliteSettingsRepository, SqliteSystemLogRepository,
};
use infra_sqlite::{BackupPaths, SqliteBackupOperations};
use state::{
    AccountHandles, AiTaskHandles, AppState, ApprovalHandles, AssetHandles, ExperimentHandles,
    OpsHandles, PredictionHandles, ProductionHandles, ProjectHandles, ProviderHandles,
    ResearchHandles, ScoringHandles, ScriptHandles, StoryboardHandles, TopicHandles,
};
use tauri::Manager;
use tauri_specta::Builder;

/// Builds the tauri-specta builder and registers every IPC command exactly once.
pub fn builder() -> Builder<tauri::Wry> {
    commands::register(Builder::<tauri::Wry>::new())
}

/// Runs the Creator OS desktop application.
pub fn run() {
    init_tracing();

    let result = tauri::Builder::default()
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&data_dir)?;
            let db_path = data_dir.join("creator-os.db");

            // Startup connection + migration run are synchronous relative to window
            // creation; long NAS / health / index checks stay backgrounded (docs/06 §17.2).
            let pool =
                tauri::async_runtime::block_on(async { connection::connect(&db_path).await })?;
            let runner = MigrationRunner::new(env!("CARGO_PKG_VERSION"));
            tauri::async_runtime::block_on(async { runner.run(&pool).await })?;

            let pool = Arc::new(pool);
            let backup_paths = BackupPaths {
                database_file: db_path.clone(),
                assets_root: data_dir.join("assets"),
                backup_root: data_dir.join("backups"),
            };
            let backup_service = Arc::new(BackupRestoreService::new(
                SqliteBackupRepository::new(pool.clone()),
                SqliteBackupOperations::new(pool.clone(), backup_paths),
            ));
            let service = Arc::new(SystemService::new(
                SqliteSettingsRepository::new(pool.clone()),
                SqliteSystemLogRepository::new(pool.clone()),
                SqliteAuditLogRepository::new(pool.clone()),
                SqliteNotificationRepository::new(pool.clone()),
                SqliteMigrationRepository::new(pool.clone()),
            ));
            // 健康检查服务（W1-06）：连接池与迁移就绪后装配；app_health_get 使用。
            let health = Arc::new(health::HealthService::new(pool.clone()));
            // 账号域句柄：连接池与迁移就绪后，按仓储 → 适配器 → 服务顺序装配（本卡组合根）。
            let account_handles = AccountHandles::assemble(pool.clone());
            // 执行前审批域句柄：同上装配路径。
            let approval_handles = ApprovalHandles::assemble(pool.clone());
            // 项目域句柄：同上装配路径。
            let project_handles = ProjectHandles::assemble(pool.clone());
            // 选题 / 灵感域句柄：同上装配路径。
            let topic_handles = TopicHandles::assemble(pool.clone());
            // 研究域句柄：同上装配路径。
            let research_handles = ResearchHandles::assemble(pool.clone());
            // 存储根 / 素材域句柄：同上装配路径。
            let asset_handles = AssetHandles::assemble(pool.clone());
            // 文案域句柄：同上装配路径。
            let script_handles = ScriptHandles::assemble(pool.clone());
            // 分镜域句柄：同上装配路径。
            let storyboard_handles = StoryboardHandles::assemble(pool.clone());
            // 制作域句柄：同上装配路径。
            let production_handles = ProductionHandles::assemble(pool.clone());
            // AI 任务域句柄：同上装配路径。
            let ai_task_handles = AiTaskHandles::assemble(pool.clone());
            // 评分域句柄：同上装配路径。
            let scoring_handles = ScoringHandles::assemble(pool.clone());
            // 预测域句柄：同上装配路径。
            let prediction_handles = PredictionHandles::assemble(pool.clone());
            // Provider / 模型目录 / 凭据引用域句柄：同上装配路径。
            let provider_handles = ProviderHandles::assemble(pool.clone());
            // 发布 / 运营域句柄：同上装配路径。
            let ops_handles = OpsHandles::assemble(pool.clone());
            // 创作实验域句柄：同上装配路径。
            let experiment_handles = ExperimentHandles::assemble(pool.clone());
            app.manage(AppState {
                service: Some(service),
                backup_service: Some(backup_service),
                account_handles: Some(account_handles),
                approval_handles: Some(approval_handles),
                health: Some(health),
                project_handles: Some(project_handles),
                topic_handles: Some(topic_handles),
                research_handles: Some(research_handles),
                asset_handles: Some(asset_handles),
                script_handles: Some(script_handles),
                storyboard_handles: Some(storyboard_handles),
                production_handles: Some(production_handles),
                ai_task_handles: Some(ai_task_handles),
                scoring_handles: Some(scoring_handles),
                prediction_handles: Some(prediction_handles),
                provider_handles: Some(provider_handles),
                ops_handles: Some(ops_handles),
                experiment_handles: Some(experiment_handles),
            });
            Ok(())
        })
        .invoke_handler(builder().invoke_handler())
        .run(tauri::generate_context!());

    if let Err(error) = result {
        eprintln!("Creator OS failed to start: {error}");
        std::process::exit(1);
    }
}

/// Initializes the structured tracing subscriber (docs/06 §13.2).
///
/// Level comes from `CREATOR_OS_LOG` (EnvFilter syntax), defaulting to `info`.
/// Secrets are redacted at the audit/log persistence layer, not by the subscriber.
fn init_tracing() {
    use tracing_subscriber::EnvFilter;
    let filter =
        EnvFilter::try_from_env("CREATOR_OS_LOG").unwrap_or_else(|_| EnvFilter::new("info"));
    let _ = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(true)
        .try_init();
}
