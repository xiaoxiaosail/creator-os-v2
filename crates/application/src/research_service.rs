//! 研究基础用例服务（任务 / 资料 / 主张 / 证据 / 主张-证据关联 / 报告与版本 / 选题关联）。
//!
//! 编排顺序：输入校验 → 加载聚合 → 领域规则（状态 / 乐观锁 / 证据分级口径）→
//! 仓储端口 → 审计追加（docs/06 §5.3）。本层不写 SQL、不接触运行时；事务边界与
//! 持久化由 `infra-sqlite` 适配器实现。错误口径：校验失败 `VALIDATION_FAILED`；
//! 关联对象不存在 `NOT_FOUND`（项目缺失 `PROJECT_NOT_FOUND`）；版本不符
//! `OPTIMISTIC_LOCK_FAILED`；终态编辑 `INVALID_STATE`（均为 shared 冻结错误码，
//! 不新增码）。

use domain::project::ProjectRepository;
use domain::research::{
    ClaimEvidenceLink, ClaimEvidenceLinkRepository, EvidenceGrade, ReportStatus, ResearchAuditPort,
    ResearchClaim, ResearchClaimRepository, ResearchEvidence, ResearchEvidenceListQuery,
    ResearchEvidenceRepository, ResearchReport, ResearchReportListQuery, ResearchReportRepository,
    ResearchReportVersion, ResearchSource, ResearchSourceListQuery, ResearchSourceRepository,
    ResearchTask, ResearchTaskListQuery, ResearchTaskRepository, ResearchTaskStatus, SupportType,
    TopicResearchLink, TopicResearchLinkRepository, VerificationStatus,
};
use domain::topic::TopicRepository;
use serde_json::{json, Value};
use shared::audit::{ActorType, AuditEntry, OperationStatus};
use shared::error::{AppError, ErrorCode};
use shared::id::new_uuid;
use shared::pagination::{PageResult, ValidatedPage};
use shared::time::current_timestamp_iso;
use shared::trace::TraceId;

/// 名称类字段最大长度。
const NAME_MAX: usize = 100;
/// 可选文本字段最大长度。
const TEXT_MAX: usize = 500;
/// 报告正文最大长度（与脚本 / 分镜版本同口径的宽松上限，超长由上层裁剪）。
const CONTENT_MAX: usize = 200_000;

// ---------------------------------------------------------------------------
// 入参
// ---------------------------------------------------------------------------

/// 创建研究任务入参（docs/07 §5.6）。
#[derive(Debug, Clone)]
pub struct CreateResearchTaskInput {
    pub project_id: String,
    pub title: String,
    pub research_question: Option<String>,
    pub objective: Option<String>,
    pub scope: Option<String>,
}

/// 编辑研究任务入参（终态不可编辑；状态不在本用例修改）。
#[derive(Debug, Clone)]
pub struct UpdateResearchTaskInput {
    pub id: String,
    pub expected_revision: i64,
    pub title: Option<String>,
    pub research_question: Option<String>,
    pub objective: Option<String>,
    pub scope: Option<String>,
}

/// 创建研究资料入参。
#[derive(Debug, Clone)]
pub struct CreateResearchSourceInput {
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
}

/// 编辑研究资料入参（字段为 `None` 时保持不变）。
#[derive(Debug, Clone)]
pub struct UpdateResearchSourceInput {
    pub id: String,
    pub source_type: Option<String>,
    pub title: Option<String>,
    pub author: Option<String>,
    pub publisher: Option<String>,
    pub publication_date: Option<String>,
    pub source_url: Option<String>,
    pub doi: Option<String>,
    pub isbn: Option<String>,
    pub document_asset_id: Option<String>,
    pub source_status: Option<String>,
}

/// 创建研究主张入参。
#[derive(Debug, Clone)]
pub struct CreateResearchClaimInput {
    pub research_task_id: String,
    pub claim_text: String,
    pub confidence_level: Option<String>,
    pub limitations: Option<String>,
}

/// 创建研究证据入参（`evidence_grade` 传 "A"/"B"/"C"）。
#[derive(Debug, Clone)]
pub struct CreateResearchEvidenceInput {
    pub research_source_id: String,
    pub evidence_grade: String,
    pub methodology: Option<String>,
    pub sample_description: Option<String>,
    pub applicable_scope: Option<String>,
    pub limitations: Option<String>,
    pub verification_status: Option<String>,
}

/// 创建主张-证据关联入参。
#[derive(Debug, Clone)]
pub struct CreateClaimEvidenceLinkInput {
    pub claim_id: String,
    pub evidence_id: String,
    pub support_type: String,
    pub relevance_note: Option<String>,
}

/// 移除主张-证据关联入参。
#[derive(Debug, Clone)]
pub struct UnlinkClaimEvidenceInput {
    pub claim_id: String,
    pub evidence_id: String,
}

/// 创建研究报告入参（同时写入首个版本）。
#[derive(Debug, Clone)]
pub struct CreateResearchReportInput {
    pub research_task_id: String,
    pub title: String,
    pub content: String,
}

/// 报告审核入参。
#[derive(Debug, Clone)]
pub struct ReviewResearchReportInput {
    pub id: String,
    pub expected_revision: i64,
    pub approved: bool,
}

/// 从历史版本恢复为新版本入参（docs/05 §7.6：不覆盖历史版本，记录恢复来源）。
#[derive(Debug, Clone)]
pub struct RestoreReportVersionInput {
    pub id: String,
    pub source_version_id: String,
    pub created_by: Option<String>,
}

/// 选题 ↔ 研究任务 / 报告关联入参（至少提供一个目标）。
#[derive(Debug, Clone)]
pub struct TopicResearchLinkInput {
    pub topic_id: String,
    pub research_task_id: Option<String>,
    pub research_report_id: Option<String>,
    pub relation_type: Option<String>,
}

// ---------------------------------------------------------------------------
// 研究任务服务
// ---------------------------------------------------------------------------

/// 研究任务用例服务。
pub struct ResearchTaskService<Task, Project, Audit> {
    tasks: Task,
    projects: Project,
    audit: Audit,
}

impl<Task, Project, Audit> ResearchTaskService<Task, Project, Audit>
where
    Task: ResearchTaskRepository,
    Project: ProjectRepository,
    Audit: ResearchAuditPort,
{
    /// 以仓储端口与审计端口构造服务。
    pub fn new(tasks: Task, projects: Project, audit: Audit) -> Self {
        Self {
            tasks,
            projects,
            audit,
        }
    }

    /// 创建研究任务（初始状态 `pending_research`；项目必须存在）。
    pub async fn create(
        &self,
        input: CreateResearchTaskInput,
        trace: &TraceId,
    ) -> Result<ResearchTask, AppError> {
        let title = require_text("title", &input.title, NAME_MAX, trace)?;
        let research_question = optional_text("research_question", input.research_question, trace)?;
        let objective = optional_text("objective", input.objective, trace)?;
        let scope = optional_text("scope", input.scope, trace)?;
        let project_id = require_text("project_id", &input.project_id, NAME_MAX, trace)?;

        self.projects
            .find_by_id(&project_id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::PROJECT_NOT_FOUND, trace.clone()))?;

        let now = current_timestamp_iso();
        let task = ResearchTask {
            id: new_uuid(),
            project_id,
            title,
            research_question,
            objective,
            scope,
            task_status: ResearchTaskStatus::PendingResearch,
            revision: 1,
            created_at: now.clone(),
            updated_at: now,
            archived_at: None,
            deleted_at: None,
        };

        self.tasks.create(&task).await?;
        self.record(
            "research_task.create",
            &task.id,
            None,
            Some(task_snapshot(&task)),
            trace,
        )
        .await?;

        Ok(task)
    }

    /// 按 id 读取研究任务。
    pub async fn get(&self, id: &str, trace: &TraceId) -> Result<ResearchTask, AppError> {
        let id = require_text("id", id, NAME_MAX, trace)?;
        self.tasks
            .find_by_id(&id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))
    }

    /// 分页查询研究任务。
    pub async fn list(
        &self,
        query: &ResearchTaskListQuery,
        page: &ValidatedPage,
    ) -> Result<PageResult<ResearchTask>, AppError> {
        self.tasks.list(query, page).await
    }

    /// 编辑研究任务（终态不可编辑；乐观锁版本校验）。
    pub async fn update(
        &self,
        input: UpdateResearchTaskInput,
        trace: &TraceId,
    ) -> Result<ResearchTask, AppError> {
        let id = require_text("id", &input.id, NAME_MAX, trace)?;
        if input.expected_revision < 1 {
            return Err(validation_failed(
                "expected_revision",
                "版本号必须 ≥ 1",
                trace,
            ));
        }
        let title = match input.title {
            Some(raw) => Some(require_text("title", &raw, NAME_MAX, trace)?),
            None => None,
        };
        let research_question = optional_text("research_question", input.research_question, trace)?;
        let objective = optional_text("objective", input.objective, trace)?;
        let scope = optional_text("scope", input.scope, trace)?;

        let mut existing = self.get(&id, trace).await?;
        if existing.task_status.is_terminal() {
            return Err(AppError::new(
                ErrorCode::INVALID_STATE,
                "终态研究任务不可编辑",
                Some(json!({ "id": id })),
                trace.clone(),
            ));
        }

        let before = task_snapshot(&existing);
        if let Some(title) = title {
            existing.title = title;
        }
        existing.research_question = research_question.or(existing.research_question);
        existing.objective = objective.or(existing.objective);
        existing.scope = scope.or(existing.scope);
        existing.revision = input.expected_revision + 1;
        existing.updated_at = current_timestamp_iso();

        let updated = self
            .tasks
            .update(&existing, input.expected_revision)
            .await?;
        if updated == 0 {
            return Err(AppError::from_code(
                ErrorCode::OPTIMISTIC_LOCK_FAILED,
                trace.clone(),
            ));
        }

        self.record(
            "research_task.update",
            &existing.id,
            Some(before),
            Some(task_snapshot(&existing)),
            trace,
        )
        .await?;

        Ok(existing)
    }

    async fn record(
        &self,
        action: &str,
        resource_id: &str,
        before: Option<Value>,
        after: Option<Value>,
        trace: &TraceId,
    ) -> Result<(), AppError> {
        self.audit
            .record(
                AuditEntry::new(
                    ActorType::User,
                    action,
                    "research_task",
                    OperationStatus::Success,
                    before,
                    after,
                )
                .with_resource_id(resource_id)
                .with_trace_id(trace.as_str()),
            )
            .await
    }
}

// ---------------------------------------------------------------------------
// 研究资料服务
// ---------------------------------------------------------------------------

/// 研究资料用例服务。
pub struct ResearchSourceService<Source, Task, Audit> {
    sources: Source,
    tasks: Task,
    audit: Audit,
}

impl<Source, Task, Audit> ResearchSourceService<Source, Task, Audit>
where
    Source: ResearchSourceRepository,
    Task: ResearchTaskRepository,
    Audit: ResearchAuditPort,
{
    /// 以仓储端口与审计端口构造服务。
    pub fn new(sources: Source, tasks: Task, audit: Audit) -> Self {
        Self {
            sources,
            tasks,
            audit,
        }
    }

    /// 创建研究资料（关联任务必须存在）。
    pub async fn create(
        &self,
        input: CreateResearchSourceInput,
        trace: &TraceId,
    ) -> Result<ResearchSource, AppError> {
        let task_id = require_text("research_task_id", &input.research_task_id, NAME_MAX, trace)?;
        let title = require_text("title", &input.title, NAME_MAX, trace)?;
        self.tasks
            .find_by_id(&task_id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;

        let now = current_timestamp_iso();
        let source = ResearchSource {
            id: new_uuid(),
            research_task_id: task_id,
            source_type: optional_text("source_type", input.source_type, trace)?,
            title,
            author: optional_text("author", input.author, trace)?,
            publisher: optional_text("publisher", input.publisher, trace)?,
            publication_date: optional_text("publication_date", input.publication_date, trace)?,
            source_url: optional_text("source_url", input.source_url, trace)?,
            doi: optional_text("doi", input.doi, trace)?,
            isbn: optional_text("isbn", input.isbn, trace)?,
            document_asset_id: optional_text("document_asset_id", input.document_asset_id, trace)?,
            source_status: optional_text("source_status", input.source_status, trace)?,
            created_at: now.clone(),
            updated_at: now,
        };

        self.sources.create(&source).await?;
        self.record(
            "research_source.create",
            &source.id,
            None,
            Some(source_snapshot(&source)),
            trace,
        )
        .await?;

        Ok(source)
    }

    /// 按 id 读取研究资料。
    pub async fn get(&self, id: &str, trace: &TraceId) -> Result<ResearchSource, AppError> {
        let id = require_text("id", id, NAME_MAX, trace)?;
        self.sources
            .find_by_id(&id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))
    }

    /// 分页查询研究资料。
    pub async fn list(
        &self,
        query: &ResearchSourceListQuery,
        page: &ValidatedPage,
    ) -> Result<PageResult<ResearchSource>, AppError> {
        self.sources.list(query, page).await
    }

    /// 编辑研究资料（字段为 `None` 保持不变）。
    pub async fn update(
        &self,
        input: UpdateResearchSourceInput,
        trace: &TraceId,
    ) -> Result<ResearchSource, AppError> {
        let id = require_text("id", &input.id, NAME_MAX, trace)?;
        let mut existing = self.get(&id, trace).await?;
        let before = source_snapshot(&existing);

        if let Some(title) = input.title {
            existing.title = require_text("title", &title, NAME_MAX, trace)?;
        }
        existing.source_type =
            optional_text("source_type", input.source_type, trace)?.or(existing.source_type);
        existing.author = optional_text("author", input.author, trace)?.or(existing.author);
        existing.publisher =
            optional_text("publisher", input.publisher, trace)?.or(existing.publisher);
        existing.publication_date =
            optional_text("publication_date", input.publication_date, trace)?
                .or(existing.publication_date);
        existing.source_url =
            optional_text("source_url", input.source_url, trace)?.or(existing.source_url);
        existing.doi = optional_text("doi", input.doi, trace)?.or(existing.doi);
        existing.isbn = optional_text("isbn", input.isbn, trace)?.or(existing.isbn);
        existing.document_asset_id =
            optional_text("document_asset_id", input.document_asset_id, trace)?
                .or(existing.document_asset_id);
        existing.source_status =
            optional_text("source_status", input.source_status, trace)?.or(existing.source_status);
        existing.updated_at = current_timestamp_iso();

        self.sources.update(&existing).await?;
        self.record(
            "research_source.update",
            &existing.id,
            Some(before),
            Some(source_snapshot(&existing)),
            trace,
        )
        .await?;

        Ok(existing)
    }

    async fn record(
        &self,
        action: &str,
        resource_id: &str,
        before: Option<Value>,
        after: Option<Value>,
        trace: &TraceId,
    ) -> Result<(), AppError> {
        self.audit
            .record(
                AuditEntry::new(
                    ActorType::User,
                    action,
                    "research_source",
                    OperationStatus::Success,
                    before,
                    after,
                )
                .with_resource_id(resource_id)
                .with_trace_id(trace.as_str()),
            )
            .await
    }
}

// ---------------------------------------------------------------------------
// 研究主张服务
// ---------------------------------------------------------------------------

/// 研究主张用例服务。
pub struct ResearchClaimService<Claim, Task, Audit> {
    claims: Claim,
    tasks: Task,
    audit: Audit,
}

impl<Claim, Task, Audit> ResearchClaimService<Claim, Task, Audit>
where
    Claim: ResearchClaimRepository,
    Task: ResearchTaskRepository,
    Audit: ResearchAuditPort,
{
    /// 以仓储端口与审计端口构造服务。
    pub fn new(claims: Claim, tasks: Task, audit: Audit) -> Self {
        Self {
            claims,
            tasks,
            audit,
        }
    }

    /// 创建研究主张（关联任务必须存在；初始核查状态 `pending_check`）。
    pub async fn create(
        &self,
        input: CreateResearchClaimInput,
        trace: &TraceId,
    ) -> Result<ResearchClaim, AppError> {
        let task_id = require_text("research_task_id", &input.research_task_id, NAME_MAX, trace)?;
        let claim_text = require_text("claim_text", &input.claim_text, TEXT_MAX, trace)?;
        self.tasks
            .find_by_id(&task_id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;

        let now = current_timestamp_iso();
        let claim = ResearchClaim {
            id: new_uuid(),
            research_task_id: task_id,
            claim_text,
            confidence_level: optional_text("confidence_level", input.confidence_level, trace)?,
            verification_status: VerificationStatus::PendingCheck,
            limitations: optional_text("limitations", input.limitations, trace)?,
            created_at: now.clone(),
            updated_at: now,
        };

        self.claims.create(&claim).await?;
        self.record(
            "research_claim.create",
            &claim.id,
            None,
            Some(claim_snapshot(&claim)),
            trace,
        )
        .await?;

        Ok(claim)
    }

    /// 按任务列出主张。
    pub async fn list_by_task(
        &self,
        task_id: &str,
        trace: &TraceId,
    ) -> Result<Vec<ResearchClaim>, AppError> {
        let task_id = require_text("research_task_id", task_id, NAME_MAX, trace)?;
        self.claims.list_by_task(&task_id).await
    }

    async fn record(
        &self,
        action: &str,
        resource_id: &str,
        before: Option<Value>,
        after: Option<Value>,
        trace: &TraceId,
    ) -> Result<(), AppError> {
        self.audit
            .record(
                AuditEntry::new(
                    ActorType::User,
                    action,
                    "research_claim",
                    OperationStatus::Success,
                    before,
                    after,
                )
                .with_resource_id(resource_id)
                .with_trace_id(trace.as_str()),
            )
            .await
    }
}

// ---------------------------------------------------------------------------
// 研究证据服务
// ---------------------------------------------------------------------------

/// 研究证据用例服务。
pub struct ResearchEvidenceService<Evidence, Source, Audit> {
    evidence: Evidence,
    sources: Source,
    audit: Audit,
}

impl<Evidence, Source, Audit> ResearchEvidenceService<Evidence, Source, Audit>
where
    Evidence: ResearchEvidenceRepository,
    Source: ResearchSourceRepository,
    Audit: ResearchAuditPort,
{
    /// 以仓储端口与审计端口构造服务。
    pub fn new(evidence: Evidence, sources: Source, audit: Audit) -> Self {
        Self {
            evidence,
            sources,
            audit,
        }
    }

    /// 创建研究证据（来源必须存在；AI 推断不得标记为 A 级学术证据，docs/15 §3.2）。
    pub async fn create(
        &self,
        input: CreateResearchEvidenceInput,
        trace: &TraceId,
    ) -> Result<ResearchEvidence, AppError> {
        let source_id = require_text(
            "research_source_id",
            &input.research_source_id,
            NAME_MAX,
            trace,
        )?;
        let grade = EvidenceGrade::from_code(input.evidence_grade.trim()).ok_or_else(|| {
            validation_failed("evidence_grade", "证据等级必须为 A / B / C", trace)
        })?;
        let verification_status = match input.verification_status {
            Some(raw) => VerificationStatus::from_code(raw.trim())
                .ok_or_else(|| validation_failed("verification_status", "非法核查状态", trace))?,
            None => VerificationStatus::PendingCheck,
        };

        let source = self
            .sources
            .find_by_id(&source_id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;

        let is_ai_generated = source
            .source_type
            .as_deref()
            .is_some_and(|value| value == "ai_generated");
        if is_ai_generated && grade == EvidenceGrade::A {
            return Err(validation_failed(
                "evidence_grade",
                "AI 推断不得标记为 A 级学术证据",
                trace,
            ));
        }

        let evidence = ResearchEvidence {
            id: new_uuid(),
            research_source_id: source_id,
            evidence_grade: grade,
            methodology: optional_text("methodology", input.methodology, trace)?,
            sample_description: optional_text(
                "sample_description",
                input.sample_description,
                trace,
            )?,
            applicable_scope: optional_text("applicable_scope", input.applicable_scope, trace)?,
            limitations: optional_text("limitations", input.limitations, trace)?,
            verification_status,
            created_at: current_timestamp_iso(),
        };

        self.evidence.create(&evidence).await?;
        self.record(
            "research_evidence.create",
            &evidence.id,
            None,
            Some(evidence_snapshot(&evidence)),
            trace,
        )
        .await?;

        Ok(evidence)
    }

    /// 分页查询研究证据。
    pub async fn list(
        &self,
        query: &ResearchEvidenceListQuery,
        page: &ValidatedPage,
    ) -> Result<PageResult<ResearchEvidence>, AppError> {
        self.evidence.list(query, page).await
    }

    async fn record(
        &self,
        action: &str,
        resource_id: &str,
        before: Option<Value>,
        after: Option<Value>,
        trace: &TraceId,
    ) -> Result<(), AppError> {
        self.audit
            .record(
                AuditEntry::new(
                    ActorType::User,
                    action,
                    "research_evidence",
                    OperationStatus::Success,
                    before,
                    after,
                )
                .with_resource_id(resource_id)
                .with_trace_id(trace.as_str()),
            )
            .await
    }
}

// ---------------------------------------------------------------------------
// 主张-证据关联服务
// ---------------------------------------------------------------------------

/// 主张-证据关联用例服务。
pub struct ClaimEvidenceLinkService<Link, Claim, Evidence, Audit> {
    links: Link,
    claims: Claim,
    evidence: Evidence,
    audit: Audit,
}

impl<Link, Claim, Evidence, Audit> ClaimEvidenceLinkService<Link, Claim, Evidence, Audit>
where
    Link: ClaimEvidenceLinkRepository,
    Claim: ResearchClaimRepository,
    Evidence: ResearchEvidenceRepository,
    Audit: ResearchAuditPort,
{
    /// 以仓储端口与审计端口构造服务。
    pub fn new(links: Link, claims: Claim, evidence: Evidence, audit: Audit) -> Self {
        Self {
            links,
            claims,
            evidence,
            audit,
        }
    }

    /// 建立主张 ↔ 证据关联（主张与证据均必须存在；支持关系代码合法）。
    pub async fn add(
        &self,
        input: CreateClaimEvidenceLinkInput,
        trace: &TraceId,
    ) -> Result<ClaimEvidenceLink, AppError> {
        let claim_id = require_text("claim_id", &input.claim_id, NAME_MAX, trace)?;
        let evidence_id = require_text("evidence_id", &input.evidence_id, NAME_MAX, trace)?;
        let support_type = SupportType::from_code(input.support_type.trim())
            .ok_or_else(|| validation_failed("support_type", "非法支持关系", trace))?;

        self.claims
            .find_by_id(&claim_id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;
        self.evidence
            .find_by_id(&evidence_id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;

        let link = ClaimEvidenceLink {
            id: new_uuid(),
            claim_id,
            evidence_id,
            support_type,
            relevance_note: optional_text("relevance_note", input.relevance_note, trace)?,
        };

        self.links.add(&link).await?;
        self.record(
            "claim_evidence_link.add",
            &link.id,
            None,
            Some(json!({
                "claim_id": link.claim_id,
                "evidence_id": link.evidence_id,
                "support_type": link.support_type.as_str(),
            })),
            trace,
        )
        .await?;

        Ok(link)
    }

    /// 按主张列出关联证据。
    pub async fn list_by_claim(&self, claim_id: &str) -> Result<Vec<ClaimEvidenceLink>, AppError> {
        self.links.list_by_claim(claim_id).await
    }

    /// 移除主张-证据关联；关联不存在返回 `NOT_FOUND`。
    pub async fn unlink(
        &self,
        input: UnlinkClaimEvidenceInput,
        trace: &TraceId,
    ) -> Result<(), AppError> {
        let claim_id = require_text("claim_id", &input.claim_id, NAME_MAX, trace)?;
        let evidence_id = require_text("evidence_id", &input.evidence_id, NAME_MAX, trace)?;
        self.claims
            .find_by_id(&claim_id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;
        self.evidence
            .find_by_id(&evidence_id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;

        let affected = self.links.remove_link(&claim_id, &evidence_id).await?;
        if affected == 0 {
            return Err(AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()));
        }

        self.record(
            "claim_evidence_link.remove",
            &claim_id,
            Some(json!({ "evidence_id": evidence_id })),
            None,
            trace,
        )
        .await?;
        Ok(())
    }

    async fn record(
        &self,
        action: &str,
        resource_id: &str,
        before: Option<Value>,
        after: Option<Value>,
        trace: &TraceId,
    ) -> Result<(), AppError> {
        self.audit
            .record(
                AuditEntry::new(
                    ActorType::User,
                    action,
                    "claim_evidence_link",
                    OperationStatus::Success,
                    before,
                    after,
                )
                .with_resource_id(resource_id)
                .with_trace_id(trace.as_str()),
            )
            .await
    }
}

// ---------------------------------------------------------------------------
// 研究报告服务
// ---------------------------------------------------------------------------

/// 研究报告用例服务（聚合根 + 不可变版本；恢复只生成新版本，docs/05 §7.6）。
pub struct ResearchReportService<Report, Task, Audit> {
    reports: Report,
    tasks: Task,
    audit: Audit,
}

impl<Report, Task, Audit> ResearchReportService<Report, Task, Audit>
where
    Report: ResearchReportRepository,
    Task: ResearchTaskRepository,
    Audit: ResearchAuditPort,
{
    /// 以仓储端口与审计端口构造服务。
    pub fn new(reports: Report, tasks: Task, audit: Audit) -> Self {
        Self {
            reports,
            tasks,
            audit,
        }
    }

    /// 创建研究报告（同时写入版本 1；关联任务必须存在）。
    pub async fn create(
        &self,
        input: CreateResearchReportInput,
        trace: &TraceId,
    ) -> Result<ResearchReport, AppError> {
        let task_id = require_text("research_task_id", &input.research_task_id, NAME_MAX, trace)?;
        let title = require_text("title", &input.title, NAME_MAX, trace)?;
        let content = require_text("content", &input.content, CONTENT_MAX, trace)?;
        self.tasks
            .find_by_id(&task_id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;

        let now = current_timestamp_iso();
        let report = ResearchReport {
            id: new_uuid(),
            research_task_id: task_id,
            title,
            current_version_id: None,
            report_status: ReportStatus::Draft,
            revision: 1,
            created_at: now.clone(),
            updated_at: now,
        };
        self.reports.create(&report).await?;

        let version = ResearchReportVersion {
            id: new_uuid(),
            report_id: report.id.clone(),
            version_number: 1,
            content: content.clone(),
            restored_from_version_id: None,
            created_by: None,
            created_at: current_timestamp_iso(),
        };
        self.reports.add_version(&version).await?;

        let mut with_version = report.clone();
        with_version.current_version_id = Some(version.id.clone());
        self.reports.update_report(&with_version, 1).await?;

        self.record(
            "research_report.create",
            &with_version.id,
            None,
            Some(report_snapshot(&with_version, Some(&version))),
            trace,
        )
        .await?;

        Ok(with_version)
    }

    /// 按 id 读取报告聚合根。
    pub async fn get(&self, id: &str, trace: &TraceId) -> Result<ResearchReport, AppError> {
        let id = require_text("id", id, NAME_MAX, trace)?;
        self.reports
            .find_by_id(&id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))
    }

    /// 分页查询报告。
    pub async fn list(
        &self,
        query: &ResearchReportListQuery,
        page: &ValidatedPage,
    ) -> Result<PageResult<ResearchReport>, AppError> {
        self.reports.list(query, page).await
    }

    /// 报告审核（通过 → approved；不通过 → draft；乐观锁版本校验）。
    pub async fn review(
        &self,
        input: ReviewResearchReportInput,
        trace: &TraceId,
    ) -> Result<ResearchReport, AppError> {
        let id = require_text("id", &input.id, NAME_MAX, trace)?;
        if input.expected_revision < 1 {
            return Err(validation_failed(
                "expected_revision",
                "版本号必须 ≥ 1",
                trace,
            ));
        }
        let mut existing = self.get(&id, trace).await?;
        let before = report_snapshot(&existing, None);

        existing.report_status = if input.approved {
            ReportStatus::Approved
        } else {
            ReportStatus::Draft
        };
        existing.revision = input.expected_revision + 1;
        existing.updated_at = current_timestamp_iso();

        let updated = self
            .reports
            .update_report(&existing, input.expected_revision)
            .await?;
        if updated == 0 {
            return Err(AppError::from_code(
                ErrorCode::OPTIMISTIC_LOCK_FAILED,
                trace.clone(),
            ));
        }

        self.record(
            "research_report.review",
            &existing.id,
            Some(before),
            Some(report_snapshot(&existing, None)),
            trace,
        )
        .await?;

        Ok(existing)
    }

    /// 从历史版本恢复为新版本（复制内容、版本号递增、记录恢复来源；历史版本不覆盖）。
    pub async fn restore_version(
        &self,
        input: RestoreReportVersionInput,
        trace: &TraceId,
    ) -> Result<ResearchReportVersion, AppError> {
        let id = require_text("id", &input.id, NAME_MAX, trace)?;
        let source_version_id = require_text(
            "source_version_id",
            &input.source_version_id,
            NAME_MAX,
            trace,
        )?;

        let report = self.get(&id, trace).await?;
        let source = self
            .reports
            .find_version(&source_version_id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;
        if source.report_id != report.id {
            return Err(AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()));
        }

        let next_number = self.reports.next_version_number(&report.id).await?;
        let restored = ResearchReportVersion {
            id: new_uuid(),
            report_id: report.id.clone(),
            version_number: next_number,
            content: source.content.clone(),
            restored_from_version_id: Some(source.id.clone()),
            created_by: optional_text("created_by", input.created_by, trace)?,
            created_at: current_timestamp_iso(),
        };
        self.reports.add_version(&restored).await?;

        let mut linked = report.clone();
        linked.current_version_id = Some(restored.id.clone());
        linked.revision += 1;
        linked.updated_at = current_timestamp_iso();
        self.reports.update_report(&linked, report.revision).await?;

        self.record(
            "research_report.restore_version",
            &linked.id,
            Some(report_snapshot(&report, None)),
            Some(report_snapshot(&linked, Some(&restored))),
            trace,
        )
        .await?;

        Ok(restored)
    }

    /// 按版本 id 读取版本（服务层只读；不经过聚合根校验）。
    pub async fn find_version(
        &self,
        version_id: &str,
        trace: &TraceId,
    ) -> Result<Option<ResearchReportVersion>, AppError> {
        let version_id = require_text("version_id", version_id, NAME_MAX, trace)?;
        self.reports.find_version(&version_id).await
    }

    /// 列出报告全部历史版本（按版本号升序）。
    pub async fn list_versions(
        &self,
        report_id: &str,
    ) -> Result<Vec<ResearchReportVersion>, AppError> {
        self.reports.list_versions(report_id).await
    }

    async fn record(
        &self,
        action: &str,
        resource_id: &str,
        before: Option<Value>,
        after: Option<Value>,
        trace: &TraceId,
    ) -> Result<(), AppError> {
        self.audit
            .record(
                AuditEntry::new(
                    ActorType::User,
                    action,
                    "research_report",
                    OperationStatus::Success,
                    before,
                    after,
                )
                .with_resource_id(resource_id)
                .with_trace_id(trace.as_str()),
            )
            .await
    }
}

// ---------------------------------------------------------------------------
// 选题 ↔ 研究关联服务
// ---------------------------------------------------------------------------

/// 选题 ↔ 研究任务 / 报告关联用例服务（docs/17 §5.2 topic_link_research）。
pub struct ResearchLinkService<Topic, Task, Report, Link, Audit> {
    topics: Topic,
    tasks: Task,
    reports: Report,
    links: Link,
    audit: Audit,
}

impl<Topic, Task, Report, Link, Audit> ResearchLinkService<Topic, Task, Report, Link, Audit>
where
    Topic: TopicRepository,
    Task: ResearchTaskRepository,
    Report: ResearchReportRepository,
    Link: TopicResearchLinkRepository,
    Audit: ResearchAuditPort,
{
    /// 以仓储端口与审计端口构造服务。
    pub fn new(topics: Topic, tasks: Task, reports: Report, links: Link, audit: Audit) -> Self {
        Self {
            topics,
            tasks,
            reports,
            links,
            audit,
        }
    }

    /// 建立选题 ↔ 研究任务 / 报告关联；选题与目标对象必须存在，且至少提供一个目标。
    pub async fn link(
        &self,
        input: TopicResearchLinkInput,
        trace: &TraceId,
    ) -> Result<TopicResearchLink, AppError> {
        let topic_id = require_text("topic_id", &input.topic_id, NAME_MAX, trace)?;
        if input.research_task_id.is_none() && input.research_report_id.is_none() {
            return Err(validation_failed(
                "research_task_id",
                "至少提供研究任务或研究报告一个目标",
                trace,
            ));
        }
        self.topics
            .find_by_id(&topic_id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;

        let research_task_id = optional_text("research_task_id", input.research_task_id, trace)?;
        let research_report_id =
            optional_text("research_report_id", input.research_report_id, trace)?;

        if let Some(task_id) = research_task_id.as_deref() {
            self.tasks
                .find_by_id(task_id)
                .await?
                .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;
        }
        if let Some(report_id) = research_report_id.as_deref() {
            self.reports
                .find_by_id(report_id)
                .await?
                .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;
        }

        let existing = self.links.list_by_topic(&topic_id).await?;
        let duplicate = existing.iter().any(|item| {
            item.research_task_id == research_task_id
                && item.research_report_id == research_report_id
        });
        if duplicate {
            return Err(AppError::from_code(ErrorCode::CONFLICT, trace.clone()));
        }

        let link = TopicResearchLink {
            id: new_uuid(),
            topic_id,
            research_task_id,
            research_report_id,
            relation_type: optional_text("relation_type", input.relation_type, trace)?
                .unwrap_or_else(|| "linked".to_owned()),
            created_at: current_timestamp_iso(),
        };

        self.links.add(&link).await?;
        self.record(
            "research_link.topic_link",
            &link.id,
            None,
            Some(json!({
                "topic_id": link.topic_id,
                "research_task_id": link.research_task_id,
                "research_report_id": link.research_report_id,
                "relation_type": link.relation_type,
            })),
            trace,
        )
        .await?;

        Ok(link)
    }

    async fn record(
        &self,
        action: &str,
        resource_id: &str,
        before: Option<Value>,
        after: Option<Value>,
        trace: &TraceId,
    ) -> Result<(), AppError> {
        self.audit
            .record(
                AuditEntry::new(
                    ActorType::User,
                    action,
                    "topic_research_link",
                    OperationStatus::Success,
                    before,
                    after,
                )
                .with_resource_id(resource_id)
                .with_trace_id(trace.as_str()),
            )
            .await
    }
}

// ---------------------------------------------------------------------------
// 快照与校验辅助
// ---------------------------------------------------------------------------

fn task_snapshot(task: &ResearchTask) -> Value {
    json!({
        "id": task.id,
        "project_id": task.project_id,
        "title": task.title,
        "research_question": task.research_question,
        "objective": task.objective,
        "scope": task.scope,
        "task_status": task.task_status.as_str(),
        "revision": task.revision,
    })
}

fn source_snapshot(source: &ResearchSource) -> Value {
    json!({
        "id": source.id,
        "research_task_id": source.research_task_id,
        "source_type": source.source_type,
        "title": source.title,
        "author": source.author,
        "publisher": source.publisher,
        "publication_date": source.publication_date,
        "source_url": source.source_url,
        "doi": source.doi,
        "isbn": source.isbn,
        "document_asset_id": source.document_asset_id,
        "source_status": source.source_status,
    })
}

fn claim_snapshot(claim: &ResearchClaim) -> Value {
    json!({
        "id": claim.id,
        "research_task_id": claim.research_task_id,
        "claim_text": claim.claim_text,
        "confidence_level": claim.confidence_level,
        "verification_status": claim.verification_status.as_str(),
        "limitations": claim.limitations,
    })
}

fn evidence_snapshot(evidence: &ResearchEvidence) -> Value {
    json!({
        "id": evidence.id,
        "research_source_id": evidence.research_source_id,
        "evidence_grade": evidence.evidence_grade.as_str(),
        "methodology": evidence.methodology,
        "sample_description": evidence.sample_description,
        "applicable_scope": evidence.applicable_scope,
        "limitations": evidence.limitations,
        "verification_status": evidence.verification_status.as_str(),
    })
}

fn report_snapshot(report: &ResearchReport, version: Option<&ResearchReportVersion>) -> Value {
    let mut value = json!({
        "id": report.id,
        "research_task_id": report.research_task_id,
        "title": report.title,
        "current_version_id": report.current_version_id,
        "report_status": report.report_status.as_str(),
        "revision": report.revision,
    });
    if let Some(version) = version {
        value["version_number"] = json!(version.version_number);
        value["restored_from_version_id"] = json!(version.restored_from_version_id);
    }
    value
}

fn require_text(field: &str, value: &str, max: usize, trace: &TraceId) -> Result<String, AppError> {
    let trimmed = value.trim().to_owned();
    if trimmed.is_empty() {
        return Err(validation_failed(field, "不能为空", trace));
    }
    if trimmed.chars().count() > max {
        return Err(validation_failed(
            field,
            &format!("长度不能超过 {max} 字符"),
            trace,
        ));
    }
    Ok(trimmed)
}

fn optional_text(
    field: &str,
    value: Option<String>,
    trace: &TraceId,
) -> Result<Option<String>, AppError> {
    match value {
        Some(raw) => {
            let trimmed = raw.trim().to_owned();
            if trimmed.is_empty() {
                Ok(None)
            } else {
                require_text(field, &trimmed, TEXT_MAX, trace).map(Some)
            }
        }
        None => Ok(None),
    }
}

fn validation_failed(field: &str, reason: &str, trace: &TraceId) -> AppError {
    AppError::new(
        ErrorCode::VALIDATION_FAILED,
        reason,
        Some(json!({ "field": field })),
        trace.clone(),
    )
}
