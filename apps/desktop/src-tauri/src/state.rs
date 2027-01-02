//! Application state injection point.
//!
//! 账号域服务句柄由本卡组合根（`lib.rs` setup）在连接池打开与迁移跑完之后装配；
//! [`AppState::account_handles`] 为 `Some` 时，账号命令经
//! [`crate::commands::account`] 调用对应应用服务。装配缺失的防御性分支返回
//! `INTERNAL_ERROR` 安全错误，不暴露内部细节。

use std::sync::Arc;

use application::{
    AiReviewService, AiTaskService, ApprovalService, AssetService, ImportService, ProviderService,
    ScriptWritebackAdapter,
};
use application::{
    BackupRestoreService, ClaimEvidenceLinkService, CreatorAccountService, ExperimentService,
    InspirationService, OpsService, PlatformService, PredictionService, ProductionService,
    ProjectService, ResearchClaimService, ResearchEvidenceService, ResearchLinkService,
    ResearchReportService, ResearchSourceService, ResearchTaskService, ScoringService,
    ScriptService, StoryboardService, SystemService, TopicService,
};
use infra_ai::{ContextBuilder, UnavailableProviderHealthPort};
use infra_security::{InMemoryCredentialStore, UNAVAILABLE_REASON};
use infra_sqlite::account::{SqliteCreatorAccountRepository, SqlitePlatformRepository};
use infra_sqlite::asset::{
    SqliteAssetRepository, SqliteAssetTagRepository, SqliteStorageRootRepository,
};
use infra_sqlite::audit::SqliteAuditRepository;
use infra_sqlite::experiments::SqliteExperimentRepository;
use infra_sqlite::import_job::SqliteImportJobRepository;
use infra_sqlite::ops::SqliteOpsRepository;
use infra_sqlite::prediction::{SqlitePredictionModelRepository, SqlitePredictionRunRepository};
use infra_sqlite::production::SqliteProductionRepository;
use infra_sqlite::project::{
    SqliteProjectNoteRepository, SqliteProjectRepository, SqliteProjectTaskRepository,
};
use infra_sqlite::repository::{
    SqliteAiApprovalRepository, SqliteAiTaskRepository, SqliteAuditLogRepository,
    SqliteBackupRepository, SqliteMigrationRepository, SqliteNotificationRepository,
    SqliteOutboxRepository, SqliteProviderRepository, SqliteSettingsRepository,
    SqliteSystemLogRepository,
};
use infra_sqlite::research::{
    SqliteClaimEvidenceLinkRepository, SqliteResearchClaimRepository,
    SqliteResearchEvidenceRepository, SqliteResearchReportRepository,
    SqliteResearchSourceRepository, SqliteResearchTaskRepository,
    SqliteTopicResearchLinkRepository,
};
use infra_sqlite::scoring::{SqliteScoringModelRepository, SqliteScoringRunRepository};
use infra_sqlite::script::SqliteScriptRepository;
use infra_sqlite::storyboard::SqliteStoryboardRepository;
use infra_sqlite::topic::{SqliteInspirationRepository, SqliteTopicRepository};
use infra_sqlite::SqliteBackupOperations;
use infra_storage::LocalFsAdapter;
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

/// 研究域已装配的服务句柄（仓储 + 审计适配器已绑定连接池）。
pub struct ResearchHandles {
    pub task: ResearchTaskService<
        SqliteResearchTaskRepository,
        SqliteProjectRepository,
        SqliteAuditRepository,
    >,
    pub source: ResearchSourceService<
        SqliteResearchSourceRepository,
        SqliteResearchTaskRepository,
        SqliteAuditRepository,
    >,
    /// 主张服务。
    pub claim: ResearchClaimService<
        SqliteResearchClaimRepository,
        SqliteResearchTaskRepository,
        SqliteAuditRepository,
    >,
    pub evidence: ResearchEvidenceService<
        SqliteResearchEvidenceRepository,
        SqliteResearchSourceRepository,
        SqliteAuditRepository,
    >,
    /// 主张-证据关联服务。
    pub link: ClaimEvidenceLinkService<
        SqliteClaimEvidenceLinkRepository,
        SqliteResearchClaimRepository,
        SqliteResearchEvidenceRepository,
        SqliteAuditRepository,
    >,
    pub report: ResearchReportService<
        SqliteResearchReportRepository,
        SqliteResearchTaskRepository,
        SqliteAuditRepository,
    >,
    pub topic_link: ResearchLinkService<
        SqliteTopicRepository,
        SqliteResearchTaskRepository,
        SqliteResearchReportRepository,
        SqliteTopicResearchLinkRepository,
        SqliteAuditRepository,
    >,
}

impl ResearchHandles {
    /// 由连接池组装研究域服务句柄（组合根唯一装配点；`lib.rs` setup 与可达性测试共用此构造）。
    ///
    /// 构造顺序：研究任务 / 资料 / 主张 / 证据 / 关联 / 报告 / 选题关联仓储 → 审计适配器 →
    /// 各研究用例服务。仓储构造本身不触库，不会因数据库状态失败；连接打开与迁移失败已在
    /// setup 前置处理。
    pub fn assemble(pool: Arc<SqlitePool>) -> Self {
        let task_repo = SqliteResearchTaskRepository::new(pool.as_ref().clone());
        let project_repo = SqliteProjectRepository::new(pool.as_ref().clone());
        let source_repo = SqliteResearchSourceRepository::new(pool.as_ref().clone());
        let claim_repo = SqliteResearchClaimRepository::new(pool.as_ref().clone());
        let evidence_repo = SqliteResearchEvidenceRepository::new(pool.as_ref().clone());
        let link_repo = SqliteClaimEvidenceLinkRepository::new(pool.as_ref().clone());
        let report_repo = SqliteResearchReportRepository::new(pool.as_ref().clone());
        let topic_repo = SqliteTopicRepository::new(pool.as_ref().clone());
        let topic_link_repo = SqliteTopicResearchLinkRepository::new(pool.as_ref().clone());
        let audit_repo = SqliteAuditRepository::new(pool.as_ref().clone());

        Self {
            task: ResearchTaskService::new(task_repo.clone(), project_repo, audit_repo.clone()),
            source: ResearchSourceService::new(
                source_repo.clone(),
                task_repo.clone(),
                audit_repo.clone(),
            ),
            claim: ResearchClaimService::new(
                claim_repo.clone(),
                task_repo.clone(),
                audit_repo.clone(),
            ),
            evidence: ResearchEvidenceService::new(
                evidence_repo.clone(),
                source_repo.clone(),
                audit_repo.clone(),
            ),
            link: ClaimEvidenceLinkService::new(
                link_repo,
                claim_repo,
                evidence_repo,
                audit_repo.clone(),
            ),
            report: ResearchReportService::new(
                report_repo.clone(),
                task_repo.clone(),
                audit_repo.clone(),
            ),
            topic_link: ResearchLinkService::new(
                topic_repo,
                task_repo,
                report_repo,
                topic_link_repo,
                audit_repo,
            ),
        }
    }
}

pub(crate) fn research_not_ready(trace: &TraceId) -> AppError {
    AppError::new(
        ErrorCode::INTERNAL_ERROR,
        "研究服务尚未初始化",
        None,
        trace.clone(),
    )
}

/// 评分域已装配的服务句柄（仓储 + 审计适配器已绑定连接池）。
pub struct ScoringHandles {
    pub service: ScoringService<
        SqliteScoringModelRepository,
        SqliteScoringRunRepository,
        SqliteAuditRepository,
    >,
}

impl ScoringHandles {
    /// 由连接池组装评分域服务句柄（组合根唯一装配点）。
    pub fn assemble(pool: Arc<SqlitePool>) -> Self {
        let model_repo = SqliteScoringModelRepository::new(pool.as_ref().clone());
        let run_repo = SqliteScoringRunRepository::new(pool.as_ref().clone());
        let audit_repo = SqliteAuditRepository::new(pool.as_ref().clone());
        Self {
            service: ScoringService::new(model_repo, run_repo, audit_repo),
        }
    }
}

pub(crate) fn scoring_not_ready(trace: &TraceId) -> AppError {
    AppError::new(
        ErrorCode::INTERNAL_ERROR,
        "评分服务尚未初始化",
        None,
        trace.clone(),
    )
}

/// 预测域已装配的服务句柄（仓储 + 审计适配器已绑定连接池）。
pub struct PredictionHandles {
    pub service: PredictionService<
        SqlitePredictionModelRepository,
        SqlitePredictionRunRepository,
        SqliteAuditRepository,
    >,
}

impl PredictionHandles {
    /// 由连接池组装预测域服务句柄（组合根唯一装配点）。
    pub fn assemble(pool: Arc<SqlitePool>) -> Self {
        let model_repo = SqlitePredictionModelRepository::new(pool.as_ref().clone());
        let run_repo = SqlitePredictionRunRepository::new(pool.as_ref().clone());
        let audit_repo = SqliteAuditRepository::new(pool.as_ref().clone());
        Self {
            service: PredictionService::new(model_repo, run_repo, audit_repo),
        }
    }
}

/// 发布 / 运营域已装配的服务句柄（仓储 + 审计适配器已绑定连接池）。
pub struct OpsHandles {
    pub service: OpsService<SqliteOpsRepository, SqliteAuditRepository>,
}

impl OpsHandles {
    /// 由连接池组装发布 / 运营域服务句柄（组合根唯一装配点）。
    pub fn assemble(pool: Arc<SqlitePool>) -> Self {
        let ops_repo = SqliteOpsRepository::new(pool.as_ref().clone());
        let audit_repo = SqliteAuditRepository::new(pool.as_ref().clone());
        Self {
            service: OpsService::new(ops_repo, audit_repo),
        }
    }
}

/// 创作实验域已装配的服务句柄（仓储 + 审计适配器已绑定连接池）。
pub struct ExperimentHandles {
    pub service: ExperimentService<SqliteExperimentRepository, SqliteAuditRepository>,
}

impl ExperimentHandles {
    /// 由连接池组装创作实验域服务句柄（组合根唯一装配点）。
    pub fn assemble(pool: Arc<SqlitePool>) -> Self {
        let experiment_repo = SqliteExperimentRepository::new(pool.as_ref().clone());
        let audit_repo = SqliteAuditRepository::new(pool.as_ref().clone());
        Self {
            service: ExperimentService::new(experiment_repo, audit_repo),
        }
    }
}

pub(crate) fn prediction_not_ready(trace: &TraceId) -> AppError {
    AppError::new(
        ErrorCode::INTERNAL_ERROR,
        "预测服务尚未初始化",
        None,
        trace.clone(),
    )
}

/// 文案域已装配的服务句柄（仓储 + 审计适配器已绑定连接池）。
pub struct ScriptHandles {
    pub script:
        ScriptService<SqliteScriptRepository, SqliteProjectRepository, SqliteAuditRepository>,
}

impl ScriptHandles {
    /// 由连接池组装文案域服务句柄（组合根唯一装配点；`lib.rs` setup 与可达性测试共用此构造）。
    ///
    /// 构造顺序：文案仓储 → 项目仓储 → 审计适配器 → 文案服务。仓储构造本身不触库，
    /// 不会因数据库状态失败；连接打开与迁移失败已在 setup 前置处理。
    pub fn assemble(pool: Arc<SqlitePool>) -> Self {
        let script_repo = SqliteScriptRepository::new(pool.as_ref().clone());
        let project_repo = SqliteProjectRepository::new(pool.as_ref().clone());
        let audit_repo = SqliteAuditRepository::new(pool.as_ref().clone());
        Self {
            script: ScriptService::new(script_repo, project_repo, audit_repo),
        }
    }
}

pub(crate) fn script_not_ready(trace: &TraceId) -> AppError {
    AppError::new(
        ErrorCode::INTERNAL_ERROR,
        "文案服务尚未初始化",
        None,
        trace.clone(),
    )
}

/// 解析文案域句柄；组合根未装配时返回 `INTERNAL_ERROR` 安全错误。
pub(crate) fn resolve_script_handles<'a>(
    state: &'a AppState,
    trace: &TraceId,
) -> Result<&'a ScriptHandles, AppError> {
    state
        .script_handles
        .as_ref()
        .ok_or_else(|| script_not_ready(trace))
}

/// 分镜域已装配的服务句柄（仓储 + 审计适配器已绑定连接池）。
pub struct StoryboardHandles {
    pub storyboard: StoryboardService<
        SqliteStoryboardRepository,
        SqliteProjectRepository,
        SqliteScriptRepository,
        SqliteAuditRepository,
    >,
}

impl StoryboardHandles {
    /// 由连接池组装分镜域服务句柄（组合根唯一装配点；`lib.rs` setup 与可达性测试共用此构造）。
    ///
    /// 构造顺序：分镜仓储 → 项目 / 文案仓储（归属校验）→ 审计适配器 → 分镜服务。
    /// 仓储构造本身不触库，不会因数据库状态失败；连接打开与迁移失败已在 setup 前置处理。
    pub fn assemble(pool: Arc<SqlitePool>) -> Self {
        let storyboard_repo = SqliteStoryboardRepository::new(pool.as_ref().clone());
        let project_repo = SqliteProjectRepository::new(pool.as_ref().clone());
        let script_repo = SqliteScriptRepository::new(pool.as_ref().clone());
        let audit_repo = SqliteAuditRepository::new(pool.as_ref().clone());
        Self {
            storyboard: StoryboardService::new(
                storyboard_repo,
                project_repo,
                script_repo,
                audit_repo,
            ),
        }
    }
}

pub(crate) fn storyboard_not_ready(trace: &TraceId) -> AppError {
    AppError::new(
        ErrorCode::INTERNAL_ERROR,
        "分镜服务尚未初始化",
        None,
        trace.clone(),
    )
}

/// 解析分镜域句柄；组合根未装配时返回 `INTERNAL_ERROR` 安全错误。
pub(crate) fn resolve_storyboard_handles<'a>(
    state: &'a AppState,
    trace: &TraceId,
) -> Result<&'a StoryboardHandles, AppError> {
    state
        .storyboard_handles
        .as_ref()
        .ok_or_else(|| storyboard_not_ready(trace))
}

/// 制作域已装配的服务句柄（仓储 + 审计适配器已绑定连接池）。
pub struct ProductionHandles {
    pub production: ProductionService<
        SqliteProductionRepository,
        SqliteProjectRepository,
        SqliteAssetRepository,
        SqliteAuditRepository,
    >,
}

impl ProductionHandles {
    /// 由连接池组装制作域服务句柄（组合根唯一装配点；`lib.rs` setup 与可达性测试共用此构造）。
    ///
    /// 构造顺序：制作仓储 → 项目 / 素材仓储（归属与素材校验）→ 审计适配器 → 制作服务。
    /// 仓储构造本身不触库，不会因数据库状态失败；连接打开与迁移失败已在 setup 前置处理。
    pub fn assemble(pool: Arc<SqlitePool>) -> Self {
        let production_repo = SqliteProductionRepository::new(pool.as_ref().clone());
        let project_repo = SqliteProjectRepository::new(pool.as_ref().clone());
        let asset_repo = SqliteAssetRepository::new(pool.as_ref().clone());
        let audit_repo = SqliteAuditRepository::new(pool.as_ref().clone());
        Self {
            production: ProductionService::new(
                production_repo,
                project_repo,
                asset_repo,
                audit_repo,
            ),
        }
    }
}

pub(crate) fn production_not_ready(trace: &TraceId) -> AppError {
    AppError::new(
        ErrorCode::INTERNAL_ERROR,
        "制作服务尚未初始化",
        None,
        trace.clone(),
    )
}

/// 解析制作域句柄；组合根未装配时返回 `INTERNAL_ERROR` 安全错误。
pub(crate) fn resolve_production_handles<'a>(
    state: &'a AppState,
    trace: &TraceId,
) -> Result<&'a ProductionHandles, AppError> {
    state
        .production_handles
        .as_ref()
        .ok_or_else(|| production_not_ready(trace))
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

/// 解析研究域句柄；组合根未装配时返回 `INTERNAL_ERROR` 安全错误。
pub(crate) fn resolve_research_handles<'a>(
    state: &'a AppState,
    trace: &TraceId,
) -> Result<&'a ResearchHandles, AppError> {
    state
        .research_handles
        .as_ref()
        .ok_or_else(|| research_not_ready(trace))
}

/// 解析评分域句柄；组合根未装配时返回 `INTERNAL_ERROR` 安全错误。
pub(crate) fn resolve_scoring_handles<'a>(
    state: &'a AppState,
    trace: &TraceId,
) -> Result<&'a ScoringHandles, AppError> {
    state
        .scoring_handles
        .as_ref()
        .ok_or_else(|| scoring_not_ready(trace))
}

/// 解析预测域句柄；组合根未装配时返回 `INTERNAL_ERROR` 安全错误。
pub(crate) fn resolve_prediction_handles<'a>(
    state: &'a AppState,
    trace: &TraceId,
) -> Result<&'a PredictionHandles, AppError> {
    state
        .prediction_handles
        .as_ref()
        .ok_or_else(|| prediction_not_ready(trace))
}

/// 发布 / 运营域未就绪错误。
pub(crate) fn ops_not_ready(trace: &TraceId) -> AppError {
    AppError::new(
        ErrorCode::INTERNAL_ERROR,
        "发布 / 运营服务尚未初始化",
        None,
        trace.clone(),
    )
}

/// 解析发布 / 运营域句柄；组合根未装配时返回 `INTERNAL_ERROR` 安全错误。
pub(crate) fn resolve_ops_handles<'a>(
    state: &'a AppState,
    trace: &TraceId,
) -> Result<&'a OpsHandles, AppError> {
    state
        .ops_handles
        .as_ref()
        .ok_or_else(|| ops_not_ready(trace))
}

/// 创作实验域未就绪错误。
pub(crate) fn experiment_not_ready(trace: &TraceId) -> AppError {
    AppError::new(
        ErrorCode::INTERNAL_ERROR,
        "创作实验服务尚未初始化",
        None,
        trace.clone(),
    )
}

/// 解析创作实验域句柄；组合根未装配时返回 `INTERNAL_ERROR` 安全错误。
pub(crate) fn resolve_experiment_handles<'a>(
    state: &'a AppState,
    trace: &TraceId,
) -> Result<&'a ExperimentHandles, AppError> {
    state
        .experiment_handles
        .as_ref()
        .ok_or_else(|| experiment_not_ready(trace))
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

/// 存储根 / 素材域已装配的服务句柄。
pub struct AssetHandles {
    pub asset: AssetService<
        SqliteAssetRepository,
        SqliteStorageRootRepository,
        SqliteAssetTagRepository,
        LocalFsAdapter,
        SqliteAuditRepository,
    >,
    pub import: ImportService<
        SqliteImportJobRepository,
        SqliteAssetRepository,
        SqliteStorageRootRepository,
        LocalFsAdapter,
        SqliteOutboxRepository,
        SqliteAuditRepository,
    >,
}

impl AssetHandles {
    pub fn assemble(pool: Arc<SqlitePool>) -> Self {
        let pool = pool.as_ref().clone();
        let asset_repo = SqliteAssetRepository::new(pool.clone());
        let root_repo = SqliteStorageRootRepository::new(pool.clone());
        let tag_repo = SqliteAssetTagRepository::new(pool.clone());
        let import_repo = SqliteImportJobRepository::new(pool.clone());
        let outbox_repo = SqliteOutboxRepository::new(pool.clone());
        let audit_repo = SqliteAuditRepository::new(pool.clone());
        let storage = LocalFsAdapter::new();
        Self {
            asset: AssetService::new(
                asset_repo.clone(),
                root_repo.clone(),
                tag_repo,
                storage.clone(),
                audit_repo.clone(),
            ),
            import: ImportService::new(
                import_repo,
                asset_repo,
                root_repo,
                storage,
                outbox_repo,
                audit_repo,
            ),
        }
    }
}

pub(crate) fn asset_not_ready(trace: &TraceId) -> AppError {
    AppError::new(
        ErrorCode::INTERNAL_ERROR,
        "素材服务尚未初始化",
        None,
        trace.clone(),
    )
}

pub(crate) fn resolve_asset_handles<'a>(
    state: &'a AppState,
    trace: &TraceId,
) -> Result<&'a AssetHandles, AppError> {
    state
        .asset_handles
        .as_ref()
        .ok_or_else(|| asset_not_ready(trace))
}

/// AI 任务域已装配的服务句柄（任务仓储 + Outbox + 上下文构建适配器）。
pub struct AiTaskHandles {
    pub task: AiTaskService<SqliteAiTaskRepository, SqliteOutboxRepository, ContextBuilder>,
    pub review: AiReviewService<
        SqliteAiTaskRepository,
        SqliteOutboxRepository,
        SqliteAuditRepository,
        ScriptWritebackAdapter<
            SqliteScriptRepository,
            SqliteProjectRepository,
            SqliteAuditRepository,
        >,
    >,
}

impl AiTaskHandles {
    /// 由连接池组装 AI 任务服务句柄（组合根唯一装配点；`lib.rs` setup 与可达性测试共用此构造）。
    pub fn assemble(pool: Arc<SqlitePool>) -> Self {
        let task_repo = SqliteAiTaskRepository::new(pool.as_ref().clone());
        let task_repo_review = SqliteAiTaskRepository::new(pool.as_ref().clone());
        let outbox_repo = SqliteOutboxRepository::new(pool.as_ref().clone());
        let outbox_repo_review = SqliteOutboxRepository::new(pool.as_ref().clone());
        let audit_repo = SqliteAuditRepository::new(pool.as_ref().clone());
        let audit_repo_script = SqliteAuditRepository::new(pool.as_ref().clone());
        let script_repo = SqliteScriptRepository::new(pool.as_ref().clone());
        let project_repo = SqliteProjectRepository::new(pool.as_ref().clone());
        let context = ContextBuilder::new();

        let script_service = ScriptService::new(script_repo, project_repo, audit_repo_script);
        let writeback = ScriptWritebackAdapter::new(script_service);
        let review =
            AiReviewService::new(task_repo_review, outbox_repo_review, audit_repo, writeback);

        Self {
            task: AiTaskService::new(task_repo, outbox_repo, context),
            review,
        }
    }
}

/// 执行前审批域已装配的服务句柄（仓储 + Outbox + 审计适配器已绑定连接池）。
pub struct ApprovalHandles {
    pub approval:
        ApprovalService<SqliteAiApprovalRepository, SqliteOutboxRepository, SqliteAuditRepository>,
}

impl ApprovalHandles {
    /// 由连接池组装审批域服务句柄（组合根唯一装配点；`lib.rs` setup 与可达性测试共用此构造）。
    ///
    /// 构造顺序：审批仓储 → Outbox 仓储 → 审计适配器 → 审批服务。仓储构造本身不触库，
    /// 不会因数据库状态失败；连接打开与迁移失败已在 setup 前置处理。
    pub fn assemble(pool: Arc<SqlitePool>) -> Self {
        let approval_repo = SqliteAiApprovalRepository::new(pool.as_ref().clone());
        let outbox_repo = SqliteOutboxRepository::new(pool.as_ref().clone());
        let audit_repo = SqliteAuditRepository::new(pool.as_ref().clone());
        Self {
            approval: ApprovalService::new(approval_repo, outbox_repo, audit_repo),
        }
    }
}

pub(crate) fn ai_task_not_ready(trace: &TraceId) -> AppError {
    AppError::new(
        ErrorCode::INTERNAL_ERROR,
        "AI 任务服务尚未初始化",
        None,
        trace.clone(),
    )
}

pub(crate) fn approval_not_ready(trace: &TraceId) -> AppError {
    AppError::new(
        ErrorCode::INTERNAL_ERROR,
        "审批服务尚未初始化",
        None,
        trace.clone(),
    )
}

pub(crate) fn resolve_ai_task_handles<'a>(
    state: &'a AppState,
    trace: &TraceId,
) -> Result<&'a AiTaskHandles, AppError> {
    state
        .ai_task_handles
        .as_ref()
        .ok_or_else(|| ai_task_not_ready(trace))
}

/// 解析审批域句柄；组合根未装配时返回 `INTERNAL_ERROR` 安全错误。
pub(crate) fn resolve_approval_handles<'a>(
    state: &'a AppState,
    trace: &TraceId,
) -> Result<&'a ApprovalHandles, AppError> {
    state
        .approval_handles
        .as_ref()
        .ok_or_else(|| approval_not_ready(trace))
}

/// Provider / 模型目录 / 凭据引用域已装配的服务句柄。
pub struct ProviderHandles {
    pub provider: ProviderService<
        SqliteProviderRepository,
        SqliteAuditRepository,
        InMemoryCredentialStore,
        UnavailableProviderHealthPort,
    >,
}

impl ProviderHandles {
    /// 由连接池组装 Provider 域服务句柄（组合根唯一装配点）。
    ///
    /// 凭据存储当前注入不可用模式的内存占位：OS keyring 后端经 W0 批准后替换，
    /// 不伪造成功；健康检查占位适配器返回明确不可用错误，真实协议适配器在 W3-11 落地。
    pub fn assemble(pool: Arc<SqlitePool>) -> Self {
        let provider_repo = SqliteProviderRepository::new(pool.as_ref().clone());
        let audit_repo = SqliteAuditRepository::new(pool.as_ref().clone());
        let store = InMemoryCredentialStore::unavailable(UNAVAILABLE_REASON);
        let health = UnavailableProviderHealthPort::new();
        Self {
            provider: ProviderService::new(provider_repo, audit_repo, store, health),
        }
    }
}

pub(crate) fn provider_not_ready(trace: &TraceId) -> AppError {
    AppError::new(
        ErrorCode::INTERNAL_ERROR,
        "Provider 服务尚未初始化",
        None,
        trace.clone(),
    )
}

/// 解析 Provider 域句柄；组合根未装配时返回 `INTERNAL_ERROR` 安全错误。
pub(crate) fn resolve_provider_handles<'a>(
    state: &'a AppState,
    trace: &TraceId,
) -> Result<&'a ProviderHandles, AppError> {
    state
        .provider_handles
        .as_ref()
        .ok_or_else(|| provider_not_ready(trace))
}

/// Shared application state managed by Tauri.
#[derive(Default)]
pub struct AppState {
    /// Initialized during startup setup; commands read it via [`tauri::State`].
    pub service: Option<Arc<AppSystemService>>,
    /// Backup / restore service; initialized alongside the system service.
    pub backup_service: Option<Arc<AppBackupService>>,
    pub account_handles: Option<AccountHandles>,
    pub approval_handles: Option<ApprovalHandles>,
    /// 健康检查服务（W1-06）；app_health_get 使用，未装配时命令返回安全错误。
    pub health: Option<Arc<crate::health::HealthService>>,
    pub project_handles: Option<ProjectHandles>,
    pub topic_handles: Option<TopicHandles>,
    pub research_handles: Option<ResearchHandles>,
    pub asset_handles: Option<AssetHandles>,
    pub script_handles: Option<ScriptHandles>,
    pub ai_task_handles: Option<AiTaskHandles>,
    pub storyboard_handles: Option<StoryboardHandles>,
    pub production_handles: Option<ProductionHandles>,
    pub scoring_handles: Option<ScoringHandles>,
    pub prediction_handles: Option<PredictionHandles>,
    pub provider_handles: Option<ProviderHandles>,
    pub ops_handles: Option<OpsHandles>,
    pub experiment_handles: Option<ExperimentHandles>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use application::{
        ConvertInspirationInput, CreateAccountInput, CreateInspirationInput, TopicResearchLinkInput,
    };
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
            approval_handles: None,
            health: None,
            project_handles: None,
            topic_handles: None,
            research_handles: None,
            asset_handles: None,
            script_handles: None,
            ai_task_handles: None,
            storyboard_handles: None,
            production_handles: None,
            scoring_handles: None,
            prediction_handles: None,
            provider_handles: None,
            ops_handles: None,
            experiment_handles: None,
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
            approval_handles: None,
            health: None,
            project_handles: None,
            topic_handles: None,
            research_handles: None,
            asset_handles: None,
            script_handles: None,
            ai_task_handles: None,
            storyboard_handles: None,
            production_handles: None,
            scoring_handles: None,
            prediction_handles: None,
            provider_handles: None,
            ops_handles: None,
            experiment_handles: None,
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
            approval_handles: None,
            health: None,
            project_handles: Some(handles),
            topic_handles: None,
            research_handles: None,
            asset_handles: None,
            script_handles: None,
            ai_task_handles: None,
            storyboard_handles: None,
            production_handles: None,
            scoring_handles: None,
            prediction_handles: None,
            provider_handles: None,
            ops_handles: None,
            experiment_handles: None,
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
            approval_handles: None,
            health: None,
            project_handles: None,
            topic_handles: Some(handles),
            research_handles: None,
            asset_handles: None,
            script_handles: None,
            ai_task_handles: None,
            storyboard_handles: None,
            production_handles: None,
            scoring_handles: None,
            prediction_handles: None,
            provider_handles: None,
            ops_handles: None,
            experiment_handles: None,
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

    /// 装配可达性证据：组合根构造出的研究句柄必须为 `Some`，且经真实临时 SQLite
    /// 完成 任务 → 资料 → 证据 → 主张 → 关联 → 报告（版本创建 + 恢复为新版本）→ 选题关联 链路。
    #[test]
    fn assembled_research_handles_are_reachable_and_succeed_happy_path() {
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

        let handles = ResearchHandles::assemble(pool.clone());
        let state = AppState {
            service: None,
            backup_service: None,
            account_handles: None,
            approval_handles: None,
            health: None,
            project_handles: None,
            topic_handles: None,
            research_handles: Some(handles),
            asset_handles: None,
            script_handles: None,
            ai_task_handles: None,
            storyboard_handles: None,
            production_handles: None,
            scoring_handles: None,
            prediction_handles: None,
            provider_handles: None,
            ops_handles: None,
            experiment_handles: None,
        };
        let resolved = state
            .research_handles
            .as_ref()
            .expect("research_handles 装配后必须为 Some");

        // 种子平台 / 账号 / 项目 / 选题（直接写临时库，仅测试夹具）。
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
            sqlx::query(
                "INSERT INTO content_projects (id, project_code, project_name, creator_account_id, platform_id, created_at, updated_at)
                 VALUES (?, ?, ?, ?, ?, CURRENT_TIMESTAMP, CURRENT_TIMESTAMP)",
            )
            .bind("proj-1")
            .bind("P-1")
            .bind("第一条视频")
            .bind("acc-1")
            .bind("plat-1")
            .execute(&*pool)
            .await
            .expect("seed content project");
            sqlx::query(
                "INSERT INTO topics (id, title, created_at, updated_at) VALUES (?, ?, CURRENT_TIMESTAMP, CURRENT_TIMESTAMP)",
            )
                .bind("topic-1")
                .bind("研究关联选题")
                .execute(&*pool)
                .await
                .expect("seed topic");
        });

        let trace = TraceId::generate();

        let task = tauri::async_runtime::block_on(async {
            resolved
                .task
                .create(
                    application::CreateResearchTaskInput {
                        project_id: "proj-1".to_owned(),
                        title: "外墙板市场调研".to_owned(),
                        research_question: Some("本地市场需求如何？".to_owned()),
                        objective: None,
                        scope: None,
                    },
                    &trace,
                )
                .await
        })
        .expect("create research task");
        assert_eq!(
            task.task_status,
            domain::research::ResearchTaskStatus::PendingResearch
        );

        let source = tauri::async_runtime::block_on(async {
            resolved
                .source
                .create(
                    application::CreateResearchSourceInput {
                        research_task_id: task.id.clone(),
                        source_type: Some("industry".to_owned()),
                        title: "行业研究报告".to_owned(),
                        author: None,
                        publisher: None,
                        publication_date: None,
                        source_url: None,
                        doi: None,
                        isbn: None,
                        document_asset_id: None,
                        source_status: None,
                    },
                    &trace,
                )
                .await
        })
        .expect("create research source");

        let evidence = tauri::async_runtime::block_on(async {
            resolved
                .evidence
                .create(
                    application::CreateResearchEvidenceInput {
                        research_source_id: source.id.clone(),
                        evidence_grade: "B".to_owned(),
                        methodology: None,
                        sample_description: None,
                        applicable_scope: None,
                        limitations: None,
                        verification_status: None,
                    },
                    &trace,
                )
                .await
        })
        .expect("create B-grade evidence");
        assert_eq!(evidence.evidence_grade, domain::research::EvidenceGrade::B);

        let claim = tauri::async_runtime::block_on(async {
            resolved
                .claim
                .create(
                    application::CreateResearchClaimInput {
                        research_task_id: task.id.clone(),
                        claim_text: "本地外墙板需求稳定".to_owned(),
                        confidence_level: None,
                        limitations: None,
                    },
                    &trace,
                )
                .await
        })
        .expect("create research claim");

        let link = tauri::async_runtime::block_on(async {
            resolved
                .link
                .add(
                    application::CreateClaimEvidenceLinkInput {
                        claim_id: claim.id.clone(),
                        evidence_id: evidence.id.clone(),
                        support_type: "supports".to_owned(),
                        relevance_note: None,
                    },
                    &trace,
                )
                .await
        })
        .expect("link claim to evidence");
        assert_eq!(link.support_type, domain::research::SupportType::Supports);

        let report = tauri::async_runtime::block_on(async {
            resolved
                .report
                .create(
                    application::CreateResearchReportInput {
                        research_task_id: task.id.clone(),
                        title: "首版研究报告".to_owned(),
                        content: "报告正文".to_owned(),
                    },
                    &trace,
                )
                .await
        })
        .expect("create research report");

        let versions = tauri::async_runtime::block_on(resolved.report.list_versions(&report.id))
            .expect("list report versions");
        assert_eq!(versions.len(), 1);
        assert_eq!(versions[0].version_number, 1);

        let restored = tauri::async_runtime::block_on(async {
            resolved
                .report
                .restore_version(
                    application::RestoreReportVersionInput {
                        id: report.id.clone(),
                        source_version_id: versions[0].id.clone(),
                        created_by: None,
                    },
                    &trace,
                )
                .await
        })
        .expect("restore as new version");
        assert_eq!(restored.version_number, 2);
        assert_eq!(
            restored.restored_from_version_id,
            Some(versions[0].id.clone())
        );

        let versions_after =
            tauri::async_runtime::block_on(resolved.report.list_versions(&report.id))
                .expect("list versions after restore");
        assert_eq!(versions_after.len(), 2);
        assert_eq!(versions_after[0].id, versions[0].id);
        assert_eq!(versions_after[1].id, restored.id);

        tauri::async_runtime::block_on(async {
            resolved
                .topic_link
                .link(
                    TopicResearchLinkInput {
                        topic_id: "topic-1".to_owned(),
                        research_task_id: Some(task.id.clone()),
                        research_report_id: None,
                        relation_type: None,
                    },
                    &trace,
                )
                .await
        })
        .expect("link topic to research task");

        // AI 推断不得标记为 A 级证据（docs/15 §3.2）。
        let ai_source = tauri::async_runtime::block_on(async {
            resolved
                .source
                .create(
                    application::CreateResearchSourceInput {
                        research_task_id: task.id.clone(),
                        source_type: Some("ai_generated".to_owned()),
                        title: "AI 推断资料".to_owned(),
                        author: None,
                        publisher: None,
                        publication_date: None,
                        source_url: None,
                        doi: None,
                        isbn: None,
                        document_asset_id: None,
                        source_status: None,
                    },
                    &trace,
                )
                .await
        })
        .expect("create ai-generated source");
        let ai_evidence = tauri::async_runtime::block_on(async {
            resolved
                .evidence
                .create(
                    application::CreateResearchEvidenceInput {
                        research_source_id: ai_source.id.clone(),
                        evidence_grade: "A".to_owned(),
                        methodology: None,
                        sample_description: None,
                        applicable_scope: None,
                        limitations: None,
                        verification_status: None,
                    },
                    &trace,
                )
                .await
        });
        assert!(ai_evidence.is_err());

        drop(pool);
        cleanup(&path);
    }

    /// 装配可达性证据：组合根构造出的文案句柄必须为 `Some`，且经真实临时 SQLite
    /// 完成 创建文案（版本 1）→ 追加版本 → 对比 → 恢复为新版本 链路。
    #[test]
    fn assembled_script_handles_are_reachable_and_succeed_happy_path() {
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

        let handles = ScriptHandles::assemble(pool.clone());
        let state = AppState {
            service: None,
            backup_service: None,
            account_handles: None,
            approval_handles: None,
            health: None,
            project_handles: None,
            topic_handles: None,
            research_handles: None,
            asset_handles: None,
            script_handles: Some(handles),
            ai_task_handles: None,
            storyboard_handles: None,
            production_handles: None,
            scoring_handles: None,
            prediction_handles: None,
            provider_handles: None,
            ops_handles: None,
            experiment_handles: None,
        };
        let resolved = state
            .script_handles
            .as_ref()
            .expect("script_handles 装配后必须为 Some");

        // 种子平台 / 账号 / 项目（直接写临时库，仅测试夹具）。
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
            sqlx::query(
                "INSERT INTO content_projects (id, project_code, project_name, creator_account_id, platform_id, created_at, updated_at)
                 VALUES (?, ?, ?, ?, ?, CURRENT_TIMESTAMP, CURRENT_TIMESTAMP)",
            )
            .bind("proj-1")
            .bind("P-1")
            .bind("第一条视频")
            .bind("acc-1")
            .bind("plat-1")
            .execute(&*pool)
            .await
            .expect("seed content project");
        });

        let trace = TraceId::generate();
        let opening = r#"{"schema_version":1,"type":"doc","content":[{"type":"paragraph","content":[{"type":"text","text":"开场三句话"}]}]}"#;

        let script = tauri::async_runtime::block_on(async {
            resolved
                .script
                .create(
                    application::CreateScriptInput {
                        project_id: "proj-1".to_owned(),
                        title: "首版文案".to_owned(),
                        opening: opening.to_owned(),
                        body: String::new(),
                        ending: String::new(),
                        call_to_action: String::new(),
                        publish_caption: String::new(),
                        hashtags: vec!["施工过程".to_owned()],
                        change_summary: None,
                        version_source: domain::script::ScriptVersionSource::Manual,
                    },
                    &trace,
                )
                .await
        })
        .expect("create script via assembled service");
        assert_eq!(script.revision, 1);

        let versions = tauri::async_runtime::block_on(resolved.script.list_versions(&script.id))
            .expect("list script versions");
        assert_eq!(versions.len(), 1);
        assert_eq!(versions[0].version_number, 1);
        assert!(!versions[0].plain_text.is_empty());

        let v2 = tauri::async_runtime::block_on(async {
            resolved
                .script
                .add_version(
                    application::AddScriptVersionInput {
                        script_id: script.id.clone(),
                        expected_revision: 1,
                        title: None,
                        opening: opening.to_owned(),
                        body: String::new(),
                        ending: String::new(),
                        call_to_action: String::new(),
                        publish_caption: String::new(),
                        hashtags: Vec::new(),
                        change_summary: Some("第二次编辑".to_owned()),
                        version_source: domain::script::ScriptVersionSource::Ai,
                    },
                    &trace,
                )
                .await
        })
        .expect("add second version");
        assert_eq!(v2.version_number, 2);

        let (source, target) = tauri::async_runtime::block_on(async {
            resolved
                .script
                .compare(&script.id, &versions[0].id, &v2.id, &trace)
                .await
        })
        .expect("compare two versions");
        assert_eq!(source.id, versions[0].id);
        assert_eq!(target.id, v2.id);

        let restored = tauri::async_runtime::block_on(async {
            resolved
                .script
                .restore_version(
                    application::RestoreScriptVersionInput {
                        id: script.id.clone(),
                        source_version_id: versions[0].id.clone(),
                        created_by: None,
                    },
                    &trace,
                )
                .await
        })
        .expect("restore as new version");
        assert_eq!(restored.version_number, 3);
        assert_eq!(
            restored.restored_from_version_id,
            Some(versions[0].id.clone())
        );
        assert_eq!(
            restored.version_source,
            domain::script::ScriptVersionSource::Restore
        );

        // 乐观锁冲突：revision 已推进到 3，再用旧 revision 追加版本必须返回
        // OPTIMISTIC_LOCK_FAILED，且历史版本不被覆盖。
        let conflict = tauri::async_runtime::block_on(async {
            resolved
                .script
                .add_version(
                    application::AddScriptVersionInput {
                        script_id: script.id.clone(),
                        expected_revision: 1,
                        title: None,
                        opening: String::new(),
                        body: String::new(),
                        ending: String::new(),
                        call_to_action: String::new(),
                        publish_caption: String::new(),
                        hashtags: Vec::new(),
                        change_summary: None,
                        version_source: domain::script::ScriptVersionSource::Manual,
                    },
                    &trace,
                )
                .await
        });
        assert!(conflict.is_err());
        assert_eq!(
            conflict.expect_err("conflict must fail").code,
            "OPTIMISTIC_LOCK_FAILED"
        );

        // 富文本清洗：未清洗 HTML（<script>）入库前必须被服务端拒绝。
        let dirty = tauri::async_runtime::block_on(async {
            resolved
                .script
                .create(
                    application::CreateScriptInput {
                        project_id: "proj-1".to_owned(),
                        title: "脏 HTML 文案".to_owned(),
                        opening: r#"{"schema_version":1,"type":"doc","content":[{"type":"text","text":"<script>alert(1)</script>"}]}"#.to_owned(),
                        body: String::new(),
                        ending: String::new(),
                        call_to_action: String::new(),
                        publish_caption: String::new(),
                        hashtags: Vec::new(),
                        change_summary: None,
                        version_source: domain::script::ScriptVersionSource::Manual,
                    },
                    &trace,
                )
                .await
        });
        assert!(dirty.is_err());
        assert_eq!(
            dirty.expect_err("dirty html must fail").code,
            "VALIDATION_FAILED"
        );

        drop(pool);
        cleanup(&path);
    }
}
