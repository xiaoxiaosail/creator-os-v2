//! 内容项目域仓储的 SQLite 适配器（实现 `domain::project` 端口）。
//!
//! SQL 只出现在本模块（docs/06 §5.3）；唯一约束 / 外键 / 乐观锁由数据库保证，
//! 适配器把底层约束错误映射为 shared 冻结错误码，对外信封不携带 SQL / 路径 / 凭据片段。

use sqlx::sqlite::SqliteRow;
use sqlx::{AssertSqlSafe, Row, SqlitePool};

use domain::project::{
    ContentProject, ProjectListQuery, ProjectNote, ProjectNoteRepository, ProjectRelation,
    ProjectRelationRepository, ProjectRepository, ProjectStage, ProjectStatus, ProjectTag,
    ProjectTask, ProjectTaskRepository, ProjectTaskStatus,
};
use shared::error::{AppError, ErrorCode};
use shared::pagination::{PageResult, ValidatedPage};
use shared::trace::TraceId;

use crate::account::map_sqlx;

const PROJECT_COLUMNS: &str = "
    id, project_code, project_name, creator_account_id, platform_id, description,
    content_type, primary_goal, target_audience, project_status, current_stage,
    planned_publish_at, actual_publish_at, created_by, revision, created_at, updated_at,
    archived_at, deleted_at
";

/// 内容项目 SQLite 仓储。
pub struct SqliteProjectRepository {
    pool: SqlitePool,
}

impl SqliteProjectRepository {
    /// 以连接池构造仓储。
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

impl ProjectRepository for SqliteProjectRepository {
    async fn create(&self, project: &ContentProject) -> Result<(), AppError> {
        sqlx::query(
            "INSERT INTO content_projects
                (id, project_code, project_name, creator_account_id, platform_id, description,
                 content_type, primary_goal, target_audience, project_status, current_stage,
                 planned_publish_at, actual_publish_at, created_by, revision, created_at,
                 updated_at, archived_at, deleted_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&project.id)
        .bind(&project.project_code)
        .bind(&project.project_name)
        .bind(&project.creator_account_id)
        .bind(&project.platform_id)
        .bind(&project.description)
        .bind(&project.content_type)
        .bind(&project.primary_goal)
        .bind(&project.target_audience)
        .bind(project.project_status.as_str())
        .bind(project.current_stage.as_str())
        .bind(&project.planned_publish_at)
        .bind(&project.actual_publish_at)
        .bind(&project.created_by)
        .bind(project.revision)
        .bind(&project.created_at)
        .bind(&project.updated_at)
        .bind(&project.archived_at)
        .bind(&project.deleted_at)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx)?;

        Ok(())
    }

    async fn update(
        &self,
        project: &ContentProject,
        expected_revision: i64,
    ) -> Result<u64, AppError> {
        let result = sqlx::query(
            "UPDATE content_projects SET
                project_name = ?, description = ?, content_type = ?, primary_goal = ?,
                target_audience = ?, planned_publish_at = ?, revision = ?, updated_at = ?
             WHERE id = ? AND revision = ?",
        )
        .bind(&project.project_name)
        .bind(&project.description)
        .bind(&project.content_type)
        .bind(&project.primary_goal)
        .bind(&project.target_audience)
        .bind(&project.planned_publish_at)
        .bind(project.revision)
        .bind(&project.updated_at)
        .bind(&project.id)
        .bind(expected_revision)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx)?;

        Ok(result.rows_affected())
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
        let result = sqlx::query(
            "UPDATE content_projects
             SET project_status = ?, current_stage = ?, actual_publish_at = ?,
                 revision = revision + 1, updated_at = ?
             WHERE id = ? AND revision = ?",
        )
        .bind(status.as_str())
        .bind(stage.as_str())
        .bind(actual_publish_at)
        .bind(now)
        .bind(id)
        .bind(expected_revision)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx)?;

        Ok(result.rows_affected())
    }

    async fn archive(
        &self,
        id: &str,
        expected_revision: i64,
        archived_at: &str,
    ) -> Result<u64, AppError> {
        let result = sqlx::query(
            "UPDATE content_projects
             SET project_status = 'archived', revision = revision + 1,
                 updated_at = ?, archived_at = ?, deleted_at = ?
             WHERE id = ? AND revision = ?",
        )
        .bind(archived_at)
        .bind(archived_at)
        .bind(archived_at)
        .bind(id)
        .bind(expected_revision)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx)?;

        Ok(result.rows_affected())
    }

    async fn find_by_id(&self, id: &str) -> Result<Option<ContentProject>, AppError> {
        let sql = format!("SELECT {PROJECT_COLUMNS} FROM content_projects WHERE id = ?");
        let row = sqlx::query(AssertSqlSafe(sql))
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(map_sqlx)?;

        row.map(|r| row_to_project(&r)).transpose()
    }

    async fn list(
        &self,
        query: &ProjectListQuery,
        page: &ValidatedPage,
    ) -> Result<PageResult<ContentProject>, AppError> {
        let mut clauses: Vec<&str> = Vec::new();
        clauses.push("deleted_at IS NULL");
        if query.creator_account_id.is_some() {
            clauses.push("creator_account_id = ?");
        }
        if query.platform_id.is_some() {
            clauses.push("platform_id = ?");
        }
        if query.project_status.is_some() {
            clauses.push("project_status = ?");
        }
        if query.stage.is_some() {
            clauses.push("current_stage = ?");
        }
        let where_sql = format!("WHERE {}", clauses.join(" AND "));

        let count_sql = format!("SELECT COUNT(*) FROM content_projects {where_sql}");
        let mut count_q = sqlx::query(AssertSqlSafe(count_sql));
        if let Some(account_id) = &query.creator_account_id {
            count_q = count_q.bind(account_id);
        }
        if let Some(platform_id) = &query.platform_id {
            count_q = count_q.bind(platform_id);
        }
        if let Some(status) = query.project_status {
            count_q = count_q.bind(status.as_str());
        }
        if let Some(stage) = query.stage {
            count_q = count_q.bind(stage.as_str());
        }
        let count_row = count_q.fetch_one(&self.pool).await.map_err(map_sqlx)?;
        let total: i64 = count_row.try_get(0).map_err(map_sqlx)?;

        let offset = (page.page - 1) * page.page_size;
        let list_sql = format!(
            "SELECT {PROJECT_COLUMNS} FROM content_projects {where_sql}
             ORDER BY created_at DESC, id ASC LIMIT ? OFFSET ?"
        );
        let mut list_q = sqlx::query(AssertSqlSafe(list_sql));
        if let Some(account_id) = &query.creator_account_id {
            list_q = list_q.bind(account_id);
        }
        if let Some(platform_id) = &query.platform_id {
            list_q = list_q.bind(platform_id);
        }
        if let Some(status) = query.project_status {
            list_q = list_q.bind(status.as_str());
        }
        if let Some(stage) = query.stage {
            list_q = list_q.bind(stage.as_str());
        }
        let rows = list_q
            .bind(i64::from(page.page_size))
            .bind(i64::from(offset))
            .fetch_all(&self.pool)
            .await
            .map_err(map_sqlx)?;

        let items: Vec<ContentProject> =
            rows.iter().map(row_to_project).collect::<Result<_, _>>()?;

        Ok(PageResult {
            items,
            total: u32::try_from(total).unwrap_or(u32::MAX),
            page: page.page,
            page_size: page.page_size,
        })
    }
}

/// 项目任务 SQLite 仓储。
pub struct SqliteProjectTaskRepository {
    pool: SqlitePool,
}

impl SqliteProjectTaskRepository {
    /// 以连接池构造仓储。
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

impl ProjectTaskRepository for SqliteProjectTaskRepository {
    async fn create(&self, task: &ProjectTask) -> Result<(), AppError> {
        sqlx::query(
            "INSERT INTO project_tasks
                (id, project_id, task_name, task_type, task_status, priority, due_at,
                 assigned_to, created_at, updated_at, deleted_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&task.id)
        .bind(&task.project_id)
        .bind(&task.task_name)
        .bind(&task.task_type)
        .bind(task.task_status.as_str())
        .bind(&task.priority)
        .bind(&task.due_at)
        .bind(&task.assigned_to)
        .bind(&task.created_at)
        .bind(&task.updated_at)
        .bind(&task.deleted_at)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx)?;

        Ok(())
    }

    async fn update(&self, task: &ProjectTask) -> Result<u64, AppError> {
        let result = sqlx::query(
            "UPDATE project_tasks SET
                task_name = ?, task_status = ?, priority = ?, due_at = ?, assigned_to = ?,
                updated_at = ?
             WHERE id = ? AND deleted_at IS NULL",
        )
        .bind(&task.task_name)
        .bind(task.task_status.as_str())
        .bind(&task.priority)
        .bind(&task.due_at)
        .bind(&task.assigned_to)
        .bind(&task.updated_at)
        .bind(&task.id)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx)?;

        Ok(result.rows_affected())
    }

    async fn find_by_id(&self, id: &str) -> Result<Option<ProjectTask>, AppError> {
        let row = sqlx::query(
            "SELECT id, project_id, task_name, task_type, task_status, priority, due_at,
                    assigned_to, created_at, updated_at, deleted_at
             FROM project_tasks WHERE id = ?",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(map_sqlx)?;

        row.map(|r| row_to_task(&r)).transpose()
    }

    async fn list_by_project(&self, project_id: &str) -> Result<Vec<ProjectTask>, AppError> {
        let rows = sqlx::query(
            "SELECT id, project_id, task_name, task_type, task_status, priority, due_at,
                    assigned_to, created_at, updated_at, deleted_at
             FROM project_tasks
             WHERE project_id = ? AND deleted_at IS NULL
             ORDER BY created_at ASC, id ASC",
        )
        .bind(project_id)
        .fetch_all(&self.pool)
        .await
        .map_err(map_sqlx)?;

        rows.iter().map(row_to_task).collect()
    }
}

/// 项目备注 SQLite 仓储。
pub struct SqliteProjectNoteRepository {
    pool: SqlitePool,
}

impl SqliteProjectNoteRepository {
    /// 以连接池构造仓储。
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

impl ProjectNoteRepository for SqliteProjectNoteRepository {
    async fn create(&self, note: &ProjectNote) -> Result<(), AppError> {
        sqlx::query(
            "INSERT INTO project_notes
                (id, project_id, content, note_type, created_by, created_at, deleted_at)
             VALUES (?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&note.id)
        .bind(&note.project_id)
        .bind(&note.content)
        .bind(&note.note_type)
        .bind(&note.created_by)
        .bind(&note.created_at)
        .bind(&note.deleted_at)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx)?;

        Ok(())
    }

    async fn list_by_project(&self, project_id: &str) -> Result<Vec<ProjectNote>, AppError> {
        let rows = sqlx::query(
            "SELECT id, project_id, content, note_type, created_by, created_at, deleted_at
             FROM project_notes
             WHERE project_id = ? AND deleted_at IS NULL
             ORDER BY created_at ASC, id ASC",
        )
        .bind(project_id)
        .fetch_all(&self.pool)
        .await
        .map_err(map_sqlx)?;

        rows.iter().map(row_to_note).collect()
    }
}

/// 项目标签 / 关联 SQLite 仓储。
pub struct SqliteProjectRelationRepository {
    pool: SqlitePool,
}

impl SqliteProjectRelationRepository {
    /// 以连接池构造仓储。
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

impl ProjectRelationRepository for SqliteProjectRelationRepository {
    async fn add_tag(&self, tag: &ProjectTag) -> Result<(), AppError> {
        sqlx::query("INSERT INTO project_tags (id, project_id, tag_id) VALUES (?, ?, ?)")
            .bind(&tag.id)
            .bind(&tag.project_id)
            .bind(&tag.tag_id)
            .execute(&self.pool)
            .await
            .map_err(map_sqlx)?;

        Ok(())
    }

    async fn list_tags(&self, project_id: &str) -> Result<Vec<ProjectTag>, AppError> {
        let rows =
            sqlx::query("SELECT id, project_id, tag_id FROM project_tags WHERE project_id = ?")
                .bind(project_id)
                .fetch_all(&self.pool)
                .await
                .map_err(map_sqlx)?;

        rows.iter()
            .map(|row| {
                Ok(ProjectTag {
                    id: row.try_get("id").map_err(map_sqlx)?,
                    project_id: row.try_get("project_id").map_err(map_sqlx)?,
                    tag_id: row.try_get("tag_id").map_err(map_sqlx)?,
                })
            })
            .collect()
    }

    async fn add_relation(&self, relation: &ProjectRelation) -> Result<(), AppError> {
        sqlx::query(
            "INSERT INTO project_relations
                (id, source_project_id, target_project_id, relation_type)
             VALUES (?, ?, ?, ?)",
        )
        .bind(&relation.id)
        .bind(&relation.source_project_id)
        .bind(&relation.target_project_id)
        .bind(&relation.relation_type)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx)?;

        Ok(())
    }

    async fn list_relations(&self, project_id: &str) -> Result<Vec<ProjectRelation>, AppError> {
        let rows = sqlx::query(
            "SELECT id, source_project_id, target_project_id, relation_type
             FROM project_relations
             WHERE source_project_id = ? OR target_project_id = ?
             ORDER BY id ASC",
        )
        .bind(project_id)
        .bind(project_id)
        .fetch_all(&self.pool)
        .await
        .map_err(map_sqlx)?;

        rows.iter()
            .map(|row| {
                Ok(ProjectRelation {
                    id: row.try_get("id").map_err(map_sqlx)?,
                    source_project_id: row.try_get("source_project_id").map_err(map_sqlx)?,
                    target_project_id: row.try_get("target_project_id").map_err(map_sqlx)?,
                    relation_type: row.try_get("relation_type").map_err(map_sqlx)?,
                })
            })
            .collect()
    }
}

fn row_to_project(row: &SqliteRow) -> Result<ContentProject, AppError> {
    let status_text: String = row.try_get("project_status").map_err(map_sqlx)?;
    let status = ProjectStatus::from_code(&status_text)
        .ok_or_else(|| AppError::from_code(ErrorCode::DB_CORRUPT, TraceId::generate()))?;
    let stage_text: String = row.try_get("current_stage").map_err(map_sqlx)?;
    let stage = ProjectStage::from_code(&stage_text)
        .ok_or_else(|| AppError::from_code(ErrorCode::DB_CORRUPT, TraceId::generate()))?;

    Ok(ContentProject {
        id: row.try_get("id").map_err(map_sqlx)?,
        project_code: row.try_get("project_code").map_err(map_sqlx)?,
        project_name: row.try_get("project_name").map_err(map_sqlx)?,
        creator_account_id: row.try_get("creator_account_id").map_err(map_sqlx)?,
        platform_id: row.try_get("platform_id").map_err(map_sqlx)?,
        description: row.try_get("description").map_err(map_sqlx)?,
        content_type: row.try_get("content_type").map_err(map_sqlx)?,
        primary_goal: row.try_get("primary_goal").map_err(map_sqlx)?,
        target_audience: row.try_get("target_audience").map_err(map_sqlx)?,
        project_status: status,
        current_stage: stage,
        planned_publish_at: row.try_get("planned_publish_at").map_err(map_sqlx)?,
        actual_publish_at: row.try_get("actual_publish_at").map_err(map_sqlx)?,
        created_by: row.try_get("created_by").map_err(map_sqlx)?,
        revision: row.try_get("revision").map_err(map_sqlx)?,
        created_at: row.try_get("created_at").map_err(map_sqlx)?,
        updated_at: row.try_get("updated_at").map_err(map_sqlx)?,
        archived_at: row.try_get("archived_at").map_err(map_sqlx)?,
        deleted_at: row.try_get("deleted_at").map_err(map_sqlx)?,
    })
}

fn row_to_task(row: &SqliteRow) -> Result<ProjectTask, AppError> {
    let status_text: String = row.try_get("task_status").map_err(map_sqlx)?;
    let status = ProjectTaskStatus::from_code(&status_text)
        .ok_or_else(|| AppError::from_code(ErrorCode::DB_CORRUPT, TraceId::generate()))?;
    Ok(ProjectTask {
        id: row.try_get("id").map_err(map_sqlx)?,
        project_id: row.try_get("project_id").map_err(map_sqlx)?,
        task_name: row.try_get("task_name").map_err(map_sqlx)?,
        task_type: row.try_get("task_type").map_err(map_sqlx)?,
        task_status: status,
        priority: row.try_get("priority").map_err(map_sqlx)?,
        due_at: row.try_get("due_at").map_err(map_sqlx)?,
        assigned_to: row.try_get("assigned_to").map_err(map_sqlx)?,
        created_at: row.try_get("created_at").map_err(map_sqlx)?,
        updated_at: row.try_get("updated_at").map_err(map_sqlx)?,
        deleted_at: row.try_get("deleted_at").map_err(map_sqlx)?,
    })
}

fn row_to_note(row: &SqliteRow) -> Result<ProjectNote, AppError> {
    Ok(ProjectNote {
        id: row.try_get("id").map_err(map_sqlx)?,
        project_id: row.try_get("project_id").map_err(map_sqlx)?,
        content: row.try_get("content").map_err(map_sqlx)?,
        note_type: row.try_get("note_type").map_err(map_sqlx)?,
        created_by: row.try_get("created_by").map_err(map_sqlx)?,
        created_at: row.try_get("created_at").map_err(map_sqlx)?,
        deleted_at: row.try_get("deleted_at").map_err(map_sqlx)?,
    })
}
