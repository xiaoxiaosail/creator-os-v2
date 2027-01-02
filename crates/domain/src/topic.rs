//! 选题与灵感子域模型与端口（docs/04 §5.3、V1.2.1；docs/02 CREA-001/002；docs/03 §5.2）。
//!
//! 本模块只承载领域实体、选题状态、列表查询条件与仓储 / 审计端口；不出现 SQL、
//! 运行时或 IPC 类型（docs/06 §5.1）。SQLite 适配器在 `infra-sqlite` 实现。
//!
//! 选题状态口径（docs/03 §5.2 选题中心状态）：灵感收集 / 待筛选 / 待研究 / 研究中 /
//! 待立项 / 已立项 / 暂缓 / 已放弃；稳定 snake_case 代码落库，非法值由命令层拒绝。

use serde::Serialize;
use shared::audit::AuditEntry;
use shared::error::AppError;
use shared::pagination::{PageResult, ValidatedPage};

/// 选题业务状态（docs/03 §5.2「选题状态」）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum TopicStatus {
    /// 灵感收集。
    InspirationCollecting,
    /// 待筛选。
    PendingFiltering,
    /// 待研究。
    PendingResearch,
    /// 研究中。
    Researching,
    /// 待立项。
    PendingProject,
    /// 已立项。
    Approved,
    /// 暂缓。
    Deferred,
    /// 已放弃。
    Abandoned,
}

impl TopicStatus {
    /// 全部合法取值。
    pub const ALL: &'static [Self] = &[
        Self::InspirationCollecting,
        Self::PendingFiltering,
        Self::PendingResearch,
        Self::Researching,
        Self::PendingProject,
        Self::Approved,
        Self::Deferred,
        Self::Abandoned,
    ];

    /// 落库 / 对外稳定字符串代码。
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InspirationCollecting => "inspiration_collecting",
            Self::PendingFiltering => "pending_filtering",
            Self::PendingResearch => "pending_research",
            Self::Researching => "researching",
            Self::PendingProject => "pending_project",
            Self::Approved => "approved",
            Self::Deferred => "deferred",
            Self::Abandoned => "abandoned",
        }
    }

    /// 从字符串代码解析；未知值返回 `None`。
    pub fn from_code(value: &str) -> Option<Self> {
        match value {
            "inspiration_collecting" => Some(Self::InspirationCollecting),
            "pending_filtering" => Some(Self::PendingFiltering),
            "pending_research" => Some(Self::PendingResearch),
            "researching" => Some(Self::Researching),
            "pending_project" => Some(Self::PendingProject),
            "approved" => Some(Self::Approved),
            "deferred" => Some(Self::Deferred),
            "abandoned" => Some(Self::Abandoned),
            _ => None,
        }
    }

    /// 是否为终态（已放弃 / 暂缓不可再编辑）。
    pub fn is_terminal(self) -> bool {
        matches!(self, Self::Deferred | Self::Abandoned)
    }
}

/// 灵感记录实体（docs/04 §5.3 inspirations；docs/02 CREA-001）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Inspiration {
    pub id: String,
    pub title: String,
    pub content: Option<String>,
    pub source_type: Option<String>,
    pub source_url: Option<String>,
    pub captured_at: Option<String>,
    pub revision: i64,
    pub created_at: String,
    pub archived_at: Option<String>,
    pub deleted_at: Option<String>,
}

/// 选题实体（docs/04 §5.3 topics）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Topic {
    pub id: String,
    pub title: String,
    pub core_angle: Option<String>,
    pub target_audience: Option<String>,
    pub audience_need: Option<String>,
    pub content_value: Option<String>,
    pub differentiation: Option<String>,
    pub content_type: Option<String>,
    pub marketing_goal: Option<String>,
    pub priority: Option<String>,
    pub topic_status: TopicStatus,
    pub revision: i64,
    pub created_at: String,
    pub updated_at: String,
    pub archived_at: Option<String>,
    pub deleted_at: Option<String>,
}

/// 选题来源关联（docs/04 §5.3 topic_sources）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TopicSource {
    pub id: String,
    pub topic_id: String,
    pub source_type: Option<String>,
    pub source_reference: Option<String>,
    pub description: Option<String>,
}

/// 选题 ↔ 项目关联（docs/04 §5.3 topic_projects；docs/04 V1.2.1）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TopicProjectLink {
    pub id: String,
    pub topic_id: String,
    pub project_id: String,
    pub relation_type: String,
}

/// 选题评分关联（docs/04 §5.3 topic_evaluations；评分明细以 scoring_runs / scoring_items 为准）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TopicEvaluation {
    pub id: String,
    pub topic_id: String,
    pub scoring_run_id: Option<String>,
    pub evaluation_status: Option<String>,
    pub created_at: String,
}

/// 灵感 ↔ 选题关联（docs/04 V1.2.1 inspiration_topic_links；转换保留原灵感）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InspirationTopicLink {
    pub id: String,
    pub inspiration_id: String,
    pub topic_id: String,
    pub relation_type: String,
    pub created_at: String,
}

/// 灵感列表查询条件。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InspirationListQuery {
    pub source_type: Option<String>,
}

/// 选题列表查询条件。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TopicListQuery {
    pub topic_status: Option<TopicStatus>,
    pub priority: Option<String>,
    pub content_type: Option<String>,
    /// 按项目过滤（经 `topic_projects` 关联 EXISTS 子查询；W0 裁决 W0-2027-01-02-04 §一）。
    pub project_id: Option<String>,
}

/// 灵感仓储端口。
#[allow(async_fn_in_trait)]
pub trait InspirationRepository: Send + Sync {
    async fn create(&self, inspiration: &Inspiration) -> Result<(), AppError>;
    async fn find_by_id(&self, id: &str) -> Result<Option<Inspiration>, AppError>;
    async fn list(
        &self,
        query: &InspirationListQuery,
        page: &ValidatedPage,
    ) -> Result<PageResult<Inspiration>, AppError>;
    async fn update(
        &self,
        inspiration: &Inspiration,
        expected_revision: i64,
    ) -> Result<u64, AppError>;
    async fn archive(
        &self,
        id: &str,
        expected_revision: i64,
        archived_at: &str,
    ) -> Result<u64, AppError>;
}

/// 选题仓储端口。
#[allow(async_fn_in_trait)]
pub trait TopicRepository: Send + Sync {
    async fn create(&self, topic: &Topic) -> Result<(), AppError>;
    async fn find_by_id(&self, id: &str) -> Result<Option<Topic>, AppError>;
    async fn list(
        &self,
        query: &TopicListQuery,
        page: &ValidatedPage,
    ) -> Result<PageResult<Topic>, AppError>;
    async fn update(&self, topic: &Topic, expected_revision: i64) -> Result<u64, AppError>;
    async fn archive(
        &self,
        id: &str,
        expected_revision: i64,
        archived_at: &str,
    ) -> Result<u64, AppError>;
    async fn list_sources(&self, topic_id: &str) -> Result<Vec<TopicSource>, AppError>;
    async fn add_source(&self, source: &TopicSource) -> Result<(), AppError>;
    async fn list_project_links(&self, topic_id: &str) -> Result<Vec<TopicProjectLink>, AppError>;
    async fn add_project_link(&self, link: &TopicProjectLink) -> Result<(), AppError>;
    /// 移除选题-项目关联；返回受影响行数（0 表示关联不存在）。
    async fn remove_project_link(&self, topic_id: &str, project_id: &str) -> Result<u64, AppError>;
    async fn list_evaluations(&self, topic_id: &str) -> Result<Vec<TopicEvaluation>, AppError>;
    async fn add_evaluation(&self, evaluation: &TopicEvaluation) -> Result<(), AppError>;
    async fn list_inspiration_links(
        &self,
        topic_id: &str,
    ) -> Result<Vec<InspirationTopicLink>, AppError>;
    async fn add_inspiration_link(&self, link: &InspirationTopicLink) -> Result<(), AppError>;
}

/// 选题 / 灵感域审计写入端口（与账号 / 项目域一致，另定义异步端口，不改动既有同步端口）。
#[allow(async_fn_in_trait)]
pub trait TopicAuditPort {
    /// 追加一条审计记录。
    async fn record(&self, entry: AuditEntry) -> Result<(), AppError>;
}
