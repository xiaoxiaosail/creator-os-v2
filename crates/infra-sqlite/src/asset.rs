//! 存储根 / 素材域仓储的 SQLite 适配器（实现 `domain::asset` 端口）。
//!
//! SQL 只出现在本模块（docs/06 §5.3）；所有查询参数化，映射错误走 shared 冻结错误码，
//! 对外信封不携带 SQL / 路径 / 凭据片段。

use sqlx::sqlite::SqliteRow;
use sqlx::{AssertSqlSafe, Row, SqlitePool, Transaction};

use domain::asset::{
    Asset, AssetListQuery, AssetLocation, AssetMediaType, AssetReferences, AssetRepository,
    AssetStorageStatus, AssetTagRepository, LocationAvailability, ProjectAssetLink, StorageRoot,
    StorageRootRepository, StorageRootStatus, StorageType, Tag, TagStatus,
};
use shared::error::{AppError, ErrorCode};
use shared::id::new_uuid;
use shared::pagination::{PageResult, ValidatedPage};
use shared::trace::TraceId;

use crate::account::map_sqlx;

const ROOT_COLUMNS: &str = "
    id, storage_name, storage_type, root_path, priority, status, last_checked_at,
    last_error, capabilities_json, is_default, created_at, updated_at
";

const ASSET_COLUMNS: &str = "
    id, file_name, original_file_name, file_extension, mime_type, file_size, sha256,
    media_type, duration_ms, width, height, storage_status, archived_at, created_at, updated_at
";

const LOCATION_COLUMNS: &str = "
    id, asset_id, storage_root_id, relative_path, availability_status, last_checked_at, created_at
";

const TAG_COLUMNS: &str = "
    id, tag_code, tag_name, tag_category, description, status, created_at, updated_at
";

fn row_to_root(row: &SqliteRow) -> Result<StorageRoot, AppError> {
    let storage_type: String = row.try_get("storage_type").map_err(map_sqlx)?;
    let status: String = row.try_get("status").map_err(map_sqlx)?;
    let is_default: i64 = row.try_get("is_default").map_err(map_sqlx)?;
    Ok(StorageRoot {
        id: row.try_get("id").map_err(map_sqlx)?,
        storage_name: row.try_get("storage_name").map_err(map_sqlx)?,
        storage_type: StorageType::from_code(&storage_type).unwrap_or(StorageType::Local),
        root_path: row.try_get("root_path").map_err(map_sqlx)?,
        priority: i32::try_from(row.try_get::<i64, _>("priority").map_err(map_sqlx)?)
            .unwrap_or(i32::MAX),
        status: StorageRootStatus::from_code(&status).unwrap_or(StorageRootStatus::Offline),
        last_checked_at: row.try_get("last_checked_at").map_err(map_sqlx)?,
        last_error: row.try_get("last_error").map_err(map_sqlx)?,
        capabilities_json: row.try_get("capabilities_json").map_err(map_sqlx)?,
        is_default: is_default != 0,
        created_at: row.try_get("created_at").map_err(map_sqlx)?,
        updated_at: row.try_get("updated_at").map_err(map_sqlx)?,
    })
}

fn row_to_asset(row: &SqliteRow) -> Result<Asset, AppError> {
    let media_type: String = row.try_get("media_type").map_err(map_sqlx)?;
    let storage_status: String = row.try_get("storage_status").map_err(map_sqlx)?;
    Ok(Asset {
        id: row.try_get("id").map_err(map_sqlx)?,
        file_name: row.try_get("file_name").map_err(map_sqlx)?,
        original_file_name: row.try_get("original_file_name").map_err(map_sqlx)?,
        file_extension: row.try_get("file_extension").map_err(map_sqlx)?,
        mime_type: row.try_get("mime_type").map_err(map_sqlx)?,
        file_size: row.try_get("file_size").map_err(map_sqlx)?,
        sha256: row.try_get("sha256").map_err(map_sqlx)?,
        media_type: AssetMediaType::from_code(&media_type).unwrap_or(AssetMediaType::Other),
        duration_ms: row.try_get("duration_ms").map_err(map_sqlx)?,
        width: row.try_get("width").map_err(map_sqlx)?,
        height: row.try_get("height").map_err(map_sqlx)?,
        storage_status: AssetStorageStatus::from_code(&storage_status)
            .unwrap_or(AssetStorageStatus::Offline),
        archived_at: row.try_get("archived_at").map_err(map_sqlx)?,
        created_at: row.try_get("created_at").map_err(map_sqlx)?,
        updated_at: row.try_get("updated_at").map_err(map_sqlx)?,
    })
}

fn row_to_location(row: &SqliteRow) -> Result<AssetLocation, AppError> {
    let availability: String = row.try_get("availability_status").map_err(map_sqlx)?;
    Ok(AssetLocation {
        id: row.try_get("id").map_err(map_sqlx)?,
        asset_id: row.try_get("asset_id").map_err(map_sqlx)?,
        storage_root_id: row.try_get("storage_root_id").map_err(map_sqlx)?,
        relative_path: row.try_get("relative_path").map_err(map_sqlx)?,
        availability_status: LocationAvailability::from_code(&availability)
            .unwrap_or(LocationAvailability::Unavailable),
        last_checked_at: row.try_get("last_checked_at").map_err(map_sqlx)?,
        created_at: row.try_get("created_at").map_err(map_sqlx)?,
    })
}

fn row_to_tag(row: &SqliteRow) -> Result<Tag, AppError> {
    let status: String = row.try_get("status").map_err(map_sqlx)?;
    Ok(Tag {
        id: row.try_get("id").map_err(map_sqlx)?,
        tag_code: row.try_get("tag_code").map_err(map_sqlx)?,
        tag_name: row.try_get("tag_name").map_err(map_sqlx)?,
        tag_category: row.try_get("tag_category").map_err(map_sqlx)?,
        description: row.try_get("description").map_err(map_sqlx)?,
        status: if status == "archived" {
            TagStatus::Archived
        } else {
            TagStatus::Active
        },
        created_at: row.try_get("created_at").map_err(map_sqlx)?,
        updated_at: row.try_get("updated_at").map_err(map_sqlx)?,
    })
}

/// 存储根 SQLite 仓储。
#[derive(Clone)]
pub struct SqliteStorageRootRepository {
    pool: SqlitePool,
}

impl SqliteStorageRootRepository {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

impl StorageRootRepository for SqliteStorageRootRepository {
    async fn list(&self, page: &ValidatedPage) -> Result<PageResult<StorageRoot>, AppError> {
        let count_sql = "SELECT COUNT(*) FROM storage_roots";
        let count_row = sqlx::query(AssertSqlSafe(count_sql))
            .fetch_one(&self.pool)
            .await
            .map_err(map_sqlx)?;
        let total: i64 = count_row.try_get(0).map_err(map_sqlx)?;
        let offset = (page.page - 1) * page.page_size;
        let sql = format!(
            "SELECT {ROOT_COLUMNS} FROM storage_roots
             ORDER BY is_default DESC, priority DESC, created_at ASC, id ASC LIMIT ? OFFSET ?"
        );
        let rows = sqlx::query(AssertSqlSafe(sql))
            .bind(i64::from(page.page_size))
            .bind(i64::from(offset))
            .fetch_all(&self.pool)
            .await
            .map_err(map_sqlx)?;
        let items = rows
            .iter()
            .map(row_to_root)
            .collect::<Result<Vec<_>, _>>()?;
        Ok(PageResult {
            items,
            total: u32::try_from(total).unwrap_or(u32::MAX),
            page: page.page,
            page_size: page.page_size,
        })
    }

    async fn find_by_id(&self, id: &str) -> Result<Option<StorageRoot>, AppError> {
        let sql = format!("SELECT {ROOT_COLUMNS} FROM storage_roots WHERE id = ?");
        let row = sqlx::query(AssertSqlSafe(sql))
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(map_sqlx)?;
        row.as_ref().map(row_to_root).transpose()
    }

    async fn create(&self, root: &StorageRoot) -> Result<(), AppError> {
        sqlx::query(
            "INSERT INTO storage_roots
                (id, storage_name, storage_type, root_path, priority, status, last_checked_at,
                 last_error, capabilities_json, is_default, created_at, updated_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&root.id)
        .bind(&root.storage_name)
        .bind(root.storage_type.as_str())
        .bind(&root.root_path)
        .bind(i64::from(root.priority))
        .bind(root.status.as_str())
        .bind(&root.last_checked_at)
        .bind(&root.last_error)
        .bind(&root.capabilities_json)
        .bind(if root.is_default { 1_i64 } else { 0_i64 })
        .bind(&root.created_at)
        .bind(&root.updated_at)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx)?;
        Ok(())
    }

    async fn update(&self, root: &StorageRoot) -> Result<(), AppError> {
        sqlx::query(
            "UPDATE storage_roots
             SET storage_name = ?, storage_type = ?, root_path = ?, priority = ?,
                 capabilities_json = ?, is_default = ?, updated_at = ?
             WHERE id = ?",
        )
        .bind(&root.storage_name)
        .bind(root.storage_type.as_str())
        .bind(&root.root_path)
        .bind(i64::from(root.priority))
        .bind(&root.capabilities_json)
        .bind(if root.is_default { 1_i64 } else { 0_i64 })
        .bind(&root.updated_at)
        .bind(&root.id)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx)?;
        Ok(())
    }

    async fn update_probe_status(
        &self,
        id: &str,
        status: StorageRootStatus,
        last_error: Option<&str>,
        checked_at: &str,
    ) -> Result<StorageRoot, AppError> {
        sqlx::query(
            "UPDATE storage_roots
             SET status = ?, last_error = ?, last_checked_at = ?, updated_at = ?
             WHERE id = ?",
        )
        .bind(status.as_str())
        .bind(last_error)
        .bind(checked_at)
        .bind(checked_at)
        .bind(id)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx)?;
        self.find_by_id(id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, TraceId::generate()))
    }
}

/// 素材 / 位置 / 哈希 / 关联 SQLite 仓储。
#[derive(Clone)]
pub struct SqliteAssetRepository {
    pool: SqlitePool,
}

impl SqliteAssetRepository {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

impl AssetRepository for SqliteAssetRepository {
    async fn list(
        &self,
        query: &AssetListQuery,
        page: &ValidatedPage,
    ) -> Result<PageResult<Asset>, AppError> {
        let mut clauses: Vec<String> = Vec::new();
        let mut binds: Vec<String> = Vec::new();
        if let Some(keyword) = &query.keyword {
            clauses.push("(file_name LIKE ? OR original_file_name LIKE ?)".to_owned());
            let pattern = format!("%{keyword}%");
            binds.push(pattern.clone());
            binds.push(pattern);
        }
        if let Some(media_type) = query.media_type {
            clauses.push("media_type = ?".to_owned());
            binds.push(media_type.as_str().to_owned());
        }
        if let Some(status) = query.storage_status {
            clauses.push("storage_status = ?".to_owned());
            binds.push(status.as_str().to_owned());
        }
        if let Some(tag_id) = &query.tag_id {
            clauses.push("EXISTS (SELECT 1 FROM asset_tags at WHERE at.asset_id = assets.id AND at.tag_id = ?)".to_owned());
            binds.push(tag_id.clone());
        }
        if let Some(project_id) = &query.project_id {
            clauses.push("EXISTS (SELECT 1 FROM project_assets pa WHERE pa.asset_id = assets.id AND pa.project_id = ?)".to_owned());
            binds.push(project_id.clone());
        }
        let where_sql = if clauses.is_empty() {
            String::new()
        } else {
            format!("WHERE {}", clauses.join(" AND "))
        };
        let count_sql = format!("SELECT COUNT(*) FROM assets {where_sql}");
        let mut count_q = sqlx::query(AssertSqlSafe(count_sql));
        for bind in &binds {
            count_q = count_q.bind(bind);
        }
        let count_row = count_q.fetch_one(&self.pool).await.map_err(map_sqlx)?;
        let total: i64 = count_row.try_get(0).map_err(map_sqlx)?;

        let offset = (page.page - 1) * page.page_size;
        let list_sql = format!(
            "SELECT {ASSET_COLUMNS} FROM assets {where_sql}
             ORDER BY created_at DESC, id ASC LIMIT ? OFFSET ?"
        );
        let mut list_q = sqlx::query(AssertSqlSafe(list_sql));
        for bind in &binds {
            list_q = list_q.bind(bind);
        }
        let rows = list_q
            .bind(i64::from(page.page_size))
            .bind(i64::from(offset))
            .fetch_all(&self.pool)
            .await
            .map_err(map_sqlx)?;
        let items = rows
            .iter()
            .map(row_to_asset)
            .collect::<Result<Vec<_>, _>>()?;
        Ok(PageResult {
            items,
            total: u32::try_from(total).unwrap_or(u32::MAX),
            page: page.page,
            page_size: page.page_size,
        })
    }

    async fn find_by_id(&self, id: &str) -> Result<Option<Asset>, AppError> {
        let sql = format!("SELECT {ASSET_COLUMNS} FROM assets WHERE id = ?");
        let row = sqlx::query(AssertSqlSafe(sql))
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(map_sqlx)?;
        row.as_ref().map(row_to_asset).transpose()
    }

    async fn find_by_sha256(&self, digest: &str) -> Result<Vec<Asset>, AppError> {
        let sql = ("SELECT DISTINCT a.id, a.file_name, a.original_file_name, a.file_extension,
                    a.mime_type, a.file_size, a.sha256, a.media_type, a.duration_ms,
                    a.width, a.height, a.storage_status, a.archived_at, a.created_at, a.updated_at
             FROM assets a
             LEFT JOIN asset_hashes ah ON ah.asset_id = a.id
             WHERE a.sha256 = ? OR (ah.algorithm = 'sha256' AND ah.digest = ?)
             ORDER BY a.created_at ASC, a.id ASC")
            .to_string();
        let rows = sqlx::query(AssertSqlSafe(sql))
            .bind(digest)
            .bind(digest)
            .fetch_all(&self.pool)
            .await
            .map_err(map_sqlx)?;
        rows.iter().map(row_to_asset).collect()
    }

    async fn create(&self, asset: &Asset) -> Result<(), AppError> {
        sqlx::query(
            "INSERT INTO assets
                (id, file_name, original_file_name, file_extension, mime_type, file_size,
                 sha256, media_type, duration_ms, width, height, storage_status, archived_at,
                 created_at, updated_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&asset.id)
        .bind(&asset.file_name)
        .bind(&asset.original_file_name)
        .bind(&asset.file_extension)
        .bind(&asset.mime_type)
        .bind(asset.file_size)
        .bind(&asset.sha256)
        .bind(asset.media_type.as_str())
        .bind(asset.duration_ms)
        .bind(asset.width)
        .bind(asset.height)
        .bind(asset.storage_status.as_str())
        .bind(&asset.archived_at)
        .bind(&asset.created_at)
        .bind(&asset.updated_at)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx)?;
        Ok(())
    }

    async fn archive(&self, id: &str, archived_at: &str) -> Result<Asset, AppError> {
        sqlx::query("UPDATE assets SET archived_at = ?, updated_at = ? WHERE id = ?")
            .bind(archived_at)
            .bind(archived_at)
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(map_sqlx)?;
        self.find_by_id(id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, TraceId::generate()))
    }

    async fn save_sha256_hash(
        &self,
        asset_id: &str,
        digest: &str,
        verified_at: Option<&str>,
        created_at: &str,
    ) -> Result<(), AppError> {
        let mut tx: Transaction<'_, sqlx::Sqlite> = self.pool.begin().await.map_err(map_sqlx)?;
        sqlx::query("UPDATE assets SET sha256 = ?, updated_at = ? WHERE id = ?")
            .bind(digest)
            .bind(created_at)
            .bind(asset_id)
            .execute(&mut *tx)
            .await
            .map_err(map_sqlx)?;
        sqlx::query(
            "INSERT INTO asset_hashes (id, asset_id, algorithm, digest, verified_at, created_at)
             VALUES (?, ?, 'sha256', ?, ?, ?)
             ON CONFLICT(algorithm, digest, asset_id) DO UPDATE SET verified_at = excluded.verified_at",
        )
        .bind(new_uuid())
        .bind(asset_id)
        .bind(digest)
        .bind(verified_at)
        .bind(created_at)
        .execute(&mut *tx)
        .await
        .map_err(map_sqlx)?;
        tx.commit().await.map_err(map_sqlx)?;
        Ok(())
    }

    async fn list_locations(&self, asset_id: &str) -> Result<Vec<AssetLocation>, AppError> {
        let sql = format!(
            "SELECT {LOCATION_COLUMNS} FROM asset_locations WHERE asset_id = ?
             ORDER BY created_at ASC, id ASC"
        );
        let rows = sqlx::query(AssertSqlSafe(sql))
            .bind(asset_id)
            .fetch_all(&self.pool)
            .await
            .map_err(map_sqlx)?;
        rows.iter().map(row_to_location).collect()
    }

    async fn find_location_by_id(&self, id: &str) -> Result<Option<AssetLocation>, AppError> {
        let sql = format!("SELECT {LOCATION_COLUMNS} FROM asset_locations WHERE id = ?");
        let row = sqlx::query(AssertSqlSafe(sql))
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(map_sqlx)?;
        row.as_ref().map(row_to_location).transpose()
    }

    async fn create_location(&self, location: &AssetLocation) -> Result<(), AppError> {
        sqlx::query(
            "INSERT INTO asset_locations
                (id, asset_id, storage_root_id, relative_path, availability_status,
                 last_checked_at, created_at)
             VALUES (?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&location.id)
        .bind(&location.asset_id)
        .bind(&location.storage_root_id)
        .bind(&location.relative_path)
        .bind(location.availability_status.as_str())
        .bind(&location.last_checked_at)
        .bind(&location.created_at)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx)?;
        Ok(())
    }

    async fn update_location_status(
        &self,
        id: &str,
        availability: LocationAvailability,
        checked_at: &str,
    ) -> Result<AssetLocation, AppError> {
        sqlx::query(
            "UPDATE asset_locations SET availability_status = ?, last_checked_at = ? WHERE id = ?",
        )
        .bind(availability.as_str())
        .bind(checked_at)
        .bind(id)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx)?;
        self.find_location_by_id(id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, TraceId::generate()))
    }

    async fn update_storage_status(
        &self,
        asset_id: &str,
        status: AssetStorageStatus,
    ) -> Result<Asset, AppError> {
        let now = shared::time::current_timestamp_iso();
        sqlx::query("UPDATE assets SET storage_status = ?, updated_at = ? WHERE id = ?")
            .bind(status.as_str())
            .bind(&now)
            .bind(asset_id)
            .execute(&self.pool)
            .await
            .map_err(map_sqlx)?;
        self.find_by_id(asset_id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, TraceId::generate()))
    }

    async fn metadata_exists(&self, asset_id: &str) -> Result<bool, AppError> {
        let row = sqlx::query("SELECT 1 FROM asset_metadata WHERE asset_id = ? LIMIT 1")
            .bind(asset_id)
            .fetch_optional(&self.pool)
            .await
            .map_err(map_sqlx)?;
        Ok(row.is_some())
    }

    async fn project_asset_exists(&self, asset_id: &str) -> Result<bool, AppError> {
        let row = sqlx::query("SELECT 1 FROM project_assets WHERE asset_id = ? LIMIT 1")
            .bind(asset_id)
            .fetch_optional(&self.pool)
            .await
            .map_err(map_sqlx)?;
        Ok(row.is_some())
    }

    async fn add_project_link(&self, link: &ProjectAssetLink) -> Result<(), AppError> {
        sqlx::query(
            "INSERT INTO project_assets
                (id, project_id, asset_id, usage_type, description, created_at)
             VALUES (?, ?, ?, ?, ?, ?)",
        )
        .bind(&link.id)
        .bind(&link.project_id)
        .bind(&link.asset_id)
        .bind(&link.usage_type)
        .bind(&link.description)
        .bind(&link.created_at)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx)?;

        Ok(())
    }

    async fn remove_project_link(&self, project_id: &str, asset_id: &str) -> Result<u64, AppError> {
        let result =
            sqlx::query("DELETE FROM project_assets WHERE project_id = ? AND asset_id = ?")
                .bind(project_id)
                .bind(asset_id)
                .execute(&self.pool)
                .await
                .map_err(map_sqlx)?;

        Ok(result.rows_affected())
    }

    async fn relocate_location(
        &self,
        id: &str,
        storage_root_id: &str,
        relative_path: &str,
        availability: LocationAvailability,
        checked_at: &str,
    ) -> Result<AssetLocation, AppError> {
        sqlx::query(
            "UPDATE asset_locations
             SET storage_root_id = ?, relative_path = ?, availability_status = ?, last_checked_at = ?
             WHERE id = ?",
        )
        .bind(storage_root_id)
        .bind(relative_path)
        .bind(availability.as_str())
        .bind(checked_at)
        .bind(id)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx)?;
        self.find_location_by_id(id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, TraceId::generate()))
    }

    async fn reference_summary(&self, asset_id: &str) -> Result<AssetReferences, AppError> {
        let project_row = sqlx::query("SELECT COUNT(*) FROM project_assets WHERE asset_id = ?")
            .bind(asset_id)
            .fetch_one(&self.pool)
            .await
            .map_err(map_sqlx)?;
        let shot_row = sqlx::query("SELECT COUNT(*) FROM shot_assets WHERE asset_id = ?")
            .bind(asset_id)
            .fetch_one(&self.pool)
            .await
            .map_err(map_sqlx)?;
        let project_count: i64 = project_row.try_get(0).map_err(map_sqlx)?;
        let shot_count: i64 = shot_row.try_get(0).map_err(map_sqlx)?;
        Ok(AssetReferences {
            project_count,
            shot_count,
        })
    }

    async fn delete_asset(&self, asset_id: &str) -> Result<(), AppError> {
        let mut tx = self.pool.begin().await.map_err(map_sqlx)?;
        sqlx::query("DELETE FROM asset_tags WHERE asset_id = ?")
            .bind(asset_id)
            .execute(&mut *tx)
            .await
            .map_err(map_sqlx)?;
        sqlx::query("DELETE FROM asset_metadata WHERE asset_id = ?")
            .bind(asset_id)
            .execute(&mut *tx)
            .await
            .map_err(map_sqlx)?;
        sqlx::query("DELETE FROM asset_hashes WHERE asset_id = ?")
            .bind(asset_id)
            .execute(&mut *tx)
            .await
            .map_err(map_sqlx)?;
        sqlx::query("DELETE FROM asset_locations WHERE asset_id = ?")
            .bind(asset_id)
            .execute(&mut *tx)
            .await
            .map_err(map_sqlx)?;
        sqlx::query("DELETE FROM assets WHERE id = ?")
            .bind(asset_id)
            .execute(&mut *tx)
            .await
            .map_err(map_sqlx)?;
        tx.commit().await.map_err(map_sqlx)?;
        Ok(())
    }
}

/// 标签字典与素材标签关联 SQLite 仓储。
#[derive(Clone)]
pub struct SqliteAssetTagRepository {
    pool: SqlitePool,
}

impl SqliteAssetTagRepository {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

impl AssetTagRepository for SqliteAssetTagRepository {
    async fn find_tags_by_ids(&self, ids: &[String]) -> Result<Vec<Tag>, AppError> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let placeholders = vec!["?"; ids.len()].join(", ");
        let sql = format!(
            "SELECT {TAG_COLUMNS} FROM tags WHERE id IN ({placeholders}) ORDER BY tag_code ASC"
        );
        let mut query = sqlx::query(AssertSqlSafe(sql));
        for id in ids {
            query = query.bind(id);
        }
        let rows = query.fetch_all(&self.pool).await.map_err(map_sqlx)?;
        rows.iter().map(row_to_tag).collect()
    }

    async fn list_tags_for_asset(&self, asset_id: &str) -> Result<Vec<Tag>, AppError> {
        let sql = ("SELECT t.id, t.tag_code, t.tag_name, t.tag_category, t.description,
                    t.status, t.created_at, t.updated_at
             FROM tags t
             JOIN asset_tags at ON at.tag_id = t.id
             WHERE at.asset_id = ?
             ORDER BY t.tag_code ASC")
            .to_string();
        let rows = sqlx::query(AssertSqlSafe(sql))
            .bind(asset_id)
            .fetch_all(&self.pool)
            .await
            .map_err(map_sqlx)?;
        rows.iter().map(row_to_tag).collect()
    }

    async fn replace_tags(
        &self,
        asset_id: &str,
        tag_ids: &[String],
        created_at: &str,
    ) -> Result<(), AppError> {
        let mut tx = self.pool.begin().await.map_err(map_sqlx)?;
        sqlx::query("DELETE FROM asset_tags WHERE asset_id = ?")
            .bind(asset_id)
            .execute(&mut *tx)
            .await
            .map_err(map_sqlx)?;
        for tag_id in tag_ids {
            sqlx::query(
                "INSERT INTO asset_tags (id, asset_id, tag_id, created_at) VALUES (?, ?, ?, ?)",
            )
            .bind(new_uuid())
            .bind(asset_id)
            .bind(tag_id)
            .bind(created_at)
            .execute(&mut *tx)
            .await
            .map_err(map_sqlx)?;
        }
        tx.commit().await.map_err(map_sqlx)?;
        Ok(())
    }

    async fn list_tags(&self) -> Result<Vec<Tag>, AppError> {
        let sql = format!("SELECT {TAG_COLUMNS} FROM tags ORDER BY tag_code ASC");
        let rows = sqlx::query(AssertSqlSafe(sql))
            .fetch_all(&self.pool)
            .await
            .map_err(map_sqlx)?;
        rows.iter().map(row_to_tag).collect()
    }

    async fn find_tag_by_id(&self, id: &str) -> Result<Option<Tag>, AppError> {
        let row = sqlx::query(AssertSqlSafe(format!(
            "SELECT {TAG_COLUMNS} FROM tags WHERE id = ?"
        )))
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(map_sqlx)?;
        row.map(|row| row_to_tag(&row)).transpose()
    }

    async fn find_tag_by_code(&self, code: &str) -> Result<Option<Tag>, AppError> {
        let row = sqlx::query(AssertSqlSafe(format!(
            "SELECT {TAG_COLUMNS} FROM tags WHERE tag_code = ?"
        )))
        .bind(code)
        .fetch_optional(&self.pool)
        .await
        .map_err(map_sqlx)?;
        row.map(|row| row_to_tag(&row)).transpose()
    }

    async fn create_tag(&self, tag: &Tag) -> Result<(), AppError> {
        sqlx::query(
            "INSERT INTO tags (id, tag_code, tag_name, tag_category, description, status, created_at, updated_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&tag.id)
        .bind(&tag.tag_code)
        .bind(&tag.tag_name)
        .bind(&tag.tag_category)
        .bind(&tag.description)
        .bind(tag.status.as_str())
        .bind(&tag.created_at)
        .bind(&tag.updated_at)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx)?;
        Ok(())
    }

    async fn update_tag(&self, tag: &Tag) -> Result<(), AppError> {
        sqlx::query(
            "UPDATE tags SET tag_name = ?, tag_category = ?, description = ?, updated_at = ? WHERE id = ?",
        )
        .bind(&tag.tag_name)
        .bind(&tag.tag_category)
        .bind(&tag.description)
        .bind(&tag.updated_at)
        .bind(&tag.id)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx)?;
        Ok(())
    }

    async fn archive_tag(&self, id: &str, archived_at: &str) -> Result<Tag, AppError> {
        sqlx::query("UPDATE tags SET status = 'archived', updated_at = ? WHERE id = ?")
            .bind(archived_at)
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(map_sqlx)?;
        self.find_tag_by_id(id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, TraceId::generate()))
    }
}
