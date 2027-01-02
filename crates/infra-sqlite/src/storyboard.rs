//! 分镜版本 / 镜头 / 镜头素材关联仓储的 SQLite 适配器（实现 `domain::storyboard` 端口）。
//!
//! SQL 只出现在本模块（docs/06 §5.3）；唯一约束 / 外键由数据库保证，适配器把底层
//! 约束错误映射为 shared 冻结错误码，对外信封不携带 SQL / 路径 / 凭据片段。

use sqlx::sqlite::SqliteRow;
use sqlx::{AssertSqlSafe, Row, SqlitePool, Transaction};

use domain::storyboard::{
    ShotAsset, StoryboardRepository, StoryboardShot, StoryboardStatus, StoryboardVersion,
    StoryboardVersionListQuery,
};
use shared::error::AppError;

use crate::account::map_sqlx;

const VERSION_COLUMNS: &str = "
    id, project_id, script_version_id, version_number, revision, total_duration_ms,
    storyboard_status, restored_from_version_id, created_by, created_at
";

const SHOT_COLUMNS: &str = "
    id, storyboard_version_id, shot_number, duration_ms, shot_size, camera_movement,
    visual_description, voiceover, subtitle, audio_notes, location, production_notes
";

const ASSET_COLUMNS: &str = "id, shot_id, asset_id, usage_type, created_at";

/// 分镜版本 + 镜头 + 素材关联 SQLite 仓储。
#[derive(Clone)]
pub struct SqliteStoryboardRepository {
    pool: SqlitePool,
}

impl SqliteStoryboardRepository {
    /// 以连接池构造仓储。
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

impl StoryboardRepository for SqliteStoryboardRepository {
    async fn create_version(&self, version: &StoryboardVersion) -> Result<(), AppError> {
        sqlx::query(
            "INSERT INTO storyboard_versions
                (id, project_id, script_version_id, version_number, revision, total_duration_ms,
                 storyboard_status, restored_from_version_id, created_by, created_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&version.id)
        .bind(&version.project_id)
        .bind(&version.script_version_id)
        .bind(version.version_number)
        .bind(version.revision)
        .bind(version.total_duration_ms)
        .bind(version.storyboard_status.as_str())
        .bind(&version.restored_from_version_id)
        .bind(&version.created_by)
        .bind(&version.created_at)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx)?;

        Ok(())
    }

    async fn find_version(&self, id: &str) -> Result<Option<StoryboardVersion>, AppError> {
        let sql = format!("SELECT {VERSION_COLUMNS} FROM storyboard_versions WHERE id = ?");
        let row = sqlx::query(AssertSqlSafe(sql))
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(map_sqlx)?;
        row.map(|r| row_to_version(&r)).transpose()
    }

    async fn list_versions(
        &self,
        query: &StoryboardVersionListQuery,
    ) -> Result<Vec<StoryboardVersion>, AppError> {
        let where_sql = query
            .project_id
            .as_ref()
            .map(|_| "WHERE project_id = ?")
            .unwrap_or_default();
        let sql = format!(
            "SELECT {VERSION_COLUMNS} FROM storyboard_versions {where_sql}
             ORDER BY version_number DESC, id ASC"
        );
        let mut q = sqlx::query(AssertSqlSafe(sql));
        if let Some(project_id) = &query.project_id {
            q = q.bind(project_id);
        }
        let rows = q.fetch_all(&self.pool).await.map_err(map_sqlx)?;
        rows.iter().map(row_to_version).collect()
    }

    async fn next_version_number(&self, project_id: &str) -> Result<i64, AppError> {
        let row = sqlx::query(
            "SELECT COALESCE(MAX(version_number), 0) + 1 FROM storyboard_versions
             WHERE project_id = ?",
        )
        .bind(project_id)
        .fetch_one(&self.pool)
        .await
        .map_err(map_sqlx)?;
        row.try_get::<i64, _>(0).map_err(map_sqlx)
    }

    async fn add_shot(&self, shot: &StoryboardShot) -> Result<(), AppError> {
        sqlx::query(
            "INSERT INTO storyboard_shots
                (id, storyboard_version_id, shot_number, duration_ms, shot_size,
                 camera_movement, visual_description, voiceover, subtitle, audio_notes,
                 location, production_notes)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&shot.id)
        .bind(&shot.storyboard_version_id)
        .bind(shot.shot_number)
        .bind(shot.duration_ms)
        .bind(&shot.shot_size)
        .bind(&shot.camera_movement)
        .bind(&shot.visual_description)
        .bind(&shot.voiceover)
        .bind(&shot.subtitle)
        .bind(&shot.audio_notes)
        .bind(&shot.location)
        .bind(&shot.production_notes)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx)?;

        Ok(())
    }

    async fn find_shot(&self, id: &str) -> Result<Option<StoryboardShot>, AppError> {
        let sql = format!("SELECT {SHOT_COLUMNS} FROM storyboard_shots WHERE id = ?");
        let row = sqlx::query(AssertSqlSafe(sql))
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(map_sqlx)?;
        row.map(|r| row_to_shot(&r)).transpose()
    }

    async fn list_shots(&self, version_id: &str) -> Result<Vec<StoryboardShot>, AppError> {
        let sql = format!(
            "SELECT {SHOT_COLUMNS} FROM storyboard_shots
             WHERE storyboard_version_id = ? ORDER BY shot_number ASC, id ASC"
        );
        let rows = sqlx::query(AssertSqlSafe(sql))
            .bind(version_id)
            .fetch_all(&self.pool)
            .await
            .map_err(map_sqlx)?;
        rows.iter().map(row_to_shot).collect()
    }

    async fn update_shot(&self, shot: &StoryboardShot) -> Result<u64, AppError> {
        let result = sqlx::query(
            "UPDATE storyboard_shots SET
                duration_ms = ?, shot_size = ?, camera_movement = ?, visual_description = ?,
                voiceover = ?, subtitle = ?, audio_notes = ?, location = ?,
                production_notes = ?
             WHERE id = ?",
        )
        .bind(shot.duration_ms)
        .bind(&shot.shot_size)
        .bind(&shot.camera_movement)
        .bind(&shot.visual_description)
        .bind(&shot.voiceover)
        .bind(&shot.subtitle)
        .bind(&shot.audio_notes)
        .bind(&shot.location)
        .bind(&shot.production_notes)
        .bind(&shot.id)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx)?;

        Ok(result.rows_affected())
    }

    async fn delete_shot(&self, id: &str) -> Result<u64, AppError> {
        let result = sqlx::query("DELETE FROM storyboard_shots WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(map_sqlx)?;
        Ok(result.rows_affected())
    }

    async fn reorder_shots(
        &self,
        version_id: &str,
        ordered_shot_ids: &[String],
    ) -> Result<u64, AppError> {
        if ordered_shot_ids.is_empty() {
            return Ok(0);
        }
        // 两段式更新：先把本版本镜头编号抬到高位占位，释放唯一索引，再按目标顺序
        // 重新编号；避免重排时 `UNIQUE (version, shot_number)` 在中途命中冲突。
        let mut tx: Transaction<'_, sqlx::Sqlite> = self.pool.begin().await.map_err(map_sqlx)?;
        sqlx::query(
            "UPDATE storyboard_shots SET shot_number = 1000000 + rowid
             WHERE storyboard_version_id = ?",
        )
        .bind(version_id)
        .execute(&mut *tx)
        .await
        .map_err(map_sqlx)?;

        let cases = ordered_shot_ids
            .iter()
            .map(|_| "WHEN ? THEN ?")
            .collect::<Vec<_>>()
            .join(" ");
        let sql = AssertSqlSafe(format!(
            "UPDATE storyboard_shots SET shot_number = CASE id {cases} END
             WHERE storyboard_version_id = ?"
        ));
        let mut q = sqlx::query(sql);
        for (index, shot_id) in ordered_shot_ids.iter().enumerate() {
            q = q.bind(shot_id);
            q = q.bind((index + 1) as i64);
        }
        q = q.bind(version_id);
        let result = q.execute(&mut *tx).await.map_err(map_sqlx)?;
        tx.commit().await.map_err(map_sqlx)?;
        Ok(result.rows_affected())
    }

    async fn bump_revision(
        &self,
        version_id: &str,
        expected_revision: i64,
    ) -> Result<u64, AppError> {
        let result = sqlx::query(
            "UPDATE storyboard_versions
             SET revision = revision + 1
             WHERE id = ? AND revision = ?",
        )
        .bind(version_id)
        .bind(expected_revision)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx)?;

        Ok(result.rows_affected())
    }

    async fn add_asset(&self, link: &ShotAsset) -> Result<(), AppError> {
        sqlx::query(
            "INSERT INTO shot_assets
                (id, shot_id, asset_id, usage_type, created_at)
             VALUES (?, ?, ?, ?, ?)",
        )
        .bind(&link.id)
        .bind(&link.shot_id)
        .bind(&link.asset_id)
        .bind(&link.usage_type)
        .bind(&link.created_at)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx)?;

        Ok(())
    }

    async fn list_shot_assets(&self, shot_id: &str) -> Result<Vec<ShotAsset>, AppError> {
        let sql = format!(
            "SELECT {ASSET_COLUMNS} FROM shot_assets WHERE shot_id = ? ORDER BY created_at ASC, id ASC"
        );
        let rows = sqlx::query(AssertSqlSafe(sql))
            .bind(shot_id)
            .fetch_all(&self.pool)
            .await
            .map_err(map_sqlx)?;
        rows.iter().map(row_to_asset).collect()
    }

    async fn remove_asset(&self, id: &str) -> Result<u64, AppError> {
        let result = sqlx::query("DELETE FROM shot_assets WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(map_sqlx)?;
        Ok(result.rows_affected())
    }
}

// ---------------------------------------------------------------------------
// 行映射
// ---------------------------------------------------------------------------

fn row_to_version(row: &SqliteRow) -> Result<StoryboardVersion, AppError> {
    let status: String = row.try_get("storyboard_status").map_err(map_sqlx)?;
    Ok(StoryboardVersion {
        id: row.try_get("id").map_err(map_sqlx)?,
        project_id: row.try_get("project_id").map_err(map_sqlx)?,
        script_version_id: row.try_get("script_version_id").map_err(map_sqlx)?,
        version_number: row.try_get("version_number").map_err(map_sqlx)?,
        revision: row.try_get("revision").map_err(map_sqlx)?,
        total_duration_ms: row.try_get("total_duration_ms").map_err(map_sqlx)?,
        storyboard_status: StoryboardStatus::from_code(&status),
        restored_from_version_id: row.try_get("restored_from_version_id").map_err(map_sqlx)?,
        created_by: row.try_get("created_by").map_err(map_sqlx)?,
        created_at: row.try_get("created_at").map_err(map_sqlx)?,
    })
}

fn row_to_shot(row: &SqliteRow) -> Result<StoryboardShot, AppError> {
    Ok(StoryboardShot {
        id: row.try_get("id").map_err(map_sqlx)?,
        storyboard_version_id: row.try_get("storyboard_version_id").map_err(map_sqlx)?,
        shot_number: row.try_get("shot_number").map_err(map_sqlx)?,
        duration_ms: row.try_get("duration_ms").map_err(map_sqlx)?,
        shot_size: row.try_get("shot_size").map_err(map_sqlx)?,
        camera_movement: row.try_get("camera_movement").map_err(map_sqlx)?,
        visual_description: row.try_get("visual_description").map_err(map_sqlx)?,
        voiceover: row.try_get("voiceover").map_err(map_sqlx)?,
        subtitle: row.try_get("subtitle").map_err(map_sqlx)?,
        audio_notes: row.try_get("audio_notes").map_err(map_sqlx)?,
        location: row.try_get("location").map_err(map_sqlx)?,
        production_notes: row.try_get("production_notes").map_err(map_sqlx)?,
    })
}

fn row_to_asset(row: &SqliteRow) -> Result<ShotAsset, AppError> {
    Ok(ShotAsset {
        id: row.try_get("id").map_err(map_sqlx)?,
        shot_id: row.try_get("shot_id").map_err(map_sqlx)?,
        asset_id: row.try_get("asset_id").map_err(map_sqlx)?,
        usage_type: row.try_get("usage_type").map_err(map_sqlx)?,
        created_at: row.try_get("created_at").map_err(map_sqlx)?,
    })
}
