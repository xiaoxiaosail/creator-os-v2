//! 内容项目子域模型与端口（PROJ-001/002，docs/02 §5.1；docs/04 §5.2、V1.2.2–V1.2.4、V1.2.10、V1.2.13）。
//!
//! 本模块只承载领域实体、项目状态 / 阶段状态机、列表查询条件与仓储 / 审计端口；
//! 不出现 SQL、运行时或 IPC 类型（docs/06 §5.1）。SQLite 适配器在 `infra-sqlite` 实现。
//!
//! 状态机口径：
//! - [`ProjectStatus`]：PRD PROJ-001 列出的 15 个业务状态；合法转移沿生产流水线向前，
//!   可暂停 / 废弃，归档 / 废弃为终态；非法跳转 / 回退由 [`ProjectStatus::transition`] 拒绝。
//! - [`ProjectStage`]：docs/18 §3.2 工作台 14 个阶段标签；阶段推进只能到相邻下一阶段，
//!   不可跳步、不可回退（docs/05 §4.4 标签可自由查看，但进度阶段推进受规则校验）。

use serde::Serialize;
use shared::audit::AuditEntry;
use shared::error::{AppError, ErrorCode};
use shared::pagination::{PageResult, ValidatedPage};
use shared::trace::TraceId;

/// 项目业务状态（docs/02 PROJ-001「项目状态」15 项；稳定 snake_case 代码落库，docs/04 V1.2.2）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum ProjectStatus {
    /// 灵感。
    Inspiration,
    /// 待策划。
    PendingPlanning,
    /// 研究中。
    Researching,
    /// 文案制作中。
    Scripting,
    /// 分镜制作中。
    Storyboarding,
    /// 待审核。
    PendingReview,
    /// 待拍摄。
    PendingShoot,
    /// 拍摄中。
    Shooting,
    /// 剪辑中。
    Editing,
    /// 待发布。
    PendingPublish,
    /// 已发布。
    Published,
    /// 复盘中。
    Reviewing,
    /// 已归档。
    Archived,
    /// 已暂停。
    Paused,
    /// 已废弃。
    Abandoned,
}

impl ProjectStatus {
    /// 全部合法取值。
    pub const ALL: &'static [Self] = &[
        Self::Inspiration,
        Self::PendingPlanning,
        Self::Researching,
        Self::Scripting,
        Self::Storyboarding,
        Self::PendingReview,
        Self::PendingShoot,
        Self::Shooting,
        Self::Editing,
        Self::PendingPublish,
        Self::Published,
        Self::Reviewing,
        Self::Archived,
        Self::Paused,
        Self::Abandoned,
    ];

    /// 落库 / 对外稳定字符串。
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Inspiration => "inspiration",
            Self::PendingPlanning => "pending_planning",
            Self::Researching => "researching",
            Self::Scripting => "scripting",
            Self::Storyboarding => "storyboarding",
            Self::PendingReview => "pending_review",
            Self::PendingShoot => "pending_shoot",
            Self::Shooting => "shooting",
            Self::Editing => "editing",
            Self::PendingPublish => "pending_publish",
            Self::Published => "published",
            Self::Reviewing => "reviewing",
            Self::Archived => "archived",
            Self::Paused => "paused",
            Self::Abandoned => "abandoned",
        }
    }

    /// 从落库字符串解析；非法值返回 `None`。
    pub fn from_code(value: &str) -> Option<Self> {
        match value {
            "inspiration" => Some(Self::Inspiration),
            "pending_planning" => Some(Self::PendingPlanning),
            "researching" => Some(Self::Researching),
            "scripting" => Some(Self::Scripting),
            "storyboarding" => Some(Self::Storyboarding),
            "pending_review" => Some(Self::PendingReview),
            "pending_shoot" => Some(Self::PendingShoot),
            "shooting" => Some(Self::Shooting),
            "editing" => Some(Self::Editing),
            "pending_publish" => Some(Self::PendingPublish),
            "published" => Some(Self::Published),
            "reviewing" => Some(Self::Reviewing),
            "archived" => Some(Self::Archived),
            "paused" => Some(Self::Paused),
            "abandoned" => Some(Self::Abandoned),
            _ => None,
        }
    }

    /// 当前状态允许转移到的目标状态。
    fn allowed_targets(&self) -> &'static [Self] {
        match self {
            Self::Inspiration => &[Self::PendingPlanning, Self::Paused, Self::Abandoned],
            Self::PendingPlanning => &[Self::Researching, Self::Paused, Self::Abandoned],
            Self::Researching => &[Self::Scripting, Self::Paused, Self::Abandoned],
            Self::Scripting => &[Self::Storyboarding, Self::Paused, Self::Abandoned],
            Self::Storyboarding => &[Self::PendingReview, Self::Paused, Self::Abandoned],
            Self::PendingReview => &[Self::PendingShoot, Self::Paused, Self::Abandoned],
            Self::PendingShoot => &[Self::Shooting, Self::Paused, Self::Abandoned],
            Self::Shooting => &[Self::Editing, Self::Paused, Self::Abandoned],
            Self::Editing => &[Self::PendingPublish, Self::Paused, Self::Abandoned],
            Self::PendingPublish => &[Self::Published, Self::Paused, Self::Abandoned],
            Self::Published => &[Self::Reviewing, Self::Paused, Self::Abandoned],
            Self::Reviewing => &[Self::Archived, Self::Paused, Self::Abandoned],
            Self::Paused => &[
                Self::Inspiration,
                Self::PendingPlanning,
                Self::Researching,
                Self::Scripting,
                Self::Storyboarding,
                Self::PendingReview,
                Self::PendingShoot,
                Self::Shooting,
                Self::Editing,
                Self::PendingPublish,
                Self::Published,
                Self::Reviewing,
                Self::Abandoned,
            ],
            Self::Archived => &[],
            Self::Abandoned => &[],
        }
    }

    /// 是否为终态（归档 / 废弃，不再允许任何转移）。
    pub fn is_terminal(self) -> bool {
        matches!(self, Self::Archived | Self::Abandoned)
    }

    /// 是否处于暂停态。
    pub fn is_paused(self) -> bool {
        matches!(self, Self::Paused)
    }

    /// 是否允许 `self -> next` 转移。
    pub fn can_transition(&self, next: Self) -> bool {
        self.allowed_targets().contains(&next)
    }

    /// 校验状态转移；非法转移返回 `INVALID_STATE` 信封（复用冻结错误码，不新增码）。
    pub fn transition(&self, next: Self, trace: &TraceId) -> Result<(), AppError> {
        if self.can_transition(next) {
            Ok(())
        } else {
            Err(AppError::new(
                ErrorCode::INVALID_STATE,
                format!(
                    "项目状态不允许该转移：{} -> {}",
                    self.as_str(),
                    next.as_str()
                ),
                None,
                trace.clone(),
            ))
        }
    }
}

/// 工作台阶段（docs/18 §3.2：概览、选题、研究、素材、文案、分镜、评分、预测、制作、发布、数据、复盘、商业、历史，共 14 个）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum ProjectStage {
    Overview,
    Topics,
    Research,
    Assets,
    Script,
    Storyboard,
    Scoring,
    Prediction,
    Production,
    Publish,
    Data,
    Review,
    Business,
    History,
}

impl ProjectStage {
    /// 全部阶段，按工作台顺序排列。
    pub const ALL: &'static [Self] = &[
        Self::Overview,
        Self::Topics,
        Self::Research,
        Self::Assets,
        Self::Script,
        Self::Storyboard,
        Self::Scoring,
        Self::Prediction,
        Self::Production,
        Self::Publish,
        Self::Data,
        Self::Review,
        Self::Business,
        Self::History,
    ];

    /// 落库 / 对外稳定字符串。
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Overview => "overview",
            Self::Topics => "topics",
            Self::Research => "research",
            Self::Assets => "assets",
            Self::Script => "script",
            Self::Storyboard => "storyboard",
            Self::Scoring => "scoring",
            Self::Prediction => "prediction",
            Self::Production => "production",
            Self::Publish => "publish",
            Self::Data => "data",
            Self::Review => "review",
            Self::Business => "business",
            Self::History => "history",
        }
    }

    /// 从落库字符串解析；非法值返回 `None`。
    pub fn from_code(value: &str) -> Option<Self> {
        match value {
            "overview" => Some(Self::Overview),
            "topics" => Some(Self::Topics),
            "research" => Some(Self::Research),
            "assets" => Some(Self::Assets),
            "script" => Some(Self::Script),
            "storyboard" => Some(Self::Storyboard),
            "scoring" => Some(Self::Scoring),
            "prediction" => Some(Self::Prediction),
            "production" => Some(Self::Production),
            "publish" => Some(Self::Publish),
            "data" => Some(Self::Data),
            "review" => Some(Self::Review),
            "business" => Some(Self::Business),
            "history" => Some(Self::History),
            _ => None,
        }
    }

    /// 阶段序号（从 0 起）。
    fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|stage| *stage == self)
            .expect("stage must be in ALL")
    }

    /// 相邻下一阶段；最后一阶段返回 `None`。
    pub fn next(self) -> Option<Self> {
        Self::ALL.get(self.index() + 1).copied()
    }

    /// 阶段推进是否合法：只能到相邻下一阶段，不可跳步 / 回退。
    pub fn can_advance_to(&self, target: Self) -> bool {
        target.index() == self.index() + 1
    }
}

/// 项目任务状态（docs/04 §5.2 `project_tasks.task_status`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum ProjectTaskStatus {
    Pending,
    InProgress,
    Completed,
    Cancelled,
}

impl ProjectTaskStatus {
    /// 落库 / 对外稳定字符串。
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::InProgress => "in_progress",
            Self::Completed => "completed",
            Self::Cancelled => "cancelled",
        }
    }

    /// 从落库字符串解析；非法值返回 `None`。
    pub fn from_code(value: &str) -> Option<Self> {
        match value {
            "pending" => Some(Self::Pending),
            "in_progress" => Some(Self::InProgress),
            "completed" => Some(Self::Completed),
            "cancelled" => Some(Self::Cancelled),
            _ => None,
        }
    }

    /// 任务状态是否允许转移。
    pub fn can_transition(&self, next: Self) -> bool {
        matches!(
            (self, next),
            (Self::Pending, Self::InProgress)
                | (Self::Pending, Self::Cancelled)
                | (Self::InProgress, Self::Completed)
                | (Self::InProgress, Self::Cancelled)
        )
    }
}

/// 内容项目聚合根（docs/04 §5.2 `content_projects`；revision 乐观锁见 V1.2.3）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ContentProject {
    pub id: String,
    pub project_code: String,
    pub project_name: String,
    pub creator_account_id: String,
    pub platform_id: String,
    pub description: Option<String>,
    pub content_type: Option<String>,
    pub primary_goal: Option<String>,
    pub target_audience: Option<String>,
    pub project_status: ProjectStatus,
    pub current_stage: ProjectStage,
    pub planned_publish_at: Option<String>,
    pub actual_publish_at: Option<String>,
    pub created_by: Option<String>,
    /// 乐观锁版本号，从 1 起；更新成功后 +1（docs/04 V1.2.3）。
    pub revision: i64,
    pub created_at: String,
    pub updated_at: String,
    pub archived_at: Option<String>,
    pub deleted_at: Option<String>,
}

/// 项目任务（docs/04 §5.2 `project_tasks`；软删除）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ProjectTask {
    pub id: String,
    pub project_id: String,
    pub task_name: String,
    pub task_type: Option<String>,
    pub task_status: ProjectTaskStatus,
    pub priority: Option<String>,
    pub due_at: Option<String>,
    pub assigned_to: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub deleted_at: Option<String>,
}

/// 项目备注（docs/04 §5.2 `project_notes`；软删除）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ProjectNote {
    pub id: String,
    pub project_id: String,
    pub content: String,
    pub note_type: Option<String>,
    pub created_by: Option<String>,
    pub created_at: String,
    pub deleted_at: Option<String>,
}

/// 项目标签关联（docs/04 §5.2 `project_tags`；多对多纯关联表）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ProjectTag {
    pub id: String,
    pub project_id: String,
    pub tag_id: String,
}

/// 项目关联（docs/04 §5.2 `project_relations`；系列视频 / 上下集等）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ProjectRelation {
    pub id: String,
    pub source_project_id: String,
    pub target_project_id: String,
    pub relation_type: String,
}

/// 项目列表过滤条件。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProjectListQuery {
    pub creator_account_id: Option<String>,
    pub platform_id: Option<String>,
    pub project_status: Option<ProjectStatus>,
    pub stage: Option<ProjectStage>,
}

/// 内容项目仓储端口。
#[allow(async_fn_in_trait)]
pub trait ProjectRepository {
    /// 插入新项目；唯一约束冲突由适配器映射为 `CONFLICT`。
    async fn create(&self, project: &ContentProject) -> Result<(), AppError>;

    /// 按 `id = ? AND revision = expected_revision` 更新项目字段并把版本号 +1；
    /// 返回受影响行数，0 表示版本已变化（乐观锁冲突）。
    async fn update(
        &self,
        project: &ContentProject,
        expected_revision: i64,
    ) -> Result<u64, AppError>;

    /// 按 `id = ? AND revision = expected_revision` 推进项目状态 / 阶段；
    /// 返回受影响行数，0 表示版本已变化（乐观锁冲突）。
    async fn apply_state(
        &self,
        id: &str,
        expected_revision: i64,
        status: ProjectStatus,
        stage: ProjectStage,
        actual_publish_at: Option<&str>,
        now: &str,
    ) -> Result<u64, AppError>;

    /// 按 `id = ? AND revision = expected_revision` 归档项目（软删除）；
    /// 返回受影响行数，0 表示版本已变化（乐观锁冲突）。
    async fn archive(
        &self,
        id: &str,
        expected_revision: i64,
        archived_at: &str,
    ) -> Result<u64, AppError>;

    /// 按 id 读取项目（含已归档 / 已删除）；不存在返回 `None`。
    async fn find_by_id(&self, id: &str) -> Result<Option<ContentProject>, AppError>;

    /// 按过滤条件分页查询。
    async fn list(
        &self,
        query: &ProjectListQuery,
        page: &ValidatedPage,
    ) -> Result<PageResult<ContentProject>, AppError>;
}

/// 项目任务仓储端口。
#[allow(async_fn_in_trait)]
pub trait ProjectTaskRepository {
    /// 插入一条任务。
    async fn create(&self, task: &ProjectTask) -> Result<(), AppError>;

    /// 按 id 更新任务（任务为协作条目，不带乐观锁；不存在返回 0 行）。
    async fn update(&self, task: &ProjectTask) -> Result<u64, AppError>;

    /// 按 id 读取任务（含软删除）；不存在返回 `None`。
    async fn find_by_id(&self, id: &str) -> Result<Option<ProjectTask>, AppError>;

    /// 按项目列出未删除任务，按创建时间升序。
    async fn list_by_project(&self, project_id: &str) -> Result<Vec<ProjectTask>, AppError>;
}

/// 项目备注仓储端口。
#[allow(async_fn_in_trait)]
pub trait ProjectNoteRepository {
    /// 插入一条备注。
    async fn create(&self, note: &ProjectNote) -> Result<(), AppError>;

    /// 按项目列出未删除备注，按创建时间升序。
    async fn list_by_project(&self, project_id: &str) -> Result<Vec<ProjectNote>, AppError>;
}

/// 项目标签 / 关联仓储端口（本卡落地表结构与基础读写；标签 / 关联维护命令归后续卡）。
#[allow(async_fn_in_trait)]
pub trait ProjectRelationRepository {
    /// 追加项目标签关联；重复关联由适配器映射为 `CONFLICT`。
    async fn add_tag(&self, tag: &ProjectTag) -> Result<(), AppError>;

    /// 列出项目的标签关联。
    async fn list_tags(&self, project_id: &str) -> Result<Vec<ProjectTag>, AppError>;

    /// 追加项目关联；自指 / 重复关联由适配器映射为 `CONFLICT` / `PRECONDITION_FAILED`。
    async fn add_relation(&self, relation: &ProjectRelation) -> Result<(), AppError>;

    /// 列出与项目相关的关联（源或目标）。
    async fn list_relations(&self, project_id: &str) -> Result<Vec<ProjectRelation>, AppError>;
}

/// 项目域审计写入端口。
///
/// 说明：与账号域一致，W1-03 冻结的同步 `domain::port::AuditPort` 无法在异步 SQLite
/// 适配器内直接调用；本域另定义异步审计端口，不改动既有同步端口。
#[allow(async_fn_in_trait)]
pub trait ProjectAuditPort {
    /// 追加一条审计记录。
    async fn record(&self, entry: AuditEntry) -> Result<(), AppError>;
}
