//! Application state injection point.
//!
//! 账号域服务句柄由本卡组合根（`lib.rs` setup）在连接池打开与迁移跑完之后装配；
//! [`AppState::account_handles`] 为 `Some` 时，账号命令经
//! [`crate::commands::account`] 调用对应应用服务。装配缺失的防御性分支返回
//! `INTERNAL_ERROR` 安全错误，不暴露内部细节。

use std::sync::Arc;

use application::{
    BackupRestoreService, CreatorAccountService, InspirationService, PlatformService,
    ProjectService, SystemService, TopicService,
};
use infra_sqlite::account::{SqliteCreatorAccountRepository, SqlitePlatformRepository};
use infra_sqlite::audit::SqliteAuditRepository;
use infra_sqlite::project::{
    SqliteProjectNoteRepository, SqliteProjectRepository, SqliteProjectTaskRepository,
};
use infra_sqlite::repository::{
    SqliteAuditLogRepository, SqliteBackupRepository, SqliteMigrationRepository,
    SqliteNotificationRepository, SqliteSettingsRepository, SqliteSystemLogRepository,
};
use infra_sqlite::topic::{SqliteInspirationRepository, SqliteTopicRepository};
use infra_sqlite::SqliteBackupOperations;
use shared::error::{AppError, ErrorCode};
use shared::trace::TraceId;
use sqlx::SqlitePool;

/// 账号域已装配的服务句柄（仓储 + 审计适配器已绑定连接池）。
pub struct AccountHandles {
    pub platform: PlatformService<SqlitePlatformRepository>,
    pub account: CreatorAccountService<
        SqliteCreatorAccountRepository,
        SqlitePlatformRepository,
        SqliteAuditRepository,
    >,
}

impl AccountHandles {
    /// 由连接池组装账号域服务句柄（组合根唯一装配点；`lib.rs` setup 与可达性测试共用此构造）。
    ///
    /// 构造顺序：平台仓储 → 账号仓储 → 审计适配器 → 平台字典服务 / 创作者账号服务。
    /// 仓储构造本身不触库，不会因数据库状态失败；连接打开与迁移失败已在 setup 前置处理。
    pub fn assemble(pool: Arc<SqlitePool>) -> Self {
        let platform_repo = SqlitePlatformRepository::new(pool.as_ref().clone());
        let account_repo = SqliteCreatorAccountRepository::new(pool.as_ref().clone());
        let audit_repo = SqliteAuditRepository::new(pool.as_ref().clone());
        let platform_service =
            PlatformService::new(SqlitePlatformRepository::new(pool.as_ref().clone()));
        Self {
            platform: platform_service,
            account: CreatorAccountService::new(account_repo, platform_repo, audit_repo),
        }
    }
}

pub(crate) fn not_ready(trace: &TraceId) -> AppError {
    AppError::new(
        ErrorCode::INTERNAL_ERROR,
        "账号服务尚未初始化",
        None,
        trace.clone(),
    )
}

/// 项目域已装配的服务句柄（仓储 + 审计适配器已绑定连接池）。
pub struct ProjectHandles {
    pub project: ProjectService<
        SqliteProjectRepository,
        SqliteProjectTaskRepository,
        SqliteProjectNoteRepository,
        SqliteAuditRepository,
    >,
}

impl ProjectHandles {
    /// 由连接池组装项目域服务句柄（组合根唯一装配点；`lib.rs` setup 与可达性测试共用此构造）。
    ///
    /// 构造顺序：项目 / 任务 / 备注仓储 → 审计适配器 → 项目服务。
    /// 仓储构造本身不触库，不会因数据库状态失败；连接打开与迁移失败已在 setup 前置处理。
    pub fn assemble(pool: Arc<SqlitePool>) -> Self {
        let project_repo = SqliteProjectRepository::new(pool.as_ref().clone());
        let task_repo = SqliteProjectTaskRepository::new(pool.as_ref().clone());
        let note_repo = SqliteProjectNoteRepository::new(pool.as_ref().clone());
        let audit_repo = SqliteAuditRepository::new(pool.as_ref().clone());
        Self {
            project: ProjectService::new(project_repo, task_repo, note_repo, audit_repo),
        }
    }
}

pub(crate) fn project_not_ready(trace: &TraceId) -> AppError {
    AppError::new(
        ErrorCode::INTERNAL_ERROR,
        "项目服务尚未初始化",
        None,
        trace.clone(),
    )
}

/// 选题 / 灵感域已装配的服务句柄（仓储 + 审计适配器已绑定连接池）。
pub struct TopicHandles {
    pub inspiration: InspirationService<SqliteInspirationRepository, SqliteAuditRepository>,
    pub topic: TopicService<
        SqliteTopicRepository,
        SqliteInspirationRepository,
        SqliteProjectRepository,
        SqliteAuditRepository,
    >,
}

impl TopicHandles {
    /// 由连接池组装选题域服务句柄（组合根唯一装配点；`lib.rs` setup 与可达性测试共用此构造）。
    ///
    /// 构造顺序：选题 / 灵感 / 项目仓储 → 审计适配器 → 灵感服务 / 选题服务。
    /// 仓储构造本身不触库，不会因数据库状态失败；连接打开与迁移失败已在 setup 前置处理。
    pub fn assemble(pool: Arc<SqlitePool>) -> Self {
        let topic_repo = SqliteTopicRepository::new(pool.as_ref().clone());
        let inspiration_repo = SqliteInspirationRepository::new(pool.as_ref().clone());
        let project_repo = SqliteProjectRepository::new(pool.as_ref().clone());
        let audit_repo = SqliteAuditRepository::new(pool.as_ref().clone());
        Self {
            inspiration: InspirationService::new(inspiration_repo.clone(), audit_repo.clone()),
            topic: TopicService::new(topic_repo, inspiration_repo, project_repo, audit_repo),
        }
    }
}

pub(crate) fn topic_not_ready(trace: &TraceId) -> AppError {
    AppError::new(
        ErrorCode::INTERNAL_ERROR,
        "选题服务尚未初始化",
        None,
        trace.clone(),
    )
}

/// 解析账号域句柄；组合根未装配时返回 `INTERNAL_ERROR` 安全错误。
pub(crate) fn resolve_handles<'a>(
    state: &'a AppState,
    trace: &TraceId,
) -> Result<&'a AccountHandles, AppError> {
    state
        .account_handles
        .as_ref()
        .ok_or_else(|| not_ready(trace))
}

/// 解析项目域句柄；组合根未装配时返回 `INTERNAL_ERROR` 安全错误。
pub(crate) fn resolve_project_handles<'a>(
    state: &'a AppState,
    trace: &TraceId,
) -> Result<&'a ProjectHandles, AppError> {
    state
        .project_handles
        .as_ref()
        .ok_or_else(|| project_not_ready(trace))
}

/// 解析选题 / 灵感域句柄；组合根未装配时返回 `INTERNAL_ERROR` 安全错误。
pub(crate) fn resolve_topic_handles<'a>(
    state: &'a AppState,
    trace: &TraceId,
) -> Result<&'a TopicHandles, AppError> {
    state
        .topic_handles
        .as_ref()
        .ok_or_else(|| topic_not_ready(trace))
}

/// Concrete system service type shared by the system commands.
pub type AppSystemService = SystemService<
    SqliteSettingsRepository,
    SqliteSystemLogRepository,
    SqliteAuditLogRepository,
    SqliteNotificationRepository,
    SqliteMigrationRepository,
>;

/// Concrete backup/restore service type shared by the backup commands.
pub type AppBackupService = BackupRestoreService<SqliteBackupRepository, SqliteBackupOperations>;

/// Shared application state managed by Tauri.
#[derive(Default)]
pub struct AppState {
    /// Initialized during startup setup; commands read it via [`tauri::State`].
    pub service: Option<Arc<AppSystemService>>,
    /// Backup / restore service; initialized alongside the system service.
    pub backup_service: Option<Arc<AppBackupService>>,
    pub account_handles: Option<AccountHandles>,
    /// 健康检查服务（W1-06）；app_health_get 使用，未装配时命令返回安全错误。
    pub health: Option<Arc<crate::health::HealthService>>,
    pub project_handles: Option<ProjectHandles>,
    pub topic_handles: Option<TopicHandles>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use application::{ConvertInspirationInput, CreateAccountInput, CreateInspirationInput};
    use domain::topic::InspirationListQuery;
    use infra_sqlite::connection::connect;
    use infra_sqlite::migrations::MigrationRunner;
    use shared::pagination::{PageRequest, ValidatedPage};
    use shared::trace::TraceId;
    use std::path::{Path, PathBuf};

    fn temp_db_path() -> PathBuf {
        let mut path = std::env::temp_dir();
        path.push(format!(
            "creator-os-w2-01-state-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0),
        ));
        path
    }

    fn cleanup(path: &Path) {
        for suffix in ["", "-wal", "-shm"] {
            let mut file = path.to_path_buf();
            file.set_extension(format!("db{suffix}"));
            let _ = std::fs::remove_file(file);
        }
    }

    /// 装配可达性证据：组合根构造出的账号句柄必须为 `Some`，且平台字典 / 账号服务
    /// 能经真实临时 SQLite 库完成 happy path（创建账号 → 审计落库 → 读取 / 列表）。
    #[test]
    fn assembled_account_handles_are_reachable_and_succeed_happy_path() {
        let path = temp_db_path();
        let pool = tauri::async_runtime::block_on(async {
            let pool = connect(&path)
                .await
                .expect("open temporary sqlite database");
            MigrationRunner::new("0.0.0-test")
                .run(&pool)
                .await
                .expect("apply migrations on empty database");
            pool
        });
        let pool = Arc::new(pool);

        // 与 `lib.rs` setup 同一装配路径：构造句柄并注入 AppState。
        let handles = AccountHandles::assemble(pool.clone());
        let state = AppState {
            service: None,
            backup_service: None,
            account_handles: Some(handles),
            health: None,
            project_handles: None,
            topic_handles: None,
        };

        // 句柄解析（与命令层 `resolve_handles` 同一取值路径）。
        let resolved = state
            .account_handles
            .as_ref()
            .expect("account_handles 装配后必须为 Some");

        // 种子平台（直接写临时库，仅测试夹具）。
        tauri::async_runtime::block_on(async {
            sqlx::query(
                "INSERT INTO platforms (id, platform_code, platform_name, platform_type, status)
                 VALUES (?, ?, ?, 'video', 'active')",
            )
            .bind("plat-1")
            .bind("douyin")
            .bind("抖音")
            .execute(&*pool)
            .await
            .expect("seed active platform");
        });

        let platforms = tauri::async_runtime::block_on(resolved.platform.list_active())
            .expect("platform dictionary list");
        assert_eq!(platforms.len(), 1);
        assert_eq!(platforms[0].platform_code, "douyin");

        let trace = TraceId::generate();
        let input = CreateAccountInput {
            name: "我的账号".to_owned(),
            platform_id: "plat-1".to_owned(),
            account_identifier: Some("handle-1".to_owned()),
            account_type: None,
            homepage_url: None,
            positioning: None,
            content_direction: None,
            target_audience: None,
            content_style: None,
            operation_goal: None,
            business_goal: None,
            update_frequency: None,
            description: None,
            note: None,
        };
        let created =
            tauri::async_runtime::block_on(async { resolved.account.create(input, &trace).await })
                .expect("create account via assembled service");
        assert_eq!(created.status, domain::account::AccountStatus::Active);
        assert_eq!(created.revision, 1);

        // 审计行必须落库，且 trace 与命令层生成的 trace 一致。
        let persisted_trace: Option<String> = tauri::async_runtime::block_on(async {
            sqlx::query_scalar("SELECT trace_id FROM audit_logs WHERE resource_id = ?")
                .bind(&created.id)
                .fetch_optional(&*pool)
                .await
                .expect("query audit trace")
        });
        assert_eq!(persisted_trace.as_deref(), Some(trace.as_str()));

        let page: ValidatedPage = PageRequest {
            page: None,
            page_size: None,
            sort_by: None,
            sort_order: None,
        }
        .validated(&trace)
        .expect("validate page");
        let listed = tauri::async_runtime::block_on(async {
            resolved
                .account
                .list(
                    &domain::account::AccountListQuery {
                        platform_id: None,
                        status: None,
                    },
                    &page,
                )
                .await
        })
        .expect("list accounts via assembled service");
        assert_eq!(listed.total, 1);
        assert_eq!(listed.items[0].id, created.id);

        let fetched = tauri::async_runtime::block_on(async {
            resolved.account.get(&created.id, &trace).await
        })
        .expect("get account via assembled service");
        assert_eq!(fetched.name, "我的账号");

        drop(pool);
        cleanup(&path);
    }

    /// 防御性分支：句柄未装配时解析必须返回 `INTERNAL_ERROR`，不暴露内部细节。
    #[test]
    fn missing_handles_resolve_to_internal_error() {
        let state = AppState {
            service: None,
            backup_service: None,
            account_handles: None,
            health: None,
            project_handles: None,
            topic_handles: None,
        };
        let trace = TraceId::generate();
        match resolve_handles(&state, &trace) {
            Ok(_) => panic!("未装配句柄时必须返回错误"),
            Err(err) => assert_eq!(err.code, "INTERNAL_ERROR"),
        }
        match resolve_project_handles(&state, &trace) {
            Ok(_) => panic!("未装配项目句柄时必须返回错误"),
            Err(err) => assert_eq!(err.code, "INTERNAL_ERROR"),
        }
    }

    /// 装配可达性证据：组合根构造出的项目句柄必须为 `Some`，且项目服务能经真实临时
    /// SQLite 库完成 happy path（创建项目 → 阶段推进 → 建任务 / 备注 → 审计落库）。
    #[test]
    fn assembled_project_handles_are_reachable_and_succeed_happy_path() {
        let path = temp_db_path();
        let pool = tauri::async_runtime::block_on(async {
            let pool = connect(&path)
                .await
                .expect("open temporary sqlite database");
            MigrationRunner::new("0.0.0-test")
                .run(&pool)
                .await
                .expect("apply migrations on empty database");
            pool
        });
        let pool = Arc::new(pool);

        let handles = ProjectHandles::assemble(pool.clone());
        let state = AppState {
            service: None,
            backup_service: None,
            account_handles: None,
            health: None,
            project_handles: Some(handles),
            topic_handles: None,
        };
        let resolved = state
            .project_handles
            .as_ref()
            .expect("project_handles 装配后必须为 Some");

        // 种子平台与账号（直接写临时库，仅测试夹具）。
        tauri::async_runtime::block_on(async {
            sqlx::query(
                "INSERT INTO platforms (id, platform_code, platform_name, platform_type, status)
                 VALUES (?, ?, ?, 'video', 'active')",
            )
            .bind("plat-1")
            .bind("douyin")
            .bind("抖音")
            .execute(&*pool)
            .await
            .expect("seed active platform");
            sqlx::query(
                "INSERT INTO creator_accounts (id, name, platform_id, status)
                 VALUES (?, ?, ?, 'active')",
            )
            .bind("acc-1")
            .bind("我的账号")
            .bind("plat-1")
            .execute(&*pool)
            .await
            .expect("seed creator account");
        });

        let trace = TraceId::generate();
        let created = tauri::async_runtime::block_on(async {
            resolved
                .project
                .create(
                    application::CreateProjectInput {
                        project_name: "第一条视频".to_owned(),
                        creator_account_id: "acc-1".to_owned(),
                        platform_id: "plat-1".to_owned(),
                        description: None,
                        content_type: Some("video".to_owned()),
                        primary_goal: None,
                        target_audience: None,
                        planned_publish_at: None,
                    },
                    &trace,
                )
                .await
        })
        .expect("create project via assembled service");
        assert_eq!(
            created.project_status,
            domain::project::ProjectStatus::Inspiration
        );
        assert_eq!(
            created.current_stage,
            domain::project::ProjectStage::Overview
        );
        assert_eq!(created.revision, 1);

        let advanced = tauri::async_runtime::block_on(async {
            resolved
                .project
                .advance_stage(
                    application::AdvanceStageInput {
                        id: created.id.clone(),
                        expected_revision: 1,
                        target_stage: None,
                    },
                    &trace,
                )
                .await
        })
        .expect("advance project stage");
        assert_eq!(
            advanced.current_stage,
            domain::project::ProjectStage::Topics
        );
        assert_eq!(advanced.revision, 2);

        let task = tauri::async_runtime::block_on(async {
            resolved
                .project
                .create_task(
                    application::CreateTaskInput {
                        project_id: created.id.clone(),
                        task_name: "写大纲".to_owned(),
                        task_type: None,
                        priority: Some("high".to_owned()),
                        due_at: None,
                        assigned_to: None,
                    },
                    &trace,
                )
                .await
        })
        .expect("create project task");
        let note = tauri::async_runtime::block_on(async {
            resolved
                .project
                .create_note(
                    application::CreateNoteInput {
                        project_id: created.id.clone(),
                        content: "选题灵感".to_owned(),
                        note_type: None,
                    },
                    &trace,
                )
                .await
        })
        .expect("create project note");

        let tasks = tauri::async_runtime::block_on(resolved.project.list_tasks(&created.id))
            .expect("list tasks");
        assert_eq!(tasks.len(), 1);
        assert_eq!(tasks[0].id, task.id);
        let notes = tauri::async_runtime::block_on(resolved.project.list_notes(&created.id))
            .expect("list notes");
        assert_eq!(notes.len(), 1);
        assert_eq!(notes[0].id, note.id);

        // 项目创建审计行必须落库，且 trace 与命令层生成的 trace 一致。
        let persisted_trace: Option<String> = tauri::async_runtime::block_on(async {
            sqlx::query_scalar("SELECT trace_id FROM audit_logs WHERE resource_id = ?")
                .bind(&created.id)
                .fetch_optional(&*pool)
                .await
                .expect("query audit trace")
        });
        assert_eq!(persisted_trace.as_deref(), Some(trace.as_str()));

        drop(pool);
        cleanup(&path);
    }

    /// 装配可达性证据：组合根构造出的选题 / 灵感句柄必须为 `Some`，且经真实临时 SQLite
    /// 完成灵感创建 → 转选题 → 列表回读链路。
    #[test]
    fn assembled_topic_handles_are_reachable_and_succeed_happy_path() {
        let path = temp_db_path();
        let pool = tauri::async_runtime::block_on(async {
            let pool = connect(&path)
                .await
                .expect("open temporary sqlite database");
            MigrationRunner::new("0.0.0-test")
                .run(&pool)
                .await
                .expect("apply migrations on empty database");
            pool
        });
        let pool = Arc::new(pool);

        let handles = TopicHandles::assemble(pool.clone());
        let state = AppState {
            service: None,
            backup_service: None,
            account_handles: None,
            health: None,
            project_handles: None,
            topic_handles: Some(handles),
        };
        let resolved = state
            .topic_handles
            .as_ref()
            .expect("topic_handles 装配后必须为 Some");

        let trace = TraceId::generate();
        let inspiration = tauri::async_runtime::block_on(async {
            resolved
                .inspiration
                .create(
                    CreateInspirationInput {
                        title: "灵感转选题链路".to_owned(),
                        content: Some("记录真实施工过程".to_owned()),
                        source_type: None,
                        source_url: None,
                        captured_at: None,
                    },
                    &trace,
                )
                .await
        })
        .expect("create inspiration via assembled service");

        let _topic = tauri::async_runtime::block_on(async {
            resolved
                .topic
                .convert_inspiration(
                    ConvertInspirationInput {
                        inspiration_id: inspiration.id.clone(),
                        title: None,
                        core_angle: None,
                    },
                    &trace,
                )
                .await
        })
        .expect("convert inspiration to topic");

        let page: ValidatedPage = PageRequest {
            page: None,
            page_size: None,
            sort_by: None,
            sort_order: None,
        }
        .validated(&trace)
        .expect("validate page");
        let listed = tauri::async_runtime::block_on(async {
            resolved
                .inspiration
                .list(&InspirationListQuery::default(), &page)
                .await
        })
        .expect("list inspirations via assembled service");
        assert_eq!(listed.total, 1);
        assert_eq!(listed.items[0].id, inspiration.id);

        drop(pool);
        cleanup(&path);
    }
}
