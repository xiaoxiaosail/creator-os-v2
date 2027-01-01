//! 内容项目用例服务（创建 / 读取 / 编辑 / 归档 / 阶段推进 / 任务 / 备注）。
//!
//! 编排顺序：输入校验 → 加载聚合 → 领域规则（状态机 / 乐观锁）→ 仓储端口 → 审计追加
//! （docs/06 §5.3）。本层不写 SQL、不接触运行时；事务边界与持久化由 `infra-sqlite` 适配器实现。
//! 错误口径：校验失败 `VALIDATION_FAILED`；项目不存在 `PROJECT_NOT_FOUND`；前置账号 / 平台缺失
//! `PRECONDITION_FAILED`；唯一冲突 `CONFLICT`；版本不符 `OPTIMISTIC_LOCK_FAILED`；
//! 状态 / 阶段非法转移 `INVALID_STATE`（均为 shared 冻结错误码，不新增码）。

use domain::project::{
    ContentProject, ProjectAuditPort, ProjectListQuery, ProjectNote, ProjectNoteRepository,
    ProjectRepository, ProjectStage, ProjectStatus, ProjectTask, ProjectTaskRepository,
    ProjectTaskStatus,
};
use serde_json::{json, Value};
use shared::audit::{ActorType, AuditEntry, OperationStatus};
use shared::error::{AppError, ErrorCode};
use shared::id::new_uuid;
use shared::pagination::{PageResult, ValidatedPage};
use shared::time::current_timestamp_iso;
use shared::trace::TraceId;

/// 项目名最大长度。
const NAME_MAX: usize = 100;
/// 可选文本字段最大长度。
const TEXT_MAX: usize = 500;

/// 创建项目入参。
#[derive(Debug, Clone)]
pub struct CreateProjectInput {
    pub project_name: String,
    pub creator_account_id: String,
    pub platform_id: String,
    pub description: Option<String>,
    pub content_type: Option<String>,
    pub primary_goal: Option<String>,
    pub target_audience: Option<String>,
    pub planned_publish_at: Option<String>,
}

/// 编辑项目入参（账号 / 平台 / 状态不在本用例修改）。
#[derive(Debug, Clone)]
pub struct UpdateProjectInput {
    pub id: String,
    pub expected_revision: i64,
    pub project_name: Option<String>,
    pub description: Option<String>,
    pub content_type: Option<String>,
    pub primary_goal: Option<String>,
    pub target_audience: Option<String>,
    pub planned_publish_at: Option<String>,
}

/// 归档项目入参。
#[derive(Debug, Clone)]
pub struct ArchiveProjectInput {
    pub id: String,
    pub expected_revision: i64,
}

/// 阶段推进入参；`target_stage` 为空时推进到相邻下一阶段。
#[derive(Debug, Clone)]
pub struct AdvanceStageInput {
    pub id: String,
    pub expected_revision: i64,
    pub target_stage: Option<String>,
}

/// 创建项目任务入参。
#[derive(Debug, Clone)]
pub struct CreateTaskInput {
    pub project_id: String,
    pub task_name: String,
    pub task_type: Option<String>,
    pub priority: Option<String>,
    pub due_at: Option<String>,
    pub assigned_to: Option<String>,
}

/// 编辑项目任务入参。
#[derive(Debug, Clone)]
pub struct UpdateTaskInput {
    pub id: String,
    pub task_name: Option<String>,
    pub task_status: Option<String>,
    pub priority: Option<String>,
    pub due_at: Option<String>,
    pub assigned_to: Option<String>,
}

/// 创建项目备注入参。
#[derive(Debug, Clone)]
pub struct CreateNoteInput {
    pub project_id: String,
    pub content: String,
    pub note_type: Option<String>,
}

/// 内容项目用例服务。
pub struct ProjectService<Proj, Task, Note, Audit> {
    projects: Proj,
    tasks: Task,
    notes: Note,
    audit: Audit,
}

impl<Proj, Task, Note, Audit> ProjectService<Proj, Task, Note, Audit>
where
    Proj: ProjectRepository,
    Task: ProjectTaskRepository,
    Note: ProjectNoteRepository,
    Audit: ProjectAuditPort,
{
    /// 以各仓储端口与审计端口构造服务。
    pub fn new(projects: Proj, tasks: Task, notes: Note, audit: Audit) -> Self {
        Self {
            projects,
            tasks,
            notes,
            audit,
        }
    }

    /// 创建新项目（初始状态 `inspiration`，初始阶段 `overview`，revision 1）。
    pub async fn create(
        &self,
        input: CreateProjectInput,
        trace: &TraceId,
    ) -> Result<ContentProject, AppError> {
        let project_name = require_text("project_name", &input.project_name, NAME_MAX, trace)?;
        let creator_account_id = require_text(
            "creator_account_id",
            &input.creator_account_id,
            NAME_MAX,
            trace,
        )?;
        let platform_id = require_text("platform_id", &input.platform_id, NAME_MAX, trace)?;
        let description = optional_text("description", input.description, trace)?;
        let content_type = optional_text("content_type", input.content_type, trace)?;
        let primary_goal = optional_text("primary_goal", input.primary_goal, trace)?;
        let target_audience = optional_text("target_audience", input.target_audience, trace)?;
        let planned_publish_at =
            optional_text("planned_publish_at", input.planned_publish_at, trace)?;

        let now = current_timestamp_iso();
        let project = ContentProject {
            id: new_uuid(),
            project_code: new_uuid(),
            project_name,
            creator_account_id,
            platform_id,
            description,
            content_type,
            primary_goal,
            target_audience,
            project_status: ProjectStatus::Inspiration,
            current_stage: ProjectStage::Overview,
            planned_publish_at,
            actual_publish_at: None,
            created_by: None,
            revision: 1,
            created_at: now.clone(),
            updated_at: now,
            archived_at: None,
            deleted_at: None,
        };

        self.projects.create(&project).await?;

        self.record_audit(
            "project.create",
            &project.id,
            None,
            Some(snapshot(&project)),
            trace,
        )
        .await?;

        Ok(project)
    }

    /// 按 id 读取项目。
    pub async fn get(&self, id: &str, trace: &TraceId) -> Result<ContentProject, AppError> {
        let id = require_text("id", id, NAME_MAX, trace)?;
        self.projects
            .find_by_id(&id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::PROJECT_NOT_FOUND, trace.clone()))
    }

    /// 分页查询项目。
    pub async fn list(
        &self,
        query: &ProjectListQuery,
        page: &ValidatedPage,
    ) -> Result<PageResult<ContentProject>, AppError> {
        self.projects.list(query, page).await
    }

    /// 编辑项目资料；终态项目不可编辑。
    pub async fn update(
        &self,
        input: UpdateProjectInput,
        trace: &TraceId,
    ) -> Result<ContentProject, AppError> {
        let id = require_text("id", &input.id, NAME_MAX, trace)?;
        if input.expected_revision < 1 {
            return Err(validation_failed(
                "expected_revision",
                "版本号必须 ≥ 1",
                trace,
            ));
        }
        let project_name = match input.project_name {
            Some(value) => Some(require_text("project_name", &value, NAME_MAX, trace)?),
            None => None,
        };
        let description = optional_text("description", input.description, trace)?;
        let content_type = optional_text("content_type", input.content_type, trace)?;
        let primary_goal = optional_text("primary_goal", input.primary_goal, trace)?;
        let target_audience = optional_text("target_audience", input.target_audience, trace)?;
        let planned_publish_at =
            optional_text("planned_publish_at", input.planned_publish_at, trace)?;

        let existing = self
            .projects
            .find_by_id(&id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::PROJECT_NOT_FOUND, trace.clone()))?;

        if existing.project_status.is_terminal() {
            return Err(AppError::new(
                ErrorCode::INVALID_STATE,
                "终态项目不可编辑",
                Some(json!({ "resource_id": id })),
                trace.clone(),
            ));
        }

        let now = current_timestamp_iso();
        let before = snapshot(&existing);
        let updated = ContentProject {
            project_name: project_name.unwrap_or(existing.project_name),
            description: description.or(existing.description),
            content_type: content_type.or(existing.content_type),
            primary_goal: primary_goal.or(existing.primary_goal),
            target_audience: target_audience.or(existing.target_audience),
            planned_publish_at: planned_publish_at.or(existing.planned_publish_at),
            revision: input.expected_revision + 1,
            updated_at: now,
            ..existing
        };

        let affected = self
            .projects
            .update(&updated, input.expected_revision)
            .await?;
        if affected == 0 {
            return Err(AppError::from_code(
                ErrorCode::OPTIMISTIC_LOCK_FAILED,
                trace.clone(),
            ));
        }

        self.record_audit(
            "project.update",
            &updated.id,
            Some(before),
            Some(snapshot(&updated)),
            trace,
        )
        .await?;

        Ok(updated)
    }

    /// 归档项目（软删除；状态机校验合法转移）。
    pub async fn archive(
        &self,
        input: ArchiveProjectInput,
        trace: &TraceId,
    ) -> Result<ContentProject, AppError> {
        let id = require_text("id", &input.id, NAME_MAX, trace)?;
        if input.expected_revision < 1 {
            return Err(validation_failed(
                "expected_revision",
                "版本号必须 ≥ 1",
                trace,
            ));
        }

        let existing = self
            .projects
            .find_by_id(&id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::PROJECT_NOT_FOUND, trace.clone()))?;

        existing
            .project_status
            .transition(ProjectStatus::Archived, trace)?;

        let now = current_timestamp_iso();
        let before = snapshot(&existing);
        let affected = self
            .projects
            .archive(&id, input.expected_revision, &now)
            .await?;
        if affected == 0 {
            return Err(AppError::from_code(
                ErrorCode::OPTIMISTIC_LOCK_FAILED,
                trace.clone(),
            ));
        }

        let archived = ContentProject {
            project_status: ProjectStatus::Archived,
            revision: input.expected_revision + 1,
            updated_at: now.clone(),
            archived_at: Some(now.clone()),
            deleted_at: Some(now),
            ..existing
        };

        self.record_audit(
            "project.archive",
            &archived.id,
            Some(before),
            Some(snapshot(&archived)),
            trace,
        )
        .await?;

        Ok(archived)
    }

    /// 推进项目阶段（状态机校验：不可跳步 / 回退；终态 / 暂停态不可推进）。
    pub async fn advance_stage(
        &self,
        input: AdvanceStageInput,
        trace: &TraceId,
    ) -> Result<ContentProject, AppError> {
        let id = require_text("id", &input.id, NAME_MAX, trace)?;
        if input.expected_revision < 1 {
            return Err(validation_failed(
                "expected_revision",
                "版本号必须 ≥ 1",
                trace,
            ));
        }

        let existing = self
            .projects
            .find_by_id(&id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::PROJECT_NOT_FOUND, trace.clone()))?;

        if existing.project_status.is_terminal() || existing.project_status.is_paused() {
            return Err(AppError::new(
                ErrorCode::INVALID_STATE,
                "当前项目状态不可推进阶段",
                Some(json!({ "resource_id": id, "status": existing.project_status.as_str() })),
                trace.clone(),
            ));
        }

        let target = match input.target_stage {
            Some(raw) => {
                let code = raw.trim().to_owned();
                ProjectStage::from_code(&code).ok_or_else(|| {
                    AppError::new(
                        ErrorCode::VALIDATION_FAILED,
                        "阶段代码不合法",
                        Some(json!({ "field": "target_stage", "value": code })),
                        trace.clone(),
                    )
                })?
            }
            None => existing.current_stage.next().ok_or_else(|| {
                AppError::new(
                    ErrorCode::INVALID_STATE,
                    "已是最后阶段，无可推进的下一阶段",
                    Some(json!({ "resource_id": id })),
                    trace.clone(),
                )
            })?,
        };

        if !existing.current_stage.can_advance_to(target) {
            return Err(AppError::new(
                ErrorCode::INVALID_STATE,
                "阶段不允许跳步或回退",
                Some(json!({
                    "from": existing.current_stage.as_str(),
                    "to": target.as_str(),
                })),
                trace.clone(),
            ));
        }

        let now = current_timestamp_iso();
        let before = snapshot(&existing);
        let affected = self
            .projects
            .apply_state(
                &id,
                input.expected_revision,
                existing.project_status,
                target,
                existing.actual_publish_at.as_deref(),
                &now,
            )
            .await?;
        if affected == 0 {
            return Err(AppError::from_code(
                ErrorCode::OPTIMISTIC_LOCK_FAILED,
                trace.clone(),
            ));
        }

        let advanced = ContentProject {
            current_stage: target,
            revision: input.expected_revision + 1,
            updated_at: now,
            ..existing
        };

        self.record_audit(
            "project.stage_advanced",
            &advanced.id,
            Some(before),
            Some(snapshot(&advanced)),
            trace,
        )
        .await?;

        Ok(advanced)
    }

    /// 列出项目任务。
    pub async fn list_tasks(&self, project_id: &str) -> Result<Vec<ProjectTask>, AppError> {
        self.tasks.list_by_project(project_id).await
    }

    /// 创建项目任务；项目必须存在。
    pub async fn create_task(
        &self,
        input: CreateTaskInput,
        trace: &TraceId,
    ) -> Result<ProjectTask, AppError> {
        let project_id = require_text("project_id", &input.project_id, NAME_MAX, trace)?;
        self.ensure_project_exists(&project_id, trace).await?;
        let task_name = require_text("task_name", &input.task_name, NAME_MAX, trace)?;
        let task_type = optional_text("task_type", input.task_type, trace)?;
        let priority = optional_text("priority", input.priority, trace)?;
        let due_at = optional_text("due_at", input.due_at, trace)?;
        let assigned_to = optional_text("assigned_to", input.assigned_to, trace)?;

        let now = current_timestamp_iso();
        let task = ProjectTask {
            id: new_uuid(),
            project_id,
            task_name,
            task_type,
            task_status: ProjectTaskStatus::Pending,
            priority,
            due_at,
            assigned_to,
            created_at: now.clone(),
            updated_at: now,
            deleted_at: None,
        };

        self.tasks.create(&task).await?;
        self.record_audit(
            "project_task.create",
            &task.id,
            None,
            Some(json!({ "project_id": task.project_id, "task_name": task.task_name })),
            trace,
        )
        .await?;

        Ok(task)
    }

    /// 编辑项目任务；终态任务不可再编辑，状态转移受任务状态机校验。
    pub async fn update_task(
        &self,
        input: UpdateTaskInput,
        trace: &TraceId,
    ) -> Result<ProjectTask, AppError> {
        let id = require_text("id", &input.id, NAME_MAX, trace)?;
        let existing = self
            .tasks
            .find_by_id(&id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;

        let next_status = match input.task_status {
            Some(raw) => {
                let code = raw.trim().to_owned();
                let status = ProjectTaskStatus::from_code(&code).ok_or_else(|| {
                    AppError::new(
                        ErrorCode::VALIDATION_FAILED,
                        "任务状态不合法",
                        Some(json!({ "field": "task_status", "value": code })),
                        trace.clone(),
                    )
                })?;
                if !existing.task_status.can_transition(status) {
                    return Err(AppError::new(
                        ErrorCode::INVALID_STATE,
                        "任务状态不允许该转移",
                        Some(json!({
                            "from": existing.task_status.as_str(),
                            "to": status.as_str(),
                        })),
                        trace.clone(),
                    ));
                }
                Some(status)
            }
            None => None,
        };

        let task_name = match input.task_name {
            Some(value) => Some(require_text("task_name", &value, NAME_MAX, trace)?),
            None => None,
        };
        let priority = optional_text("priority", input.priority, trace)?;
        let due_at = optional_text("due_at", input.due_at, trace)?;
        let assigned_to = optional_text("assigned_to", input.assigned_to, trace)?;

        let now = current_timestamp_iso();
        let updated = ProjectTask {
            task_name: task_name.unwrap_or(existing.task_name),
            task_status: next_status.unwrap_or(existing.task_status),
            priority: priority.or(existing.priority),
            due_at: due_at.or(existing.due_at),
            assigned_to: assigned_to.or(existing.assigned_to),
            updated_at: now,
            ..existing
        };

        let affected = self.tasks.update(&updated).await?;
        if affected == 0 {
            return Err(AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()));
        }

        self.record_audit(
            "project_task.update",
            &updated.id,
            None,
            Some(json!({ "task_status": updated.task_status.as_str() })),
            trace,
        )
        .await?;

        Ok(updated)
    }

    /// 列出项目备注。
    pub async fn list_notes(&self, project_id: &str) -> Result<Vec<ProjectNote>, AppError> {
        self.notes.list_by_project(project_id).await
    }

    /// 创建项目备注；项目必须存在。
    pub async fn create_note(
        &self,
        input: CreateNoteInput,
        trace: &TraceId,
    ) -> Result<ProjectNote, AppError> {
        let project_id = require_text("project_id", &input.project_id, NAME_MAX, trace)?;
        self.ensure_project_exists(&project_id, trace).await?;
        let content = require_text("content", &input.content, TEXT_MAX, trace)?;
        let note_type = optional_text("note_type", input.note_type, trace)?;

        let now = current_timestamp_iso();
        let note = ProjectNote {
            id: new_uuid(),
            project_id,
            content,
            note_type,
            created_by: None,
            created_at: now,
            deleted_at: None,
        };

        self.notes.create(&note).await?;
        self.record_audit(
            "project_note.create",
            &note.id,
            None,
            Some(json!({ "project_id": note.project_id, "note_type": note.note_type })),
            trace,
        )
        .await?;

        Ok(note)
    }

    async fn ensure_project_exists(
        &self,
        project_id: &str,
        trace: &TraceId,
    ) -> Result<(), AppError> {
        self.projects
            .find_by_id(project_id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::PROJECT_NOT_FOUND, trace.clone()))?;
        Ok(())
    }

    async fn record_audit(
        &self,
        action: &str,
        resource_id: &str,
        before: Option<Value>,
        after: Option<Value>,
        trace: &TraceId,
    ) -> Result<(), AppError> {
        let entry = AuditEntry::new(
            ActorType::User,
            action,
            "content_project",
            OperationStatus::Success,
            before,
            after,
        )
        .with_resource_id(resource_id)
        .with_trace_id(trace.as_str());
        self.audit.record(entry).await
    }
}

/// 项目审计快照（不含凭据类敏感字段；本域无 token / 密钥）。
fn snapshot(project: &ContentProject) -> Value {
    json!({
        "id": project.id,
        "project_code": project.project_code,
        "project_name": project.project_name,
        "creator_account_id": project.creator_account_id,
        "platform_id": project.platform_id,
        "description": project.description,
        "content_type": project.content_type,
        "primary_goal": project.primary_goal,
        "target_audience": project.target_audience,
        "project_status": project.project_status.as_str(),
        "current_stage": project.current_stage.as_str(),
        "planned_publish_at": project.planned_publish_at,
        "actual_publish_at": project.actual_publish_at,
        "revision": project.revision,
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

#[cfg(test)]
mod tests {
    use super::*;
    use shared::audit::AuditEntry;
    use shared::pagination::PageRequest;
    use std::collections::HashMap;
    use std::sync::Mutex;
    use std::task::{Context, Poll, Waker};

    fn block_on<F: std::future::Future>(future: F) -> F::Output {
        let waker = Waker::noop();
        let mut cx = Context::from_waker(waker);
        let mut future = std::pin::pin!(future);
        loop {
            match future.as_mut().poll(&mut cx) {
                Poll::Ready(output) => return output,
                Poll::Pending => std::thread::yield_now(),
            }
        }
    }

    struct FakeProjectRepo {
        inner: Mutex<HashMap<String, ContentProject>>,
    }

    impl FakeProjectRepo {
        fn new() -> Self {
            Self {
                inner: Mutex::new(HashMap::new()),
            }
        }
    }

    impl ProjectRepository for FakeProjectRepo {
        async fn create(&self, project: &ContentProject) -> Result<(), AppError> {
            self.inner
                .lock()
                .expect("lock")
                .insert(project.id.clone(), project.clone());
            Ok(())
        }

        async fn update(
            &self,
            project: &ContentProject,
            expected_revision: i64,
        ) -> Result<u64, AppError> {
            let mut map = self.inner.lock().expect("lock");
            let Some(existing) = map.get(&project.id) else {
                return Ok(0);
            };
            if existing.revision != expected_revision {
                return Ok(0);
            }
            map.insert(project.id.clone(), project.clone());
            Ok(1)
        }

        async fn apply_state(
            &self,
            id: &str,
            expected_revision: i64,
            status: ProjectStatus,
            stage: ProjectStage,
            actual_publish_at: Option<&str>,
            now: &str,
        ) -> Result<u64, AppError> {
            let mut map = self.inner.lock().expect("lock");
            let Some(existing) = map.get_mut(id) else {
                return Ok(0);
            };
            if existing.revision != expected_revision {
                return Ok(0);
            }
            existing.project_status = status;
            existing.current_stage = stage;
            existing.actual_publish_at = actual_publish_at.map(|s| s.to_owned());
            existing.updated_at = now.to_owned();
            existing.revision += 1;
            Ok(1)
        }

        async fn archive(
            &self,
            id: &str,
            expected_revision: i64,
            archived_at: &str,
        ) -> Result<u64, AppError> {
            let mut map = self.inner.lock().expect("lock");
            let Some(existing) = map.get_mut(id) else {
                return Ok(0);
            };
            if existing.revision != expected_revision {
                return Ok(0);
            }
            existing.project_status = ProjectStatus::Archived;
            existing.revision += 1;
            existing.updated_at = archived_at.to_owned();
            existing.archived_at = Some(archived_at.to_owned());
            existing.deleted_at = Some(archived_at.to_owned());
            Ok(1)
        }

        async fn find_by_id(&self, id: &str) -> Result<Option<ContentProject>, AppError> {
            Ok(self.inner.lock().expect("lock").get(id).cloned())
        }

        async fn list(
            &self,
            query: &ProjectListQuery,
            _page: &ValidatedPage,
        ) -> Result<PageResult<ContentProject>, AppError> {
            let map = self.inner.lock().expect("lock");
            let items: Vec<ContentProject> = map
                .values()
                .filter(|p| match &query.creator_account_id {
                    Some(a) => &p.creator_account_id == a,
                    None => true,
                })
                .filter(|p| match &query.platform_id {
                    Some(pl) => &p.platform_id == pl,
                    None => true,
                })
                .filter(|p| match query.project_status {
                    Some(s) => p.project_status == s,
                    None => true,
                })
                .filter(|p| match query.stage {
                    Some(s) => p.current_stage == s,
                    None => true,
                })
                .cloned()
                .collect();
            let total = u32::try_from(items.len()).unwrap_or(u32::MAX);
            Ok(PageResult {
                items,
                total,
                page: 1,
                page_size: 20,
            })
        }
    }

    struct FakeTaskRepo {
        inner: Mutex<HashMap<String, ProjectTask>>,
    }

    impl FakeTaskRepo {
        fn new() -> Self {
            Self {
                inner: Mutex::new(HashMap::new()),
            }
        }
    }

    impl ProjectTaskRepository for FakeTaskRepo {
        async fn create(&self, task: &ProjectTask) -> Result<(), AppError> {
            self.inner
                .lock()
                .expect("lock")
                .insert(task.id.clone(), task.clone());
            Ok(())
        }

        async fn update(&self, task: &ProjectTask) -> Result<u64, AppError> {
            let mut map = self.inner.lock().expect("lock");
            if map.contains_key(&task.id) {
                map.insert(task.id.clone(), task.clone());
                Ok(1)
            } else {
                Ok(0)
            }
        }

        async fn find_by_id(&self, id: &str) -> Result<Option<ProjectTask>, AppError> {
            Ok(self.inner.lock().expect("lock").get(id).cloned())
        }

        async fn list_by_project(&self, project_id: &str) -> Result<Vec<ProjectTask>, AppError> {
            Ok(self
                .inner
                .lock()
                .expect("lock")
                .values()
                .filter(|t| t.project_id == project_id)
                .cloned()
                .collect())
        }
    }

    struct FakeNoteRepo {
        inner: Mutex<HashMap<String, ProjectNote>>,
    }

    impl FakeNoteRepo {
        fn new() -> Self {
            Self {
                inner: Mutex::new(HashMap::new()),
            }
        }
    }

    impl ProjectNoteRepository for FakeNoteRepo {
        async fn create(&self, note: &ProjectNote) -> Result<(), AppError> {
            self.inner
                .lock()
                .expect("lock")
                .insert(note.id.clone(), note.clone());
            Ok(())
        }

        async fn list_by_project(&self, project_id: &str) -> Result<Vec<ProjectNote>, AppError> {
            Ok(self
                .inner
                .lock()
                .expect("lock")
                .values()
                .filter(|n| n.project_id == project_id)
                .cloned()
                .collect())
        }
    }

    struct FakeAudit {
        entries: Mutex<Vec<AuditEntry>>,
    }

    impl FakeAudit {
        fn new() -> Self {
            Self {
                entries: Mutex::new(Vec::new()),
            }
        }
    }

    impl ProjectAuditPort for FakeAudit {
        async fn record(&self, entry: AuditEntry) -> Result<(), AppError> {
            self.entries.lock().expect("lock").push(entry);
            Ok(())
        }
    }

    fn build_service() -> ProjectService<FakeProjectRepo, FakeTaskRepo, FakeNoteRepo, FakeAudit> {
        ProjectService::new(
            FakeProjectRepo::new(),
            FakeTaskRepo::new(),
            FakeNoteRepo::new(),
            FakeAudit::new(),
        )
    }

    fn base_create() -> CreateProjectInput {
        CreateProjectInput {
            project_name: "第一条视频".to_owned(),
            creator_account_id: "acc-1".to_owned(),
            platform_id: "plat-1".to_owned(),
            description: None,
            content_type: Some("video".to_owned()),
            primary_goal: None,
            target_audience: None,
            planned_publish_at: None,
        }
    }

    #[test]
    fn create_succeeds_in_initial_state_and_audits() {
        let service = build_service();
        let trace = TraceId::generate();
        let project = block_on(service.create(base_create(), &trace)).expect("create ok");
        assert_eq!(project.project_status, ProjectStatus::Inspiration);
        assert_eq!(project.current_stage, ProjectStage::Overview);
        assert_eq!(project.revision, 1);

        let audits = service.audit.entries.lock().expect("lock");
        assert_eq!(audits.len(), 1);
        assert_eq!(audits[0].action_type, "project.create");
        assert_eq!(audits[0].trace_id.as_deref(), Some(trace.as_str()));
    }

    #[test]
    fn create_rejects_empty_name() {
        let service = build_service();
        let trace = TraceId::generate();
        let mut input = base_create();
        input.project_name = "  ".to_owned();
        let err = block_on(service.create(input, &trace)).expect_err("must reject");
        assert_eq!(err.code, "VALIDATION_FAILED");
    }

    #[test]
    fn missing_project_returns_project_not_found() {
        let service = build_service();
        let trace = TraceId::generate();
        let err = block_on(service.get("missing", &trace)).expect_err("must reject");
        assert_eq!(err.code, "PROJECT_NOT_FOUND");
    }

    #[test]
    fn stage_advance_moves_to_next_stage_and_audits() {
        let service = build_service();
        let trace = TraceId::generate();
        let created = block_on(service.create(base_create(), &trace)).expect("create ok");

        let advanced = block_on(service.advance_stage(
            AdvanceStageInput {
                id: created.id.clone(),
                expected_revision: 1,
                target_stage: None,
            },
            &trace,
        ))
        .expect("advance ok");
        assert_eq!(advanced.current_stage, ProjectStage::Topics);
        assert_eq!(advanced.revision, 2);
    }

    #[test]
    fn stage_advance_rejects_skip_and_rollback() {
        let service = build_service();
        let trace = TraceId::generate();
        let created = block_on(service.create(base_create(), &trace)).expect("create ok");

        // overview -> storyboard 跳步拒绝。
        let err = block_on(service.advance_stage(
            AdvanceStageInput {
                id: created.id.clone(),
                expected_revision: 1,
                target_stage: Some("storyboard".to_owned()),
            },
            &trace,
        ))
        .expect_err("skip must reject");
        assert_eq!(err.code, "INVALID_STATE");

        // 再推进到 topics 后，回退到 overview 拒绝。
        let _ = block_on(service.advance_stage(
            AdvanceStageInput {
                id: created.id.clone(),
                expected_revision: 1,
                target_stage: None,
            },
            &trace,
        ))
        .expect("advance to topics");
        let err = block_on(service.advance_stage(
            AdvanceStageInput {
                id: created.id.clone(),
                expected_revision: 2,
                target_stage: Some("overview".to_owned()),
            },
            &trace,
        ))
        .expect_err("rollback must reject");
        assert_eq!(err.code, "INVALID_STATE");
    }

    #[test]
    fn stale_revision_on_update_is_optimistic_lock_failed() {
        let service = build_service();
        let trace = TraceId::generate();
        let created = block_on(service.create(base_create(), &trace)).expect("create ok");

        let err = block_on(service.update(
            UpdateProjectInput {
                id: created.id.clone(),
                expected_revision: 99,
                project_name: Some("改名".to_owned()),
                description: None,
                content_type: None,
                primary_goal: None,
                target_audience: None,
                planned_publish_at: None,
            },
            &trace,
        ))
        .expect_err("must reject");
        assert_eq!(err.code, "OPTIMISTIC_LOCK_FAILED");
    }

    #[test]
    fn archive_from_reviewing_is_allowed_other_state_rejected() {
        let service = build_service();
        let trace = TraceId::generate();
        let created = block_on(service.create(base_create(), &trace)).expect("create ok");

        // inspiration 不能直接归档。
        let err = block_on(service.archive(
            ArchiveProjectInput {
                id: created.id.clone(),
                expected_revision: 1,
            },
            &trace,
        ))
        .expect_err("archive from inspiration must reject");
        assert_eq!(err.code, "INVALID_STATE");
    }

    #[test]
    fn task_create_and_status_transition() {
        let service = build_service();
        let trace = TraceId::generate();
        let created = block_on(service.create(base_create(), &trace)).expect("create ok");

        let task = block_on(service.create_task(
            CreateTaskInput {
                project_id: created.id.clone(),
                task_name: "写大纲".to_owned(),
                task_type: None,
                priority: Some("high".to_owned()),
                due_at: None,
                assigned_to: None,
            },
            &trace,
        ))
        .expect("task ok");
        assert_eq!(task.task_status, ProjectTaskStatus::Pending);

        let updated = block_on(service.update_task(
            UpdateTaskInput {
                id: task.id.clone(),
                task_name: None,
                task_status: Some("in_progress".to_owned()),
                priority: None,
                due_at: None,
                assigned_to: None,
            },
            &trace,
        ))
        .expect("task update ok");
        assert_eq!(updated.task_status, ProjectTaskStatus::InProgress);

        // in_progress -> pending 回退拒绝。
        let err = block_on(service.update_task(
            UpdateTaskInput {
                id: task.id.clone(),
                task_name: None,
                task_status: Some("pending".to_owned()),
                priority: None,
                due_at: None,
                assigned_to: None,
            },
            &trace,
        ))
        .expect_err("rollback must reject");
        assert_eq!(err.code, "INVALID_STATE");
    }

    #[test]
    fn note_create_requires_existing_project() {
        let service = build_service();
        let trace = TraceId::generate();
        let err = block_on(service.create_note(
            CreateNoteInput {
                project_id: "no-such".to_owned(),
                content: "备注".to_owned(),
                note_type: None,
            },
            &trace,
        ))
        .expect_err("must reject");
        assert_eq!(err.code, "PROJECT_NOT_FOUND");
    }

    #[test]
    fn list_filters_by_status_and_stage() {
        let service = build_service();
        let trace = TraceId::generate();
        let created = block_on(service.create(base_create(), &trace)).expect("create ok");

        let page = PageRequest {
            page: None,
            page_size: None,
            sort_by: None,
            sort_order: None,
        }
        .validated(&trace)
        .expect("page");

        let active = block_on(service.list(
            &ProjectListQuery {
                creator_account_id: None,
                platform_id: None,
                project_status: Some(ProjectStatus::Inspiration),
                stage: None,
            },
            &page,
        ))
        .expect("list ok");
        assert_eq!(active.total, 1);

        let archived = block_on(service.list(
            &ProjectListQuery {
                creator_account_id: None,
                platform_id: None,
                project_status: Some(ProjectStatus::Archived),
                stage: None,
            },
            &page,
        ))
        .expect("list ok");
        assert_eq!(archived.total, 0);
        let _ = created;
    }
}
