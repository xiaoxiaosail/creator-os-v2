//! 选题 / 灵感用例服务（灵感 CRUD / 归档、选题 CRUD / 归档、灵感→选题、选题→项目）。
//!
//! 编排顺序：输入校验 → 加载聚合 → 领域规则 → 仓储端口 → 审计追加（docs/06 §5.3）。
//! 本层不写 SQL、不接触运行时；错误口径：校验失败 `VALIDATION_FAILED`；记录不存在
//! `NOT_FOUND`；唯一冲突 `CONFLICT`；版本不符 `OPTIMISTIC_LOCK_FAILED`；终态编辑
//! `INVALID_STATE`（均为 shared 冻结错误码，不新增码）。

use domain::project::{ContentProject, ProjectRepository, ProjectStage, ProjectStatus};
use domain::topic::{
    Inspiration, InspirationListQuery, InspirationRepository, InspirationTopicLink, Topic,
    TopicAuditPort, TopicListQuery, TopicProjectLink, TopicRepository, TopicStatus,
};
use serde_json::{json, Value};
use shared::audit::{ActorType, AuditEntry, OperationStatus};
use shared::error::{AppError, ErrorCode};
use shared::id::new_uuid;
use shared::pagination::{PageResult, ValidatedPage};
use shared::time::current_timestamp_iso;
use shared::trace::TraceId;

/// 选题名最大长度。
const NAME_MAX: usize = 100;
/// 可选文本字段最大长度。
const TEXT_MAX: usize = 500;

// ---------------------------------------------------------------------------
// 入参
// ---------------------------------------------------------------------------

/// 创建灵感入参。
#[derive(Debug, Clone)]
pub struct CreateInspirationInput {
    pub title: String,
    pub content: Option<String>,
    pub source_type: Option<String>,
    pub source_url: Option<String>,
    pub captured_at: Option<String>,
}

/// 编辑灵感入参。
#[derive(Debug, Clone)]
pub struct UpdateInspirationInput {
    pub id: String,
    pub expected_revision: i64,
    pub title: Option<String>,
    pub content: Option<String>,
    pub source_type: Option<String>,
    pub source_url: Option<String>,
    pub captured_at: Option<String>,
}

/// 归档灵感入参。
#[derive(Debug, Clone)]
pub struct ArchiveInspirationInput {
    pub id: String,
    pub expected_revision: i64,
}

/// 创建选题入参。
#[derive(Debug, Clone)]
pub struct CreateTopicInput {
    pub title: String,
    pub core_angle: Option<String>,
    pub target_audience: Option<String>,
    pub audience_need: Option<String>,
    pub content_value: Option<String>,
    pub differentiation: Option<String>,
    pub content_type: Option<String>,
    pub marketing_goal: Option<String>,
    pub priority: Option<String>,
}

/// 编辑选题入参。
#[derive(Debug, Clone)]
pub struct UpdateTopicInput {
    pub id: String,
    pub expected_revision: i64,
    pub title: Option<String>,
    pub core_angle: Option<String>,
    pub target_audience: Option<String>,
    pub audience_need: Option<String>,
    pub content_value: Option<String>,
    pub differentiation: Option<String>,
    pub content_type: Option<String>,
    pub marketing_goal: Option<String>,
    pub priority: Option<String>,
}

/// 归档选题入参。
#[derive(Debug, Clone)]
pub struct ArchiveTopicInput {
    pub id: String,
    pub expected_revision: i64,
}

/// 灵感转选题入参（保留原灵感与关联）。
#[derive(Debug, Clone)]
pub struct ConvertInspirationInput {
    pub inspiration_id: String,
    pub title: Option<String>,
    pub core_angle: Option<String>,
}

/// 选题转项目入参（保留选题记录与关联）。
#[derive(Debug, Clone)]
pub struct ConvertTopicToProjectInput {
    pub topic_id: String,
    pub project_name: Option<String>,
    pub creator_account_id: String,
    pub platform_id: String,
}

/// 选题 ↔ 项目关联入参（W0 裁决 W0-2027-01-02-04 §一）。
#[derive(Debug, Clone)]
pub struct LinkTopicProjectInput {
    pub topic_id: String,
    pub project_id: String,
    pub relation_type: Option<String>,
}

/// 移除选题 ↔ 项目关联入参。
#[derive(Debug, Clone)]
pub struct UnlinkTopicProjectInput {
    pub topic_id: String,
    pub project_id: String,
}

/// 手动关联缺省关系类型（沿用研究关联表既有默认值 `linked`，非新造业务枚举）。
const DEFAULT_PROJECT_RELATION_TYPE: &str = "linked";

// ---------------------------------------------------------------------------
// 灵感服务
// ---------------------------------------------------------------------------

/// 灵感用例服务。
pub struct InspirationService<Repo, Audit> {
    inspirations: Repo,
    audit: Audit,
}

impl<Repo, Audit> InspirationService<Repo, Audit>
where
    Repo: InspirationRepository,
    Audit: TopicAuditPort,
{
    /// 以仓储端口与审计端口构造服务。
    pub fn new(inspirations: Repo, audit: Audit) -> Self {
        Self {
            inspirations,
            audit,
        }
    }

    /// 创建灵感（标题必填）。
    pub async fn create(
        &self,
        input: CreateInspirationInput,
        trace: &TraceId,
    ) -> Result<Inspiration, AppError> {
        let title = require_text("title", &input.title, NAME_MAX, trace)?;
        let content = optional_text("content", input.content, trace)?;
        let source_type = optional_text("source_type", input.source_type, trace)?;
        let source_url = optional_text("source_url", input.source_url, trace)?;
        let captured_at = optional_text("captured_at", input.captured_at, trace)?;

        let now = current_timestamp_iso();
        let inspiration = Inspiration {
            id: new_uuid(),
            title,
            content,
            source_type,
            source_url,
            captured_at,
            revision: 1,
            created_at: now.clone(),
            archived_at: None,
            deleted_at: None,
        };

        self.inspirations.create(&inspiration).await?;
        self.record(
            "inspiration.create",
            &inspiration.id,
            None,
            Some(inspiration_snapshot(&inspiration)),
            trace,
        )
        .await?;

        Ok(inspiration)
    }

    /// 按 id 读取灵感。
    pub async fn get(&self, id: &str, trace: &TraceId) -> Result<Inspiration, AppError> {
        let id = require_text("id", id, NAME_MAX, trace)?;
        self.inspirations
            .find_by_id(&id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))
    }

    /// 分页查询灵感。
    pub async fn list(
        &self,
        query: &InspirationListQuery,
        page: &ValidatedPage,
    ) -> Result<PageResult<Inspiration>, AppError> {
        self.inspirations.list(query, page).await
    }

    /// 编辑灵感。
    pub async fn update(
        &self,
        input: UpdateInspirationInput,
        trace: &TraceId,
    ) -> Result<Inspiration, AppError> {
        let id = require_text("id", &input.id, NAME_MAX, trace)?;
        if input.expected_revision < 1 {
            return Err(validation_failed(
                "expected_revision",
                "版本号必须 ≥ 1",
                trace,
            ));
        }
        let title = match input.title {
            Some(value) => Some(require_text("title", &value, NAME_MAX, trace)?),
            None => None,
        };
        let content = optional_text("content", input.content, trace)?;
        let source_type = optional_text("source_type", input.source_type, trace)?;
        let source_url = optional_text("source_url", input.source_url, trace)?;
        let captured_at = optional_text("captured_at", input.captured_at, trace)?;

        let existing = self
            .inspirations
            .find_by_id(&id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;

        let before = inspiration_snapshot(&existing);
        let updated = Inspiration {
            title: title.unwrap_or(existing.title),
            content: content.or(existing.content),
            source_type: source_type.or(existing.source_type),
            source_url: source_url.or(existing.source_url),
            captured_at: captured_at.or(existing.captured_at),
            revision: input.expected_revision + 1,
            ..existing
        };

        let affected = self
            .inspirations
            .update(&updated, input.expected_revision)
            .await?;
        if affected == 0 {
            return Err(AppError::from_code(
                ErrorCode::OPTIMISTIC_LOCK_FAILED,
                trace.clone(),
            ));
        }

        self.record(
            "inspiration.update",
            &updated.id,
            Some(before),
            Some(inspiration_snapshot(&updated)),
            trace,
        )
        .await?;

        Ok(updated)
    }

    /// 归档灵感（软删除）。
    pub async fn archive(
        &self,
        input: ArchiveInspirationInput,
        trace: &TraceId,
    ) -> Result<Inspiration, AppError> {
        let id = require_text("id", &input.id, NAME_MAX, trace)?;
        if input.expected_revision < 1 {
            return Err(validation_failed(
                "expected_revision",
                "版本号必须 ≥ 1",
                trace,
            ));
        }

        let existing = self
            .inspirations
            .find_by_id(&id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;

        let now = current_timestamp_iso();
        let before = inspiration_snapshot(&existing);
        let affected = self
            .inspirations
            .archive(&id, input.expected_revision, &now)
            .await?;
        if affected == 0 {
            return Err(AppError::from_code(
                ErrorCode::OPTIMISTIC_LOCK_FAILED,
                trace.clone(),
            ));
        }

        let archived = Inspiration {
            archived_at: Some(now.clone()),
            deleted_at: Some(now.clone()),
            ..existing
        };

        self.record(
            "inspiration.archive",
            &archived.id,
            Some(before),
            Some(inspiration_snapshot(&archived)),
            trace,
        )
        .await?;

        Ok(archived)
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
                    "inspiration",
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
// 选题服务
// ---------------------------------------------------------------------------

/// 选题用例服务。
pub struct TopicService<TopicRepo, InspRepo, ProjectRepo, Audit> {
    topics: TopicRepo,
    inspirations: InspRepo,
    projects: ProjectRepo,
    audit: Audit,
}

impl<TopicRepo, InspRepo, ProjectRepo, Audit> TopicService<TopicRepo, InspRepo, ProjectRepo, Audit>
where
    TopicRepo: TopicRepository,
    InspRepo: InspirationRepository,
    ProjectRepo: ProjectRepository,
    Audit: TopicAuditPort,
{
    /// 以各仓储端口与审计端口构造服务。
    pub fn new(
        topics: TopicRepo,
        inspirations: InspRepo,
        projects: ProjectRepo,
        audit: Audit,
    ) -> Self {
        Self {
            topics,
            inspirations,
            projects,
            audit,
        }
    }

    /// 创建选题（初始状态 `pending_filtering`，revision 1）。
    pub async fn create(
        &self,
        input: CreateTopicInput,
        trace: &TraceId,
    ) -> Result<Topic, AppError> {
        let title = require_text("title", &input.title, NAME_MAX, trace)?;
        let core_angle = optional_text("core_angle", input.core_angle, trace)?;
        let target_audience = optional_text("target_audience", input.target_audience, trace)?;
        let audience_need = optional_text("audience_need", input.audience_need, trace)?;
        let content_value = optional_text("content_value", input.content_value, trace)?;
        let differentiation = optional_text("differentiation", input.differentiation, trace)?;
        let content_type = optional_text("content_type", input.content_type, trace)?;
        let marketing_goal = optional_text("marketing_goal", input.marketing_goal, trace)?;
        let priority = optional_text("priority", input.priority, trace)?;

        let now = current_timestamp_iso();
        let topic = Topic {
            id: new_uuid(),
            title,
            core_angle,
            target_audience,
            audience_need,
            content_value,
            differentiation,
            content_type,
            marketing_goal,
            priority,
            topic_status: TopicStatus::PendingFiltering,
            revision: 1,
            created_at: now.clone(),
            updated_at: now,
            archived_at: None,
            deleted_at: None,
        };

        self.topics.create(&topic).await?;
        self.record(
            "topic.create",
            &topic.id,
            None,
            Some(topic_snapshot(&topic)),
            trace,
        )
        .await?;

        Ok(topic)
    }

    /// 按 id 读取选题。
    pub async fn get(&self, id: &str, trace: &TraceId) -> Result<Topic, AppError> {
        let id = require_text("id", id, NAME_MAX, trace)?;
        self.topics
            .find_by_id(&id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))
    }

    /// 分页查询选题。
    pub async fn list(
        &self,
        query: &TopicListQuery,
        page: &ValidatedPage,
    ) -> Result<PageResult<Topic>, AppError> {
        self.topics.list(query, page).await
    }

    /// 编辑选题；终态（暂缓 / 已放弃）不可编辑。
    pub async fn update(
        &self,
        input: UpdateTopicInput,
        trace: &TraceId,
    ) -> Result<Topic, AppError> {
        let id = require_text("id", &input.id, NAME_MAX, trace)?;
        if input.expected_revision < 1 {
            return Err(validation_failed(
                "expected_revision",
                "版本号必须 ≥ 1",
                trace,
            ));
        }
        let title = match input.title {
            Some(value) => Some(require_text("title", &value, NAME_MAX, trace)?),
            None => None,
        };
        let core_angle = optional_text("core_angle", input.core_angle, trace)?;
        let target_audience = optional_text("target_audience", input.target_audience, trace)?;
        let audience_need = optional_text("audience_need", input.audience_need, trace)?;
        let content_value = optional_text("content_value", input.content_value, trace)?;
        let differentiation = optional_text("differentiation", input.differentiation, trace)?;
        let content_type = optional_text("content_type", input.content_type, trace)?;
        let marketing_goal = optional_text("marketing_goal", input.marketing_goal, trace)?;
        let priority = optional_text("priority", input.priority, trace)?;

        let existing = self
            .topics
            .find_by_id(&id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;

        if existing.topic_status.is_terminal() {
            return Err(AppError::new(
                ErrorCode::INVALID_STATE,
                "终态选题不可编辑",
                Some(json!({ "resource_id": id })),
                trace.clone(),
            ));
        }

        let now = current_timestamp_iso();
        let before = topic_snapshot(&existing);
        let updated = Topic {
            title: title.unwrap_or(existing.title),
            core_angle: core_angle.or(existing.core_angle),
            target_audience: target_audience.or(existing.target_audience),
            audience_need: audience_need.or(existing.audience_need),
            content_value: content_value.or(existing.content_value),
            differentiation: differentiation.or(existing.differentiation),
            content_type: content_type.or(existing.content_type),
            marketing_goal: marketing_goal.or(existing.marketing_goal),
            priority: priority.or(existing.priority),
            revision: input.expected_revision + 1,
            updated_at: now,
            ..existing
        };

        let affected = self
            .topics
            .update(&updated, input.expected_revision)
            .await?;
        if affected == 0 {
            return Err(AppError::from_code(
                ErrorCode::OPTIMISTIC_LOCK_FAILED,
                trace.clone(),
            ));
        }

        self.record(
            "topic.update",
            &updated.id,
            Some(before),
            Some(topic_snapshot(&updated)),
            trace,
        )
        .await?;

        Ok(updated)
    }

    /// 归档选题（软删除）。
    pub async fn archive(
        &self,
        input: ArchiveTopicInput,
        trace: &TraceId,
    ) -> Result<Topic, AppError> {
        let id = require_text("id", &input.id, NAME_MAX, trace)?;
        if input.expected_revision < 1 {
            return Err(validation_failed(
                "expected_revision",
                "版本号必须 ≥ 1",
                trace,
            ));
        }

        let existing = self
            .topics
            .find_by_id(&id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;

        let now = current_timestamp_iso();
        let before = topic_snapshot(&existing);
        let affected = self
            .topics
            .archive(&id, input.expected_revision, &now)
            .await?;
        if affected == 0 {
            return Err(AppError::from_code(
                ErrorCode::OPTIMISTIC_LOCK_FAILED,
                trace.clone(),
            ));
        }

        let archived = Topic {
            archived_at: Some(now.clone()),
            deleted_at: Some(now.clone()),
            ..existing
        };

        self.record(
            "topic.archive",
            &archived.id,
            Some(before),
            Some(topic_snapshot(&archived)),
            trace,
        )
        .await?;

        Ok(archived)
    }

    /// 灵感转选题：由灵感生成选题并保留灵感关联，原灵感不删除。
    pub async fn convert_inspiration(
        &self,
        input: ConvertInspirationInput,
        trace: &TraceId,
    ) -> Result<Topic, AppError> {
        let inspiration_id =
            require_text("inspiration_id", &input.inspiration_id, NAME_MAX, trace)?;
        let inspiration = self
            .inspirations
            .find_by_id(&inspiration_id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;

        let now = current_timestamp_iso();
        let title = input.title.unwrap_or(inspiration.title.clone());
        let topic = Topic {
            id: new_uuid(),
            title,
            core_angle: input.core_angle.or(inspiration.content.clone()),
            target_audience: None,
            audience_need: None,
            content_value: None,
            differentiation: None,
            content_type: inspiration.source_type.clone(),
            marketing_goal: None,
            priority: None,
            topic_status: TopicStatus::PendingFiltering,
            revision: 1,
            created_at: now.clone(),
            updated_at: now,
            archived_at: None,
            deleted_at: None,
        };
        self.topics.create(&topic).await?;

        let link = InspirationTopicLink {
            id: new_uuid(),
            inspiration_id: inspiration.id.clone(),
            topic_id: topic.id.clone(),
            relation_type: "converted".to_owned(),
            created_at: current_timestamp_iso(),
        };
        self.topics.add_inspiration_link(&link).await?;

        self.record(
            "inspiration.convert_to_topic",
            &topic.id,
            None,
            Some(topic_snapshot(&topic)),
            trace,
        )
        .await?;

        Ok(topic)
    }

    /// 选题转项目：由选题生成内容项目并保留选题关联，原选题不删除。
    pub async fn convert_to_project(
        &self,
        input: ConvertTopicToProjectInput,
        trace: &TraceId,
    ) -> Result<ContentProject, AppError> {
        let topic_id = require_text("topic_id", &input.topic_id, NAME_MAX, trace)?;
        let creator_account_id = require_text(
            "creator_account_id",
            &input.creator_account_id,
            NAME_MAX,
            trace,
        )?;
        let platform_id = require_text("platform_id", &input.platform_id, NAME_MAX, trace)?;

        let topic = self
            .topics
            .find_by_id(&topic_id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;

        let project_name = input.project_name.unwrap_or(topic.title.clone());
        let now = current_timestamp_iso();
        let project = ContentProject {
            id: new_uuid(),
            project_code: new_uuid(),
            project_name,
            creator_account_id,
            platform_id,
            description: topic.core_angle.clone(),
            content_type: topic.content_type.clone(),
            primary_goal: topic.content_value.clone(),
            target_audience: topic.target_audience.clone(),
            project_status: ProjectStatus::Inspiration,
            current_stage: ProjectStage::Overview,
            planned_publish_at: None,
            actual_publish_at: None,
            created_by: None,
            revision: 1,
            created_at: now.clone(),
            updated_at: now,
            archived_at: None,
            deleted_at: None,
        };
        self.projects.create(&project).await?;

        let link = TopicProjectLink {
            id: new_uuid(),
            topic_id: topic.id.clone(),
            project_id: project.id.clone(),
            relation_type: "converted".to_owned(),
        };
        self.topics.add_project_link(&link).await?;

        self.record(
            "topic.convert_to_project",
            &project.id,
            None,
            Some(project_snapshot(&project)),
            trace,
        )
        .await?;

        Ok(project)
    }

    /// 选题关联到项目（选题与项目均必须存在；重复关联由唯一约束映射 `CONFLICT`）。
    pub async fn link_project(
        &self,
        input: LinkTopicProjectInput,
        trace: &TraceId,
    ) -> Result<TopicProjectLink, AppError> {
        let topic_id = require_text("topic_id", &input.topic_id, NAME_MAX, trace)?;
        let project_id = require_text("project_id", &input.project_id, NAME_MAX, trace)?;
        self.topics
            .find_by_id(&topic_id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;
        self.projects
            .find_by_id(&project_id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;

        let relation_type = optional_text("relation_type", input.relation_type, trace)?
            .unwrap_or_else(|| DEFAULT_PROJECT_RELATION_TYPE.to_owned());
        let link = TopicProjectLink {
            id: new_uuid(),
            topic_id,
            project_id,
            relation_type,
        };
        self.topics.add_project_link(&link).await?;

        self.record(
            "topic.link_project",
            &link.id,
            None,
            Some(topic_project_link_snapshot(&link)),
            trace,
        )
        .await?;

        Ok(link)
    }

    /// 移除选题-项目关联；关联不存在返回 `NOT_FOUND`。
    pub async fn unlink_project(
        &self,
        input: UnlinkTopicProjectInput,
        trace: &TraceId,
    ) -> Result<(), AppError> {
        let topic_id = require_text("topic_id", &input.topic_id, NAME_MAX, trace)?;
        let project_id = require_text("project_id", &input.project_id, NAME_MAX, trace)?;
        self.topics
            .find_by_id(&topic_id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;

        let affected = self
            .topics
            .remove_project_link(&topic_id, &project_id)
            .await?;
        if affected == 0 {
            return Err(AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()));
        }

        self.record(
            "topic.unlink_project",
            &topic_id,
            Some(json!({ "project_id": project_id })),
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
                    "topic",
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

fn inspiration_snapshot(inspiration: &Inspiration) -> Value {
    json!({
        "id": inspiration.id,
        "title": inspiration.title,
        "content": inspiration.content,
        "source_type": inspiration.source_type,
        "source_url": inspiration.source_url,
        "captured_at": inspiration.captured_at,
    })
}

fn topic_snapshot(topic: &Topic) -> Value {
    json!({
        "id": topic.id,
        "title": topic.title,
        "core_angle": topic.core_angle,
        "target_audience": topic.target_audience,
        "audience_need": topic.audience_need,
        "content_value": topic.content_value,
        "differentiation": topic.differentiation,
        "content_type": topic.content_type,
        "marketing_goal": topic.marketing_goal,
        "priority": topic.priority,
        "topic_status": topic.topic_status.as_str(),
        "revision": topic.revision,
    })
}

fn project_snapshot(project: &ContentProject) -> Value {
    json!({
        "id": project.id,
        "project_name": project.project_name,
        "creator_account_id": project.creator_account_id,
        "platform_id": project.platform_id,
        "content_type": project.content_type,
        "target_audience": project.target_audience,
    })
}

fn topic_project_link_snapshot(link: &TopicProjectLink) -> Value {
    json!({
        "id": link.id,
        "topic_id": link.topic_id,
        "project_id": link.project_id,
        "relation_type": link.relation_type,
    })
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
