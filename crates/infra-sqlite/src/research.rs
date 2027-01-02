//! 研究域仓储的 SQLite 适配器（实现 `domain::research` 端口）。
//!
//! SQL 只出现在本模块（docs/06 §5.3）；唯一约束 / 外键 / 乐观锁由数据库保证，
//! 适配器把底层约束错误映射为 shared 冻结错误码，对外信封不携带 SQL / 路径 / 凭据片段。

use sqlx::sqlite::SqliteRow;
use sqlx::{AssertSqlSafe, Row, SqlitePool};

use domain::research::{
    ClaimEvidenceLink, ClaimEvidenceLinkRepository, EvidenceGrade, ReportStatus, ResearchClaim,
    ResearchClaimRepository, ResearchEvidence, ResearchEvidenceListQuery,
    ResearchEvidenceRepository, ResearchReport, ResearchReportListQuery, ResearchReportRepository,
    ResearchReportVersion, ResearchSource, ResearchSourceListQuery, ResearchSourceRepository,
    ResearchTask, ResearchTaskListQuery, ResearchTaskRepository, ResearchTaskStatus, SupportType,
    TopicResearchLink, TopicResearchLinkRepository, VerificationStatus,
};
use shared::error::{AppError, ErrorCode};
use shared::pagination::{PageResult, ValidatedPage};
use shared::trace::TraceId;

use crate::account::map_sqlx;

const TASK_COLUMNS: &str = "
    id, project_id, title, research_question, objective, scope, task_status, revision,
    created_at, updated_at, archived_at, deleted_at
";

const SOURCE_COLUMNS: &str = "
    id, research_task_id, source_type, title, author, publisher, publication_date,
    source_url, doi, isbn, document_asset_id, source_status, created_at, updated_at
";

const CLAIM_COLUMNS: &str = "
    id, research_task_id, claim_text, confidence_level, verification_status, limitations,
    created_at, updated_at
";

const EVIDENCE_COLUMNS: &str = "
    id, research_source_id, evidence_grade, methodology, sample_description, applicable_scope,
    limitations, verification_status, created_at
";

const REPORT_COLUMNS: &str = "
    id, research_task_id, title, current_version_id, report_status, revision, created_at, updated_at
";

const VERSION_COLUMNS: &str = "
    id, report_id, version_number, content, restored_from_version_id, created_by, created_at
";

/// 研究任务 SQLite 仓储。
#[derive(Clone)]
pub struct SqliteResearchTaskRepository {
    pool: SqlitePool,
}

impl SqliteResearchTaskRepository {
    /// 以连接池构造仓储。
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

impl ResearchTaskRepository for SqliteResearchTaskRepository {
    async fn create(&self, task: &ResearchTask) -> Result<(), AppError> {
        sqlx::query(
            "INSERT INTO research_tasks
                (id, project_id, title, research_question, objective, scope, task_status,
                 revision, created_at, updated_at, archived_at, deleted_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&task.id)
        .bind(&task.project_id)
        .bind(&task.title)
        .bind(&task.research_question)
        .bind(&task.objective)
        .bind(&task.scope)
        .bind(task.task_status.as_str())
        .bind(task.revision)
        .bind(&task.created_at)
        .bind(&task.updated_at)
        .bind(&task.archived_at)
        .bind(&task.deleted_at)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx)?;

        Ok(())
    }

    async fn find_by_id(&self, id: &str) -> Result<Option<ResearchTask>, AppError> {
        let sql = format!("SELECT {TASK_COLUMNS} FROM research_tasks WHERE id = ?");
        let row = sqlx::query(AssertSqlSafe(sql))
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(map_sqlx)?;

        row.map(|r| row_to_task(&r)).transpose()
    }

    async fn list(
        &self,
        query: &ResearchTaskListQuery,
        page: &ValidatedPage,
    ) -> Result<PageResult<ResearchTask>, AppError> {
        let mut clauses: Vec<&str> = Vec::new();
        clauses.push("deleted_at IS NULL");
        if query.project_id.is_some() {
            clauses.push("project_id = ?");
        }
        if query.task_status.is_some() {
            clauses.push("task_status = ?");
        }
        let where_sql = format!("WHERE {}", clauses.join(" AND "));

        let count_sql = format!("SELECT COUNT(*) FROM research_tasks {where_sql}");
        let mut count_q = sqlx::query(AssertSqlSafe(count_sql));
        if let Some(project_id) = &query.project_id {
            count_q = count_q.bind(project_id);
        }
        if let Some(status) = query.task_status {
            count_q = count_q.bind(status.as_str());
        }
        let count_row = count_q.fetch_one(&self.pool).await.map_err(map_sqlx)?;
        let total: i64 = count_row.try_get(0).map_err(map_sqlx)?;

        let offset = (page.page - 1) * page.page_size;
        let list_sql = format!(
            "SELECT {TASK_COLUMNS} FROM research_tasks {where_sql}
             ORDER BY created_at DESC, id ASC LIMIT ? OFFSET ?"
        );
        let mut list_q = sqlx::query(AssertSqlSafe(list_sql));
        if let Some(project_id) = &query.project_id {
            list_q = list_q.bind(project_id);
        }
        if let Some(status) = query.task_status {
            list_q = list_q.bind(status.as_str());
        }
        let rows = list_q
            .bind(i64::from(page.page_size))
            .bind(i64::from(offset))
            .fetch_all(&self.pool)
            .await
            .map_err(map_sqlx)?;

        let items: Vec<ResearchTask> = rows.iter().map(row_to_task).collect::<Result<_, _>>()?;

        Ok(PageResult {
            items,
            total: u32::try_from(total).unwrap_or(u32::MAX),
            page: page.page,
            page_size: page.page_size,
        })
    }

    async fn update(&self, task: &ResearchTask, expected_revision: i64) -> Result<u64, AppError> {
        let result = sqlx::query(
            "UPDATE research_tasks SET
                title = ?, research_question = ?, objective = ?, scope = ?,
                archived_at = ?, deleted_at = ?, revision = ?, updated_at = ?
             WHERE id = ? AND revision = ?",
        )
        .bind(&task.title)
        .bind(&task.research_question)
        .bind(&task.objective)
        .bind(&task.scope)
        .bind(&task.archived_at)
        .bind(&task.deleted_at)
        .bind(task.revision)
        .bind(&task.updated_at)
        .bind(&task.id)
        .bind(expected_revision)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx)?;

        Ok(result.rows_affected())
    }
}

/// 研究资料 SQLite 仓储。
#[derive(Clone)]
pub struct SqliteResearchSourceRepository {
    pool: SqlitePool,
}

impl SqliteResearchSourceRepository {
    /// 以连接池构造仓储。
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

impl ResearchSourceRepository for SqliteResearchSourceRepository {
    async fn create(&self, source: &ResearchSource) -> Result<(), AppError> {
        sqlx::query(
            "INSERT INTO research_sources
                (id, research_task_id, source_type, title, author, publisher, publication_date,
                 source_url, doi, isbn, document_asset_id, source_status, created_at, updated_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&source.id)
        .bind(&source.research_task_id)
        .bind(&source.source_type)
        .bind(&source.title)
        .bind(&source.author)
        .bind(&source.publisher)
        .bind(&source.publication_date)
        .bind(&source.source_url)
        .bind(&source.doi)
        .bind(&source.isbn)
        .bind(&source.document_asset_id)
        .bind(&source.source_status)
        .bind(&source.created_at)
        .bind(&source.updated_at)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx)?;

        Ok(())
    }

    async fn find_by_id(&self, id: &str) -> Result<Option<ResearchSource>, AppError> {
        let sql = format!("SELECT {SOURCE_COLUMNS} FROM research_sources WHERE id = ?");
        let row = sqlx::query(AssertSqlSafe(sql))
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(map_sqlx)?;

        row.map(|r| row_to_source(&r)).transpose()
    }

    async fn list(
        &self,
        query: &ResearchSourceListQuery,
        page: &ValidatedPage,
    ) -> Result<PageResult<ResearchSource>, AppError> {
        let mut clauses: Vec<&str> = Vec::new();
        if query.research_task_id.is_some() {
            clauses.push("research_task_id = ?");
        }
        let where_sql = clauses
            .is_empty()
            .then(String::new)
            .unwrap_or_else(|| format!("WHERE {}", clauses.join(" AND ")));

        let count_sql = format!("SELECT COUNT(*) FROM research_sources {where_sql}");
        let mut count_q = sqlx::query(AssertSqlSafe(count_sql));
        if let Some(task_id) = &query.research_task_id {
            count_q = count_q.bind(task_id);
        }
        let count_row = count_q.fetch_one(&self.pool).await.map_err(map_sqlx)?;
        let total: i64 = count_row.try_get(0).map_err(map_sqlx)?;

        let offset = (page.page - 1) * page.page_size;
        let list_sql = format!(
            "SELECT {SOURCE_COLUMNS} FROM research_sources {where_sql}
             ORDER BY created_at DESC, id ASC LIMIT ? OFFSET ?"
        );
        let mut list_q = sqlx::query(AssertSqlSafe(list_sql));
        if let Some(task_id) = &query.research_task_id {
            list_q = list_q.bind(task_id);
        }
        let rows = list_q
            .bind(i64::from(page.page_size))
            .bind(i64::from(offset))
            .fetch_all(&self.pool)
            .await
            .map_err(map_sqlx)?;

        let items: Vec<ResearchSource> =
            rows.iter().map(row_to_source).collect::<Result<_, _>>()?;

        Ok(PageResult {
            items,
            total: u32::try_from(total).unwrap_or(u32::MAX),
            page: page.page,
            page_size: page.page_size,
        })
    }

    async fn update(&self, source: &ResearchSource) -> Result<u64, AppError> {
        let result = sqlx::query(
            "UPDATE research_sources SET
                source_type = ?, title = ?, author = ?, publisher = ?, publication_date = ?,
                source_url = ?, doi = ?, isbn = ?, document_asset_id = ?, source_status = ?,
                updated_at = ?
             WHERE id = ?",
        )
        .bind(&source.source_type)
        .bind(&source.title)
        .bind(&source.author)
        .bind(&source.publisher)
        .bind(&source.publication_date)
        .bind(&source.source_url)
        .bind(&source.doi)
        .bind(&source.isbn)
        .bind(&source.document_asset_id)
        .bind(&source.source_status)
        .bind(&source.updated_at)
        .bind(&source.id)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx)?;

        Ok(result.rows_affected())
    }
}

/// 研究主张 SQLite 仓储。
#[derive(Clone)]
pub struct SqliteResearchClaimRepository {
    pool: SqlitePool,
}

impl SqliteResearchClaimRepository {
    /// 以连接池构造仓储。
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

impl ResearchClaimRepository for SqliteResearchClaimRepository {
    async fn create(&self, claim: &ResearchClaim) -> Result<(), AppError> {
        sqlx::query(
            "INSERT INTO research_claims
                (id, research_task_id, claim_text, confidence_level, verification_status,
                 limitations, created_at, updated_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&claim.id)
        .bind(&claim.research_task_id)
        .bind(&claim.claim_text)
        .bind(&claim.confidence_level)
        .bind(claim.verification_status.as_str())
        .bind(&claim.limitations)
        .bind(&claim.created_at)
        .bind(&claim.updated_at)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx)?;

        Ok(())
    }

    async fn find_by_id(&self, id: &str) -> Result<Option<ResearchClaim>, AppError> {
        let sql = format!("SELECT {CLAIM_COLUMNS} FROM research_claims WHERE id = ?");
        let row = sqlx::query(AssertSqlSafe(sql))
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(map_sqlx)?;

        row.map(|r| row_to_claim(&r)).transpose()
    }

    async fn list_by_task(&self, task_id: &str) -> Result<Vec<ResearchClaim>, AppError> {
        let sql = format!(
            "SELECT {CLAIM_COLUMNS} FROM research_claims
             WHERE research_task_id = ? ORDER BY created_at ASC, id ASC"
        );
        let rows = sqlx::query(AssertSqlSafe(sql))
            .bind(task_id)
            .fetch_all(&self.pool)
            .await
            .map_err(map_sqlx)?;

        rows.iter().map(row_to_claim).collect::<Result<_, _>>()
    }
}

/// 研究证据 SQLite 仓储。
#[derive(Clone)]
pub struct SqliteResearchEvidenceRepository {
    pool: SqlitePool,
}

impl SqliteResearchEvidenceRepository {
    /// 以连接池构造仓储。
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

impl ResearchEvidenceRepository for SqliteResearchEvidenceRepository {
    async fn create(&self, evidence: &ResearchEvidence) -> Result<(), AppError> {
        sqlx::query(
            "INSERT INTO research_evidence
                (id, research_source_id, evidence_grade, methodology, sample_description,
                 applicable_scope, limitations, verification_status, created_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&evidence.id)
        .bind(&evidence.research_source_id)
        .bind(evidence.evidence_grade.as_str())
        .bind(&evidence.methodology)
        .bind(&evidence.sample_description)
        .bind(&evidence.applicable_scope)
        .bind(&evidence.limitations)
        .bind(evidence.verification_status.as_str())
        .bind(&evidence.created_at)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx)?;

        Ok(())
    }

    async fn find_by_id(&self, id: &str) -> Result<Option<ResearchEvidence>, AppError> {
        let sql = format!("SELECT {EVIDENCE_COLUMNS} FROM research_evidence WHERE id = ?");
        let row = sqlx::query(AssertSqlSafe(sql))
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(map_sqlx)?;

        row.map(|r| row_to_evidence(&r)).transpose()
    }

    async fn list(
        &self,
        query: &ResearchEvidenceListQuery,
        page: &ValidatedPage,
    ) -> Result<PageResult<ResearchEvidence>, AppError> {
        let mut clauses: Vec<&str> = Vec::new();
        if query.research_source_id.is_some() {
            clauses.push("research_source_id = ?");
        }
        if query.evidence_grade.is_some() {
            clauses.push("evidence_grade = ?");
        }
        let where_sql = clauses
            .is_empty()
            .then(String::new)
            .unwrap_or_else(|| format!("WHERE {}", clauses.join(" AND ")));

        let count_sql = format!("SELECT COUNT(*) FROM research_evidence {where_sql}");
        let mut count_q = sqlx::query(AssertSqlSafe(count_sql));
        if let Some(source_id) = &query.research_source_id {
            count_q = count_q.bind(source_id);
        }
        if let Some(grade) = query.evidence_grade {
            count_q = count_q.bind(grade.as_str());
        }
        let count_row = count_q.fetch_one(&self.pool).await.map_err(map_sqlx)?;
        let total: i64 = count_row.try_get(0).map_err(map_sqlx)?;

        let offset = (page.page - 1) * page.page_size;
        let list_sql = format!(
            "SELECT {EVIDENCE_COLUMNS} FROM research_evidence {where_sql}
             ORDER BY created_at DESC, id ASC LIMIT ? OFFSET ?"
        );
        let mut list_q = sqlx::query(AssertSqlSafe(list_sql));
        if let Some(source_id) = &query.research_source_id {
            list_q = list_q.bind(source_id);
        }
        if let Some(grade) = query.evidence_grade {
            list_q = list_q.bind(grade.as_str());
        }
        let rows = list_q
            .bind(i64::from(page.page_size))
            .bind(i64::from(offset))
            .fetch_all(&self.pool)
            .await
            .map_err(map_sqlx)?;

        let items: Vec<ResearchEvidence> =
            rows.iter().map(row_to_evidence).collect::<Result<_, _>>()?;

        Ok(PageResult {
            items,
            total: u32::try_from(total).unwrap_or(u32::MAX),
            page: page.page,
            page_size: page.page_size,
        })
    }
}

/// 主张-证据关联 SQLite 仓储。
#[derive(Clone)]
pub struct SqliteClaimEvidenceLinkRepository {
    pool: SqlitePool,
}

impl SqliteClaimEvidenceLinkRepository {
    /// 以连接池构造仓储。
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

impl ClaimEvidenceLinkRepository for SqliteClaimEvidenceLinkRepository {
    async fn add(&self, link: &ClaimEvidenceLink) -> Result<(), AppError> {
        sqlx::query(
            "INSERT INTO claim_evidence_links
                (id, claim_id, evidence_id, support_type, relevance_note)
             VALUES (?, ?, ?, ?, ?)",
        )
        .bind(&link.id)
        .bind(&link.claim_id)
        .bind(&link.evidence_id)
        .bind(link.support_type.as_str())
        .bind(&link.relevance_note)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx)?;

        Ok(())
    }

    async fn list_by_claim(&self, claim_id: &str) -> Result<Vec<ClaimEvidenceLink>, AppError> {
        let rows = sqlx::query(
            "SELECT id, claim_id, evidence_id, support_type, relevance_note
             FROM claim_evidence_links WHERE claim_id = ? ORDER BY id ASC",
        )
        .bind(claim_id)
        .fetch_all(&self.pool)
        .await
        .map_err(map_sqlx)?;

        rows.iter().map(row_to_claim_link).collect::<Result<_, _>>()
    }

    async fn list_by_evidence(
        &self,
        evidence_id: &str,
    ) -> Result<Vec<ClaimEvidenceLink>, AppError> {
        let rows = sqlx::query(
            "SELECT id, claim_id, evidence_id, support_type, relevance_note
             FROM claim_evidence_links WHERE evidence_id = ? ORDER BY id ASC",
        )
        .bind(evidence_id)
        .fetch_all(&self.pool)
        .await
        .map_err(map_sqlx)?;

        rows.iter().map(row_to_claim_link).collect::<Result<_, _>>()
    }

    async fn remove_link(&self, claim_id: &str, evidence_id: &str) -> Result<u64, AppError> {
        let result =
            sqlx::query("DELETE FROM claim_evidence_links WHERE claim_id = ? AND evidence_id = ?")
                .bind(claim_id)
                .bind(evidence_id)
                .execute(&self.pool)
                .await
                .map_err(map_sqlx)?;

        Ok(result.rows_affected())
    }
}

/// 研究报告 SQLite 仓储（含不可变版本）。
#[derive(Clone)]
pub struct SqliteResearchReportRepository {
    pool: SqlitePool,
}

impl SqliteResearchReportRepository {
    /// 以连接池构造仓储。
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

impl ResearchReportRepository for SqliteResearchReportRepository {
    async fn create(&self, report: &ResearchReport) -> Result<(), AppError> {
        sqlx::query(
            "INSERT INTO research_reports
                (id, research_task_id, title, current_version_id, report_status, revision,
                 created_at, updated_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&report.id)
        .bind(&report.research_task_id)
        .bind(&report.title)
        .bind(&report.current_version_id)
        .bind(report.report_status.as_str())
        .bind(report.revision)
        .bind(&report.created_at)
        .bind(&report.updated_at)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx)?;

        Ok(())
    }

    async fn find_by_id(&self, id: &str) -> Result<Option<ResearchReport>, AppError> {
        let sql = format!("SELECT {REPORT_COLUMNS} FROM research_reports WHERE id = ?");
        let row = sqlx::query(AssertSqlSafe(sql))
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(map_sqlx)?;

        row.map(|r| row_to_report(&r)).transpose()
    }

    async fn list(
        &self,
        query: &ResearchReportListQuery,
        page: &ValidatedPage,
    ) -> Result<PageResult<ResearchReport>, AppError> {
        let mut clauses: Vec<&str> = Vec::new();
        if query.research_task_id.is_some() {
            clauses.push("research_task_id = ?");
        }
        let where_sql = clauses
            .is_empty()
            .then(String::new)
            .unwrap_or_else(|| format!("WHERE {}", clauses.join(" AND ")));

        let count_sql = format!("SELECT COUNT(*) FROM research_reports {where_sql}");
        let mut count_q = sqlx::query(AssertSqlSafe(count_sql));
        if let Some(task_id) = &query.research_task_id {
            count_q = count_q.bind(task_id);
        }
        let count_row = count_q.fetch_one(&self.pool).await.map_err(map_sqlx)?;
        let total: i64 = count_row.try_get(0).map_err(map_sqlx)?;

        let offset = (page.page - 1) * page.page_size;
        let list_sql = format!(
            "SELECT {REPORT_COLUMNS} FROM research_reports {where_sql}
             ORDER BY updated_at DESC, id ASC LIMIT ? OFFSET ?"
        );
        let mut list_q = sqlx::query(AssertSqlSafe(list_sql));
        if let Some(task_id) = &query.research_task_id {
            list_q = list_q.bind(task_id);
        }
        let rows = list_q
            .bind(i64::from(page.page_size))
            .bind(i64::from(offset))
            .fetch_all(&self.pool)
            .await
            .map_err(map_sqlx)?;

        let items: Vec<ResearchReport> =
            rows.iter().map(row_to_report).collect::<Result<_, _>>()?;

        Ok(PageResult {
            items,
            total: u32::try_from(total).unwrap_or(u32::MAX),
            page: page.page,
            page_size: page.page_size,
        })
    }

    async fn update_report(
        &self,
        report: &ResearchReport,
        expected_revision: i64,
    ) -> Result<u64, AppError> {
        let result = sqlx::query(
            "UPDATE research_reports SET
                title = ?, current_version_id = ?, report_status = ?, revision = ?, updated_at = ?
             WHERE id = ? AND revision = ?",
        )
        .bind(&report.title)
        .bind(&report.current_version_id)
        .bind(report.report_status.as_str())
        .bind(report.revision)
        .bind(&report.updated_at)
        .bind(&report.id)
        .bind(expected_revision)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx)?;

        Ok(result.rows_affected())
    }

    async fn add_version(&self, version: &ResearchReportVersion) -> Result<(), AppError> {
        sqlx::query(
            "INSERT INTO research_report_versions
                (id, report_id, version_number, content, restored_from_version_id, created_by, created_at)
             VALUES (?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&version.id)
        .bind(&version.report_id)
        .bind(version.version_number)
        .bind(&version.content)
        .bind(&version.restored_from_version_id)
        .bind(&version.created_by)
        .bind(&version.created_at)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx)?;

        Ok(())
    }

    async fn find_version(
        &self,
        version_id: &str,
    ) -> Result<Option<ResearchReportVersion>, AppError> {
        let sql = format!("SELECT {VERSION_COLUMNS} FROM research_report_versions WHERE id = ?");
        let row = sqlx::query(AssertSqlSafe(sql))
            .bind(version_id)
            .fetch_optional(&self.pool)
            .await
            .map_err(map_sqlx)?;

        row.map(|r| row_to_version(&r)).transpose()
    }

    async fn list_versions(&self, report_id: &str) -> Result<Vec<ResearchReportVersion>, AppError> {
        let sql = format!(
            "SELECT {VERSION_COLUMNS} FROM research_report_versions
             WHERE report_id = ? ORDER BY version_number ASC, id ASC"
        );
        let rows = sqlx::query(AssertSqlSafe(sql))
            .bind(report_id)
            .fetch_all(&self.pool)
            .await
            .map_err(map_sqlx)?;

        rows.iter().map(row_to_version).collect::<Result<_, _>>()
    }

    async fn next_version_number(&self, report_id: &str) -> Result<i64, AppError> {
        let row = sqlx::query(
            "SELECT COALESCE(MAX(version_number), 0) AS next FROM research_report_versions
             WHERE report_id = ?",
        )
        .bind(report_id)
        .fetch_one(&self.pool)
        .await
        .map_err(map_sqlx)?;
        let max: i64 = row.try_get("next").map_err(map_sqlx)?;
        Ok(max + 1)
    }
}

/// 选题 ↔ 研究关联 SQLite 仓储。
#[derive(Clone)]
pub struct SqliteTopicResearchLinkRepository {
    pool: SqlitePool,
}

impl SqliteTopicResearchLinkRepository {
    /// 以连接池构造仓储。
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

impl TopicResearchLinkRepository for SqliteTopicResearchLinkRepository {
    async fn add(&self, link: &TopicResearchLink) -> Result<(), AppError> {
        sqlx::query(
            "INSERT INTO topic_research_links
                (id, topic_id, research_task_id, research_report_id, relation_type, created_at)
             VALUES (?, ?, ?, ?, ?, ?)",
        )
        .bind(&link.id)
        .bind(&link.topic_id)
        .bind(&link.research_task_id)
        .bind(&link.research_report_id)
        .bind(&link.relation_type)
        .bind(&link.created_at)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx)?;

        Ok(())
    }

    async fn list_by_topic(&self, topic_id: &str) -> Result<Vec<TopicResearchLink>, AppError> {
        let rows = sqlx::query(
            "SELECT id, topic_id, research_task_id, research_report_id, relation_type, created_at
             FROM topic_research_links WHERE topic_id = ? ORDER BY created_at ASC, id ASC",
        )
        .bind(topic_id)
        .fetch_all(&self.pool)
        .await
        .map_err(map_sqlx)?;

        rows.iter().map(row_to_topic_link).collect::<Result<_, _>>()
    }
}

// ---------------------------------------------------------------------------
// 行映射
// ---------------------------------------------------------------------------

fn corrupt(trace: &TraceId) -> AppError {
    AppError::from_code(ErrorCode::DB_CORRUPT, trace.clone())
}

fn row_to_task(row: &SqliteRow) -> Result<ResearchTask, AppError> {
    let status_code: String = row.try_get("task_status").map_err(map_sqlx)?;
    let task_status =
        ResearchTaskStatus::from_code(&status_code).ok_or_else(|| corrupt(&TraceId::generate()))?;
    Ok(ResearchTask {
        id: row.try_get("id").map_err(map_sqlx)?,
        project_id: row.try_get("project_id").map_err(map_sqlx)?,
        title: row.try_get("title").map_err(map_sqlx)?,
        research_question: row.try_get("research_question").map_err(map_sqlx)?,
        objective: row.try_get("objective").map_err(map_sqlx)?,
        scope: row.try_get("scope").map_err(map_sqlx)?,
        task_status,
        revision: row.try_get("revision").map_err(map_sqlx)?,
        created_at: row.try_get("created_at").map_err(map_sqlx)?,
        updated_at: row.try_get("updated_at").map_err(map_sqlx)?,
        archived_at: row.try_get("archived_at").map_err(map_sqlx)?,
        deleted_at: row.try_get("deleted_at").map_err(map_sqlx)?,
    })
}

fn row_to_source(row: &SqliteRow) -> Result<ResearchSource, AppError> {
    Ok(ResearchSource {
        id: row.try_get("id").map_err(map_sqlx)?,
        research_task_id: row.try_get("research_task_id").map_err(map_sqlx)?,
        source_type: row.try_get("source_type").map_err(map_sqlx)?,
        title: row.try_get("title").map_err(map_sqlx)?,
        author: row.try_get("author").map_err(map_sqlx)?,
        publisher: row.try_get("publisher").map_err(map_sqlx)?,
        publication_date: row.try_get("publication_date").map_err(map_sqlx)?,
        source_url: row.try_get("source_url").map_err(map_sqlx)?,
        doi: row.try_get("doi").map_err(map_sqlx)?,
        isbn: row.try_get("isbn").map_err(map_sqlx)?,
        document_asset_id: row.try_get("document_asset_id").map_err(map_sqlx)?,
        source_status: row.try_get("source_status").map_err(map_sqlx)?,
        created_at: row.try_get("created_at").map_err(map_sqlx)?,
        updated_at: row.try_get("updated_at").map_err(map_sqlx)?,
    })
}

fn row_to_claim(row: &SqliteRow) -> Result<ResearchClaim, AppError> {
    let status_code: String = row.try_get("verification_status").map_err(map_sqlx)?;
    let verification_status =
        VerificationStatus::from_code(&status_code).ok_or_else(|| corrupt(&TraceId::generate()))?;
    Ok(ResearchClaim {
        id: row.try_get("id").map_err(map_sqlx)?,
        research_task_id: row.try_get("research_task_id").map_err(map_sqlx)?,
        claim_text: row.try_get("claim_text").map_err(map_sqlx)?,
        confidence_level: row.try_get("confidence_level").map_err(map_sqlx)?,
        verification_status,
        limitations: row.try_get("limitations").map_err(map_sqlx)?,
        created_at: row.try_get("created_at").map_err(map_sqlx)?,
        updated_at: row.try_get("updated_at").map_err(map_sqlx)?,
    })
}

fn row_to_evidence(row: &SqliteRow) -> Result<ResearchEvidence, AppError> {
    let grade_code: String = row.try_get("evidence_grade").map_err(map_sqlx)?;
    let evidence_grade =
        EvidenceGrade::from_code(&grade_code).ok_or_else(|| corrupt(&TraceId::generate()))?;
    let status_code: String = row.try_get("verification_status").map_err(map_sqlx)?;
    let verification_status =
        VerificationStatus::from_code(&status_code).ok_or_else(|| corrupt(&TraceId::generate()))?;
    Ok(ResearchEvidence {
        id: row.try_get("id").map_err(map_sqlx)?,
        research_source_id: row.try_get("research_source_id").map_err(map_sqlx)?,
        evidence_grade,
        methodology: row.try_get("methodology").map_err(map_sqlx)?,
        sample_description: row.try_get("sample_description").map_err(map_sqlx)?,
        applicable_scope: row.try_get("applicable_scope").map_err(map_sqlx)?,
        limitations: row.try_get("limitations").map_err(map_sqlx)?,
        verification_status,
        created_at: row.try_get("created_at").map_err(map_sqlx)?,
    })
}

fn row_to_claim_link(row: &SqliteRow) -> Result<ClaimEvidenceLink, AppError> {
    let support_code: String = row.try_get("support_type").map_err(map_sqlx)?;
    let support_type =
        SupportType::from_code(&support_code).ok_or_else(|| corrupt(&TraceId::generate()))?;
    Ok(ClaimEvidenceLink {
        id: row.try_get("id").map_err(map_sqlx)?,
        claim_id: row.try_get("claim_id").map_err(map_sqlx)?,
        evidence_id: row.try_get("evidence_id").map_err(map_sqlx)?,
        support_type,
        relevance_note: row.try_get("relevance_note").map_err(map_sqlx)?,
    })
}

fn row_to_report(row: &SqliteRow) -> Result<ResearchReport, AppError> {
    let status_code: String = row.try_get("report_status").map_err(map_sqlx)?;
    let report_status =
        ReportStatus::from_code(&status_code).ok_or_else(|| corrupt(&TraceId::generate()))?;
    Ok(ResearchReport {
        id: row.try_get("id").map_err(map_sqlx)?,
        research_task_id: row.try_get("research_task_id").map_err(map_sqlx)?,
        title: row.try_get("title").map_err(map_sqlx)?,
        current_version_id: row.try_get("current_version_id").map_err(map_sqlx)?,
        report_status,
        revision: row.try_get("revision").map_err(map_sqlx)?,
        created_at: row.try_get("created_at").map_err(map_sqlx)?,
        updated_at: row.try_get("updated_at").map_err(map_sqlx)?,
    })
}

fn row_to_version(row: &SqliteRow) -> Result<ResearchReportVersion, AppError> {
    Ok(ResearchReportVersion {
        id: row.try_get("id").map_err(map_sqlx)?,
        report_id: row.try_get("report_id").map_err(map_sqlx)?,
        version_number: row.try_get("version_number").map_err(map_sqlx)?,
        content: row.try_get("content").map_err(map_sqlx)?,
        restored_from_version_id: row.try_get("restored_from_version_id").map_err(map_sqlx)?,
        created_by: row.try_get("created_by").map_err(map_sqlx)?,
        created_at: row.try_get("created_at").map_err(map_sqlx)?,
    })
}

fn row_to_topic_link(row: &SqliteRow) -> Result<TopicResearchLink, AppError> {
    Ok(TopicResearchLink {
        id: row.try_get("id").map_err(map_sqlx)?,
        topic_id: row.try_get("topic_id").map_err(map_sqlx)?,
        research_task_id: row.try_get("research_task_id").map_err(map_sqlx)?,
        research_report_id: row.try_get("research_report_id").map_err(map_sqlx)?,
        relation_type: row.try_get("relation_type").map_err(map_sqlx)?,
        created_at: row.try_get("created_at").map_err(map_sqlx)?,
    })
}
