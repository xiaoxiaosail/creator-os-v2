//! 选题 / 灵感域仓储的 SQLite 适配器（实现 `domain::topic` 端口）。
//!
//! SQL 只出现在本模块（docs/06 §5.3）；唯一约束 / 外键 / 乐观锁由数据库保证，
//! 适配器把底层约束错误映射为 shared 冻结错误码，对外信封不携带 SQL / 路径 / 凭据片段。

use sqlx::sqlite::SqliteRow;
use sqlx::{AssertSqlSafe, Row, SqlitePool};

use domain::topic::{
    Inspiration, InspirationListQuery, InspirationRepository, InspirationTopicLink, Topic,
    TopicEvaluation, TopicListQuery, TopicProjectLink, TopicRepository, TopicSource, TopicStatus,
};
use shared::error::{AppError, ErrorCode};
use shared::pagination::{PageResult, ValidatedPage};
use shared::trace::TraceId;

use crate::account::map_sqlx;

const INSPIRATION_COLUMNS: &str =
    "id, title, content, source_type, source_url, captured_at, revision, created_at, archived_at, deleted_at";

const TOPIC_COLUMNS: &str = "
    id, title, core_angle, target_audience, audience_need, content_value, differentiation,
    content_type, marketing_goal, priority, topic_status, revision, created_at, updated_at,
    archived_at, deleted_at
";

/// 灵感 SQLite 仓储。
#[derive(Clone)]
pub struct SqliteInspirationRepository {
    pool: SqlitePool,
}

impl SqliteInspirationRepository {
    /// 以连接池构造仓储。
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

impl InspirationRepository for SqliteInspirationRepository {
    async fn create(&self, inspiration: &Inspiration) -> Result<(), AppError> {
        sqlx::query(
            "INSERT INTO inspirations
                (id, title, content, source_type, source_url, captured_at, revision,
                 created_at, archived_at, deleted_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&inspiration.id)
        .bind(&inspiration.title)
        .bind(&inspiration.content)
        .bind(&inspiration.source_type)
        .bind(&inspiration.source_url)
        .bind(&inspiration.captured_at)
        .bind(inspiration.revision)
        .bind(&inspiration.created_at)
        .bind(&inspiration.archived_at)
        .bind(&inspiration.deleted_at)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx)?;

        Ok(())
    }

    async fn find_by_id(&self, id: &str) -> Result<Option<Inspiration>, AppError> {
        let sql = format!("SELECT {INSPIRATION_COLUMNS} FROM inspirations WHERE id = ?");
        let row = sqlx::query(AssertSqlSafe(sql))
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(map_sqlx)?;

        row.map(|r| row_to_inspiration(&r)).transpose()
    }

    async fn list(
        &self,
        query: &InspirationListQuery,
        page: &ValidatedPage,
    ) -> Result<PageResult<Inspiration>, AppError> {
        let mut clauses: Vec<&str> = Vec::new();
        clauses.push("deleted_at IS NULL");
        if query.source_type.is_some() {
            clauses.push("source_type = ?");
        }
        let where_sql = format!("WHERE {}", clauses.join(" AND "));

        let count_sql = format!("SELECT COUNT(*) FROM inspirations {where_sql}");
        let mut count_q = sqlx::query(AssertSqlSafe(count_sql));
        if let Some(source_type) = &query.source_type {
            count_q = count_q.bind(source_type);
        }
        let count_row = count_q.fetch_one(&self.pool).await.map_err(map_sqlx)?;
        let total: i64 = count_row.try_get(0).map_err(map_sqlx)?;

        let offset = (page.page - 1) * page.page_size;
        let list_sql = format!(
            "SELECT {INSPIRATION_COLUMNS} FROM inspirations {where_sql}
             ORDER BY created_at DESC, id ASC LIMIT ? OFFSET ?"
        );
        let mut list_q = sqlx::query(AssertSqlSafe(list_sql));
        if let Some(source_type) = &query.source_type {
            list_q = list_q.bind(source_type);
        }
        let rows = list_q
            .bind(i64::from(page.page_size))
            .bind(i64::from(offset))
            .fetch_all(&self.pool)
            .await
            .map_err(map_sqlx)?;

        let items: Vec<Inspiration> = rows
            .iter()
            .map(row_to_inspiration)
            .collect::<Result<_, _>>()?;

        Ok(PageResult {
            items,
            total: u32::try_from(total).unwrap_or(u32::MAX),
            page: page.page,
            page_size: page.page_size,
        })
    }

    async fn update(
        &self,
        inspiration: &Inspiration,
        expected_revision: i64,
    ) -> Result<u64, AppError> {
        let result = sqlx::query(
            "UPDATE inspirations SET
                title = ?, content = ?, source_type = ?, source_url = ?, captured_at = ?,
                archived_at = ?, deleted_at = ?, revision = ?
             WHERE id = ? AND revision = ?",
        )
        .bind(&inspiration.title)
        .bind(&inspiration.content)
        .bind(&inspiration.source_type)
        .bind(&inspiration.source_url)
        .bind(&inspiration.captured_at)
        .bind(&inspiration.archived_at)
        .bind(&inspiration.deleted_at)
        .bind(inspiration.revision)
        .bind(&inspiration.id)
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
            "UPDATE inspirations
             SET archived_at = ?, deleted_at = ?, revision = revision + 1
             WHERE id = ? AND revision = ?",
        )
        .bind(archived_at)
        .bind(archived_at)
        .bind(id)
        .bind(expected_revision)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx)?;

        Ok(result.rows_affected())
    }
}

/// 选题 SQLite 仓储。
#[derive(Clone)]
pub struct SqliteTopicRepository {
    pool: SqlitePool,
}

impl SqliteTopicRepository {
    /// 以连接池构造仓储。
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

impl TopicRepository for SqliteTopicRepository {
    async fn create(&self, topic: &Topic) -> Result<(), AppError> {
        sqlx::query(
            "INSERT INTO topics
                (id, title, core_angle, target_audience, audience_need, content_value,
                 differentiation, content_type, marketing_goal, priority, topic_status,
                 revision, created_at, updated_at, archived_at, deleted_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&topic.id)
        .bind(&topic.title)
        .bind(&topic.core_angle)
        .bind(&topic.target_audience)
        .bind(&topic.audience_need)
        .bind(&topic.content_value)
        .bind(&topic.differentiation)
        .bind(&topic.content_type)
        .bind(&topic.marketing_goal)
        .bind(&topic.priority)
        .bind(topic.topic_status.as_str())
        .bind(topic.revision)
        .bind(&topic.created_at)
        .bind(&topic.updated_at)
        .bind(&topic.archived_at)
        .bind(&topic.deleted_at)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx)?;

        Ok(())
    }

    async fn find_by_id(&self, id: &str) -> Result<Option<Topic>, AppError> {
        let sql = format!("SELECT {TOPIC_COLUMNS} FROM topics WHERE id = ?");
        let row = sqlx::query(AssertSqlSafe(sql))
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(map_sqlx)?;

        row.map(|r| row_to_topic(&r)).transpose()
    }

    async fn list(
        &self,
        query: &TopicListQuery,
        page: &ValidatedPage,
    ) -> Result<PageResult<Topic>, AppError> {
        let mut clauses: Vec<&str> = Vec::new();
        clauses.push("deleted_at IS NULL");
        if query.topic_status.is_some() {
            clauses.push("topic_status = ?");
        }
        if query.priority.is_some() {
            clauses.push("priority = ?");
        }
        if query.content_type.is_some() {
            clauses.push("content_type = ?");
        }
        if query.project_id.is_some() {
            clauses.push(
                "EXISTS (SELECT 1 FROM topic_projects tp WHERE tp.topic_id = topics.id AND tp.project_id = ?)",
            );
        }
        let where_sql = format!("WHERE {}", clauses.join(" AND "));

        let count_sql = format!("SELECT COUNT(*) FROM topics {where_sql}");
        let mut count_q = sqlx::query(AssertSqlSafe(count_sql));
        if let Some(status) = query.topic_status {
            count_q = count_q.bind(status.as_str());
        }
        if let Some(priority) = &query.priority {
            count_q = count_q.bind(priority);
        }
        if let Some(content_type) = &query.content_type {
            count_q = count_q.bind(content_type);
        }
        if let Some(project_id) = &query.project_id {
            count_q = count_q.bind(project_id);
        }
        let count_row = count_q.fetch_one(&self.pool).await.map_err(map_sqlx)?;
        let total: i64 = count_row.try_get(0).map_err(map_sqlx)?;

        let offset = (page.page - 1) * page.page_size;
        let list_sql = format!(
            "SELECT {TOPIC_COLUMNS} FROM topics {where_sql}
             ORDER BY updated_at DESC, id ASC LIMIT ? OFFSET ?"
        );
        let mut list_q = sqlx::query(AssertSqlSafe(list_sql));
        if let Some(status) = query.topic_status {
            list_q = list_q.bind(status.as_str());
        }
        if let Some(priority) = &query.priority {
            list_q = list_q.bind(priority);
        }
        if let Some(content_type) = &query.content_type {
            list_q = list_q.bind(content_type);
        }
        if let Some(project_id) = &query.project_id {
            list_q = list_q.bind(project_id);
        }
        let rows = list_q
            .bind(i64::from(page.page_size))
            .bind(i64::from(offset))
            .fetch_all(&self.pool)
            .await
            .map_err(map_sqlx)?;

        let items: Vec<Topic> = rows.iter().map(row_to_topic).collect::<Result<_, _>>()?;

        Ok(PageResult {
            items,
            total: u32::try_from(total).unwrap_or(u32::MAX),
            page: page.page,
            page_size: page.page_size,
        })
    }

    async fn update(&self, topic: &Topic, expected_revision: i64) -> Result<u64, AppError> {
        let result = sqlx::query(
            "UPDATE topics SET
                title = ?, core_angle = ?, target_audience = ?, audience_need = ?,
                content_value = ?, differentiation = ?, content_type = ?, marketing_goal = ?,
                priority = ?, topic_status = ?, archived_at = ?, deleted_at = ?, revision = ?
             WHERE id = ? AND revision = ?",
        )
        .bind(&topic.title)
        .bind(&topic.core_angle)
        .bind(&topic.target_audience)
        .bind(&topic.audience_need)
        .bind(&topic.content_value)
        .bind(&topic.differentiation)
        .bind(&topic.content_type)
        .bind(&topic.marketing_goal)
        .bind(&topic.priority)
        .bind(topic.topic_status.as_str())
        .bind(&topic.archived_at)
        .bind(&topic.deleted_at)
        .bind(topic.revision)
        .bind(&topic.id)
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
            "UPDATE topics
             SET archived_at = ?, deleted_at = ?, revision = revision + 1
             WHERE id = ? AND revision = ?",
        )
        .bind(archived_at)
        .bind(archived_at)
        .bind(id)
        .bind(expected_revision)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx)?;

        Ok(result.rows_affected())
    }

    async fn list_sources(&self, topic_id: &str) -> Result<Vec<TopicSource>, AppError> {
        let rows = sqlx::query(
            "SELECT id, topic_id, source_type, source_reference, description
             FROM topic_sources WHERE topic_id = ?",
        )
        .bind(topic_id)
        .fetch_all(&self.pool)
        .await
        .map_err(map_sqlx)?;

        rows.iter().map(row_to_source).collect::<Result<_, _>>()
    }

    async fn add_source(&self, source: &TopicSource) -> Result<(), AppError> {
        sqlx::query(
            "INSERT INTO topic_sources (id, topic_id, source_type, source_reference, description)
             VALUES (?, ?, ?, ?, ?)",
        )
        .bind(&source.id)
        .bind(&source.topic_id)
        .bind(&source.source_type)
        .bind(&source.source_reference)
        .bind(&source.description)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx)?;

        Ok(())
    }

    async fn list_project_links(&self, topic_id: &str) -> Result<Vec<TopicProjectLink>, AppError> {
        let rows = sqlx::query(
            "SELECT id, topic_id, project_id, relation_type
             FROM topic_projects WHERE topic_id = ?",
        )
        .bind(topic_id)
        .fetch_all(&self.pool)
        .await
        .map_err(map_sqlx)?;

        rows.iter()
            .map(row_to_project_link)
            .collect::<Result<_, _>>()
    }

    async fn add_project_link(&self, link: &TopicProjectLink) -> Result<(), AppError> {
        sqlx::query(
            "INSERT INTO topic_projects (id, topic_id, project_id, relation_type)
             VALUES (?, ?, ?, ?)",
        )
        .bind(&link.id)
        .bind(&link.topic_id)
        .bind(&link.project_id)
        .bind(&link.relation_type)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx)?;

        Ok(())
    }

    async fn remove_project_link(&self, topic_id: &str, project_id: &str) -> Result<u64, AppError> {
        let result =
            sqlx::query("DELETE FROM topic_projects WHERE topic_id = ? AND project_id = ?")
                .bind(topic_id)
                .bind(project_id)
                .execute(&self.pool)
                .await
                .map_err(map_sqlx)?;

        Ok(result.rows_affected())
    }

    async fn list_evaluations(&self, topic_id: &str) -> Result<Vec<TopicEvaluation>, AppError> {
        let rows = sqlx::query(
            "SELECT id, topic_id, scoring_run_id, evaluation_status, created_at
             FROM topic_evaluations WHERE topic_id = ?",
        )
        .bind(topic_id)
        .fetch_all(&self.pool)
        .await
        .map_err(map_sqlx)?;

        rows.iter().map(row_to_evaluation).collect::<Result<_, _>>()
    }

    async fn add_evaluation(&self, evaluation: &TopicEvaluation) -> Result<(), AppError> {
        sqlx::query(
            "INSERT INTO topic_evaluations
                (id, topic_id, scoring_run_id, evaluation_status, created_at)
             VALUES (?, ?, ?, ?, ?)",
        )
        .bind(&evaluation.id)
        .bind(&evaluation.topic_id)
        .bind(&evaluation.scoring_run_id)
        .bind(&evaluation.evaluation_status)
        .bind(&evaluation.created_at)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx)?;

        Ok(())
    }

    async fn list_inspiration_links(
        &self,
        topic_id: &str,
    ) -> Result<Vec<InspirationTopicLink>, AppError> {
        let rows = sqlx::query(
            "SELECT id, inspiration_id, topic_id, relation_type, created_at
             FROM inspiration_topic_links WHERE topic_id = ?",
        )
        .bind(topic_id)
        .fetch_all(&self.pool)
        .await
        .map_err(map_sqlx)?;

        rows.iter()
            .map(row_to_inspiration_link)
            .collect::<Result<_, _>>()
    }

    async fn add_inspiration_link(&self, link: &InspirationTopicLink) -> Result<(), AppError> {
        sqlx::query(
            "INSERT INTO inspiration_topic_links
                (id, inspiration_id, topic_id, relation_type, created_at)
             VALUES (?, ?, ?, ?, ?)",
        )
        .bind(&link.id)
        .bind(&link.inspiration_id)
        .bind(&link.topic_id)
        .bind(&link.relation_type)
        .bind(&link.created_at)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx)?;

        Ok(())
    }
}

// ---------------------------------------------------------------------------
// 行映射
// ---------------------------------------------------------------------------

fn row_to_inspiration(row: &SqliteRow) -> Result<Inspiration, AppError> {
    Ok(Inspiration {
        id: row.try_get("id").map_err(map_sqlx)?,
        title: row.try_get("title").map_err(map_sqlx)?,
        content: row.try_get("content").map_err(map_sqlx)?,
        source_type: row.try_get("source_type").map_err(map_sqlx)?,
        source_url: row.try_get("source_url").map_err(map_sqlx)?,
        captured_at: row.try_get("captured_at").map_err(map_sqlx)?,
        revision: row.try_get("revision").map_err(map_sqlx)?,
        created_at: row.try_get("created_at").map_err(map_sqlx)?,
        archived_at: row.try_get("archived_at").map_err(map_sqlx)?,
        deleted_at: row.try_get("deleted_at").map_err(map_sqlx)?,
    })
}

fn row_to_topic(row: &SqliteRow) -> Result<Topic, AppError> {
    let status_code: String = row.try_get("topic_status").map_err(map_sqlx)?;
    let topic_status = TopicStatus::from_code(&status_code)
        .ok_or_else(|| AppError::from_code(ErrorCode::DB_CORRUPT, TraceId::generate()))?;

    Ok(Topic {
        id: row.try_get("id").map_err(map_sqlx)?,
        title: row.try_get("title").map_err(map_sqlx)?,
        core_angle: row.try_get("core_angle").map_err(map_sqlx)?,
        target_audience: row.try_get("target_audience").map_err(map_sqlx)?,
        audience_need: row.try_get("audience_need").map_err(map_sqlx)?,
        content_value: row.try_get("content_value").map_err(map_sqlx)?,
        differentiation: row.try_get("differentiation").map_err(map_sqlx)?,
        content_type: row.try_get("content_type").map_err(map_sqlx)?,
        marketing_goal: row.try_get("marketing_goal").map_err(map_sqlx)?,
        priority: row.try_get("priority").map_err(map_sqlx)?,
        topic_status,
        revision: row.try_get("revision").map_err(map_sqlx)?,
        created_at: row.try_get("created_at").map_err(map_sqlx)?,
        updated_at: row.try_get("updated_at").map_err(map_sqlx)?,
        archived_at: row.try_get("archived_at").map_err(map_sqlx)?,
        deleted_at: row.try_get("deleted_at").map_err(map_sqlx)?,
    })
}

fn row_to_source(row: &SqliteRow) -> Result<TopicSource, AppError> {
    Ok(TopicSource {
        id: row.try_get("id").map_err(map_sqlx)?,
        topic_id: row.try_get("topic_id").map_err(map_sqlx)?,
        source_type: row.try_get("source_type").map_err(map_sqlx)?,
        source_reference: row.try_get("source_reference").map_err(map_sqlx)?,
        description: row.try_get("description").map_err(map_sqlx)?,
    })
}

fn row_to_project_link(row: &SqliteRow) -> Result<TopicProjectLink, AppError> {
    Ok(TopicProjectLink {
        id: row.try_get("id").map_err(map_sqlx)?,
        topic_id: row.try_get("topic_id").map_err(map_sqlx)?,
        project_id: row.try_get("project_id").map_err(map_sqlx)?,
        relation_type: row.try_get("relation_type").map_err(map_sqlx)?,
    })
}

fn row_to_evaluation(row: &SqliteRow) -> Result<TopicEvaluation, AppError> {
    Ok(TopicEvaluation {
        id: row.try_get("id").map_err(map_sqlx)?,
        topic_id: row.try_get("topic_id").map_err(map_sqlx)?,
        scoring_run_id: row.try_get("scoring_run_id").map_err(map_sqlx)?,
        evaluation_status: row.try_get("evaluation_status").map_err(map_sqlx)?,
        created_at: row.try_get("created_at").map_err(map_sqlx)?,
    })
}

fn row_to_inspiration_link(row: &SqliteRow) -> Result<InspirationTopicLink, AppError> {
    Ok(InspirationTopicLink {
        id: row.try_get("id").map_err(map_sqlx)?,
        inspiration_id: row.try_get("inspiration_id").map_err(map_sqlx)?,
        topic_id: row.try_get("topic_id").map_err(map_sqlx)?,
        relation_type: row.try_get("relation_type").map_err(map_sqlx)?,
        created_at: row.try_get("created_at").map_err(map_sqlx)?,
    })
}
