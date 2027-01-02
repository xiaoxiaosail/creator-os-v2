//! 研究基础子域模型与端口（docs/04 §5.5、V1.2.4、V1.2.10；docs/02 RES-001–004；
//! docs/03 §4.5；docs/15 §3.1–3.3；docs/05 §7.6）。
//!
//! 本模块只承载领域实体、枚举、列表查询条件与仓储 / 审计端口；不出现 SQL、
//! 运行时或 IPC 类型（docs/06 §5.1）。SQLite 适配器在 `infra-sqlite` 实现。

use serde::Serialize;
use shared::audit::AuditEntry;
use shared::error::AppError;
use shared::pagination::{PageResult, ValidatedPage};

// ---------------------------------------------------------------------------
// 枚举
// ---------------------------------------------------------------------------

/// 研究任务状态（docs/02 RES-001 七态；docs/10 §4.1 research_task_flow）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum ResearchTaskStatus {
    /// 待研究。
    PendingResearch,
    /// 研究中。
    Researching,
    /// 待核查。
    PendingCheck,
    /// 待审核。
    PendingReview,
    /// 已完成。
    Completed,
    /// 已暂停。
    Paused,
    /// 已废弃。
    Abandoned,
}

impl ResearchTaskStatus {
    /// 全部合法取值。
    pub const ALL: &'static [Self] = &[
        Self::PendingResearch,
        Self::Researching,
        Self::PendingCheck,
        Self::PendingReview,
        Self::Completed,
        Self::Paused,
        Self::Abandoned,
    ];

    /// 落库 / 对外稳定字符串代码。
    pub fn as_str(self) -> &'static str {
        match self {
            Self::PendingResearch => "pending_research",
            Self::Researching => "researching",
            Self::PendingCheck => "pending_check",
            Self::PendingReview => "pending_review",
            Self::Completed => "completed",
            Self::Paused => "paused",
            Self::Abandoned => "abandoned",
        }
    }

    /// 从字符串代码解析；未知值返回 `None`。
    pub fn from_code(value: &str) -> Option<Self> {
        match value {
            "pending_research" => Some(Self::PendingResearch),
            "researching" => Some(Self::Researching),
            "pending_check" => Some(Self::PendingCheck),
            "pending_review" => Some(Self::PendingReview),
            "completed" => Some(Self::Completed),
            "paused" => Some(Self::Paused),
            "abandoned" => Some(Self::Abandoned),
            _ => None,
        }
    }

    /// 是否为终态（已完成 / 已废弃不可再编辑）。
    pub fn is_terminal(self) -> bool {
        matches!(self, Self::Completed | Self::Abandoned)
    }
}

/// 核查状态（docs/03 §4.5：待核查 / 已核查 / 存在争议 / 已否定 / 已过期）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum VerificationStatus {
    /// 待核查。
    PendingCheck,
    /// 已核查。
    Checked,
    /// 存在争议。
    Disputed,
    /// 已否定。
    Rejected,
    /// 已过期。
    Outdated,
}

impl VerificationStatus {
    /// 全部合法取值。
    pub const ALL: &'static [Self] = &[
        Self::PendingCheck,
        Self::Checked,
        Self::Disputed,
        Self::Rejected,
        Self::Outdated,
    ];

    /// 落库 / 对外稳定字符串代码。
    pub fn as_str(self) -> &'static str {
        match self {
            Self::PendingCheck => "pending_check",
            Self::Checked => "checked",
            Self::Disputed => "disputed",
            Self::Rejected => "rejected",
            Self::Outdated => "outdated",
        }
    }

    /// 从字符串代码解析；未知值返回 `None`。
    pub fn from_code(value: &str) -> Option<Self> {
        match value {
            "pending_check" => Some(Self::PendingCheck),
            "checked" => Some(Self::Checked),
            "disputed" => Some(Self::Disputed),
            "rejected" => Some(Self::Rejected),
            "outdated" => Some(Self::Outdated),
            _ => None,
        }
    }
}

/// 证据等级（docs/02 RES-003、docs/15 §3.2：A 学术 / B 行业 / C 实践案例）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum EvidenceGrade {
    /// A 级：高质量学术研究证据。
    A,
    /// B 级：行业研究证据。
    B,
    /// C 级：实践案例和经验。
    C,
}

impl EvidenceGrade {
    /// 落库 / 对外稳定字符串代码。
    pub fn as_str(self) -> &'static str {
        match self {
            Self::A => "A",
            Self::B => "B",
            Self::C => "C",
        }
    }

    /// 从字符串代码解析；未知值返回 `None`。
    pub fn from_code(value: &str) -> Option<Self> {
        match value {
            "A" => Some(Self::A),
            "B" => Some(Self::B),
            "C" => Some(Self::C),
            _ => None,
        }
    }
}

/// 主张对证据的支持关系（docs/02 RES-003）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum SupportType {
    /// 支持某项结论。
    Supports,
    /// 反驳某项结论。
    Contradicts,
    /// 与某项结论存在条件性关联。
    Conditional,
    /// 暂时无法判断。
    Inconclusive,
}

impl SupportType {
    /// 落库 / 对外稳定字符串代码。
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Supports => "supports",
            Self::Contradicts => "contradicts",
            Self::Conditional => "conditional",
            Self::Inconclusive => "inconclusive",
        }
    }

    /// 从字符串代码解析；未知值返回 `None`。
    pub fn from_code(value: &str) -> Option<Self> {
        match value {
            "supports" => Some(Self::Supports),
            "contradicts" => Some(Self::Contradicts),
            "conditional" => Some(Self::Conditional),
            "inconclusive" => Some(Self::Inconclusive),
            _ => None,
        }
    }
}

/// 研究报告状态（docs/17 §5.3 research_report_review；草稿 / 待审核 / 已通过）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum ReportStatus {
    /// 草稿。
    Draft,
    /// 待审核。
    InReview,
    /// 已通过。
    Approved,
}

impl ReportStatus {
    /// 落库 / 对外稳定字符串代码。
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Draft => "draft",
            Self::InReview => "in_review",
            Self::Approved => "approved",
        }
    }

    /// 从字符串代码解析；未知值返回 `None`。
    pub fn from_code(value: &str) -> Option<Self> {
        match value {
            "draft" => Some(Self::Draft),
            "in_review" => Some(Self::InReview),
            "approved" => Some(Self::Approved),
            _ => None,
        }
    }
}

// ---------------------------------------------------------------------------
// 实体
// ---------------------------------------------------------------------------

/// 研究任务实体（docs/04 §5.5 research_tasks）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ResearchTask {
    pub id: String,
    pub project_id: String,
    pub title: String,
    pub research_question: Option<String>,
    pub objective: Option<String>,
    pub scope: Option<String>,
    pub task_status: ResearchTaskStatus,
    pub revision: i64,
    pub created_at: String,
    pub updated_at: String,
    pub archived_at: Option<String>,
    pub deleted_at: Option<String>,
}

/// 研究资料 / 来源实体（docs/04 §5.5 research_sources）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ResearchSource {
    pub id: String,
    pub research_task_id: String,
    pub source_type: Option<String>,
    pub title: String,
    pub author: Option<String>,
    pub publisher: Option<String>,
    pub publication_date: Option<String>,
    pub source_url: Option<String>,
    pub doi: Option<String>,
    pub isbn: Option<String>,
    pub document_asset_id: Option<String>,
    pub source_status: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

/// 研究主张 / 结论实体（docs/04 §5.5 research_claims）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ResearchClaim {
    pub id: String,
    pub research_task_id: String,
    pub claim_text: String,
    pub confidence_level: Option<String>,
    pub verification_status: VerificationStatus,
    pub limitations: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

/// 研究证据实体（docs/04 §5.5 research_evidence）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ResearchEvidence {
    pub id: String,
    pub research_source_id: String,
    pub evidence_grade: EvidenceGrade,
    pub methodology: Option<String>,
    pub sample_description: Option<String>,
    pub applicable_scope: Option<String>,
    pub limitations: Option<String>,
    pub verification_status: VerificationStatus,
    pub created_at: String,
}

/// 主张 ↔ 证据关联（docs/04 §5.5 claim_evidence_links）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClaimEvidenceLink {
    pub id: String,
    pub claim_id: String,
    pub evidence_id: String,
    pub support_type: SupportType,
    pub relevance_note: Option<String>,
}

/// 研究报告聚合根（docs/04 §5.5 research_reports）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ResearchReport {
    pub id: String,
    pub research_task_id: String,
    pub title: String,
    pub current_version_id: Option<String>,
    pub report_status: ReportStatus,
    pub revision: i64,
    pub created_at: String,
    pub updated_at: String,
}

/// 研究报告版本（docs/04 §5.5 research_report_versions；不可变）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ResearchReportVersion {
    pub id: String,
    pub report_id: String,
    pub version_number: i64,
    pub content: String,
    pub restored_from_version_id: Option<String>,
    pub created_by: Option<String>,
    pub created_at: String,
}

/// 选题 ↔ 研究任务 / 报告关联（docs/17 §5.2 topic_link_research）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TopicResearchLink {
    pub id: String,
    pub topic_id: String,
    pub research_task_id: Option<String>,
    pub research_report_id: Option<String>,
    pub relation_type: String,
    pub created_at: String,
}

// ---------------------------------------------------------------------------
// 查询条件
// ---------------------------------------------------------------------------

/// 研究任务列表查询条件。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ResearchTaskListQuery {
    pub project_id: Option<String>,
    pub task_status: Option<ResearchTaskStatus>,
}

/// 研究资料列表查询条件。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ResearchSourceListQuery {
    pub research_task_id: Option<String>,
}

/// 研究证据列表查询条件。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ResearchEvidenceListQuery {
    pub research_source_id: Option<String>,
    pub evidence_grade: Option<EvidenceGrade>,
}

/// 研究报告列表查询条件。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ResearchReportListQuery {
    pub research_task_id: Option<String>,
}

// ---------------------------------------------------------------------------
// 仓储端口
// ---------------------------------------------------------------------------

/// 研究任务仓储端口。
#[allow(async_fn_in_trait)]
pub trait ResearchTaskRepository: Send + Sync {
    async fn create(&self, task: &ResearchTask) -> Result<(), AppError>;
    async fn find_by_id(&self, id: &str) -> Result<Option<ResearchTask>, AppError>;
    async fn list(
        &self,
        query: &ResearchTaskListQuery,
        page: &ValidatedPage,
    ) -> Result<PageResult<ResearchTask>, AppError>;
    async fn update(&self, task: &ResearchTask, expected_revision: i64) -> Result<u64, AppError>;
}

/// 研究资料仓储端口。
#[allow(async_fn_in_trait)]
pub trait ResearchSourceRepository: Send + Sync {
    async fn create(&self, source: &ResearchSource) -> Result<(), AppError>;
    async fn find_by_id(&self, id: &str) -> Result<Option<ResearchSource>, AppError>;
    async fn list(
        &self,
        query: &ResearchSourceListQuery,
        page: &ValidatedPage,
    ) -> Result<PageResult<ResearchSource>, AppError>;
    async fn update(&self, source: &ResearchSource) -> Result<u64, AppError>;
}

/// 研究主张仓储端口。
#[allow(async_fn_in_trait)]
pub trait ResearchClaimRepository: Send + Sync {
    async fn create(&self, claim: &ResearchClaim) -> Result<(), AppError>;
    async fn find_by_id(&self, id: &str) -> Result<Option<ResearchClaim>, AppError>;
    async fn list_by_task(&self, task_id: &str) -> Result<Vec<ResearchClaim>, AppError>;
}

/// 研究证据仓储端口。
#[allow(async_fn_in_trait)]
pub trait ResearchEvidenceRepository: Send + Sync {
    async fn create(&self, evidence: &ResearchEvidence) -> Result<(), AppError>;
    async fn find_by_id(&self, id: &str) -> Result<Option<ResearchEvidence>, AppError>;
    async fn list(
        &self,
        query: &ResearchEvidenceListQuery,
        page: &ValidatedPage,
    ) -> Result<PageResult<ResearchEvidence>, AppError>;
}

/// 主张-证据关联仓储端口。
#[allow(async_fn_in_trait)]
pub trait ClaimEvidenceLinkRepository: Send + Sync {
    async fn add(&self, link: &ClaimEvidenceLink) -> Result<(), AppError>;
    async fn list_by_claim(&self, claim_id: &str) -> Result<Vec<ClaimEvidenceLink>, AppError>;
    async fn list_by_evidence(&self, evidence_id: &str)
        -> Result<Vec<ClaimEvidenceLink>, AppError>;
    /// 移除主张-证据关联；返回受影响行数（0 表示关联不存在）。
    async fn remove_link(&self, claim_id: &str, evidence_id: &str) -> Result<u64, AppError>;
}

/// 研究报告仓储端口（含不可变版本）。
#[allow(async_fn_in_trait)]
pub trait ResearchReportRepository: Send + Sync {
    async fn create(&self, report: &ResearchReport) -> Result<(), AppError>;
    async fn find_by_id(&self, id: &str) -> Result<Option<ResearchReport>, AppError>;
    async fn list(
        &self,
        query: &ResearchReportListQuery,
        page: &ValidatedPage,
    ) -> Result<PageResult<ResearchReport>, AppError>;
    async fn update_report(
        &self,
        report: &ResearchReport,
        expected_revision: i64,
    ) -> Result<u64, AppError>;
    async fn add_version(&self, version: &ResearchReportVersion) -> Result<(), AppError>;
    async fn find_version(
        &self,
        version_id: &str,
    ) -> Result<Option<ResearchReportVersion>, AppError>;
    async fn list_versions(&self, report_id: &str) -> Result<Vec<ResearchReportVersion>, AppError>;
    async fn next_version_number(&self, report_id: &str) -> Result<i64, AppError>;
}

/// 选题 ↔ 研究关联仓储端口。
#[allow(async_fn_in_trait)]
pub trait TopicResearchLinkRepository: Send + Sync {
    async fn add(&self, link: &TopicResearchLink) -> Result<(), AppError>;
    async fn list_by_topic(&self, topic_id: &str) -> Result<Vec<TopicResearchLink>, AppError>;
}

/// 研究域审计写入端口（与账号 / 项目 / 选题域一致，另定义异步端口，不改动既有同步端口）。
#[allow(async_fn_in_trait)]
pub trait ResearchAuditPort {
    /// 追加一条审计记录。
    async fn record(&self, entry: AuditEntry) -> Result<(), AppError>;
}
