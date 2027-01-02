//! Physical backup / restore operations adapter (docs/04 §11、V1.2.15; docs/15 §9).
//!
//! Owns the filesystem and SQLite snapshot mechanics:
//! - Database snapshot: `VACUUM INTO` produces a consistent online copy of the WAL
//!   database (docs/04 §11.3); copying the live `.db` file alongside stale WAL/SHM is
//!   explicitly avoided.
//! - Asset inventory: files under the storage root are copied into the backup directory
//!   with relative POSIX paths and SHA-256 hashes.
//! - Verification: manifest parse, snapshot/asset hash re-check and snapshot
//!   `PRAGMA integrity_check`, read-only.
//! - Restore: staged integrity check runs before any live replacement; the pre-restore
//!   backup written by the application service keeps the original data recoverable.
//!
//! No absolute filesystem path leaves this adapter or reaches the error envelope
//! (docs/16 §3.1).

use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use hex::encode as hex_encode;
use sha2::{Digest, Sha256};
use sqlx::sqlite::SqliteConnectOptions;
use sqlx::SqlitePool;

use domain::port::{
    BackupOperationsPort, PhysicalBackup, PhysicalRestoreReport, VerificationReport,
};
use shared::backup::{
    AssetBackupEntry, BackupManifest, BackupRecordEntry, DbSnapshotEntry, SCOPE_ASSETS_ONLY,
    SCOPE_DATABASE_ONLY,
};
use shared::error::{AppError, ErrorCode};
use shared::system::is_sensitive_setting_key;
use shared::time;
use shared::trace::TraceId;

use crate::permissions;

/// Live data paths owned by this adapter (composition root resolves them).
#[derive(Debug, Clone)]
pub struct BackupPaths {
    /// Live SQLite database file.
    pub database_file: PathBuf,
    /// Root directory of managed file assets.
    pub assets_root: PathBuf,
    /// Root directory under which per-backup directories are created.
    pub backup_root: PathBuf,
}

/// SQLite-backed physical backup / restore operations.
#[derive(Clone)]
pub struct SqliteBackupOperations {
    pool: Arc<SqlitePool>,
    paths: BackupPaths,
    /// Set once a database restore has invalidated the live pool. After that the
    /// pool is closed and backup/restore writes are rejected until restart.
    restart_required: Arc<AtomicBool>,
}

impl SqliteBackupOperations {
    pub fn new(pool: Arc<SqlitePool>, paths: BackupPaths) -> Self {
        Self {
            pool,
            paths,
            restart_required: Arc::new(AtomicBool::new(false)),
        }
    }

    /// True after a database restore invalidated the in-process pool.
    fn restart_required(&self) -> bool {
        self.restart_required.load(Ordering::SeqCst)
    }

    /// Rejects operations once the pool has been invalidated by a restore.
    fn reject_if_restart_required(&self) -> Result<(), AppError> {
        if self.restart_required() {
            return Err(AppError::new(
                ErrorCode::PRECONDITION_FAILED,
                "数据库已恢复，应用需重启后再执行备份或恢复操作",
                Some(serde_json::json!({ "restart_required": true })),
                TraceId::generate(),
            ));
        }
        Ok(())
    }

    fn backup_dir(&self, backup_id: &str) -> PathBuf {
        self.paths.backup_root.join(backup_id)
    }

    fn manifest_path(&self, backup_id: &str) -> PathBuf {
        self.backup_dir(backup_id).join("manifest.json")
    }

    /// Reads the manifest raw bytes together with the parsed manifest. The raw
    /// bytes are required for the record-level checksum re-computation.
    async fn read_manifest_bytes(
        &self,
        record: &BackupRecordEntry,
    ) -> Result<(Vec<u8>, BackupManifest), AppError> {
        let path = self.manifest_path(&record.id);
        if !path.exists() {
            return Err(AppError::from_code(
                ErrorCode::FILE_NOT_FOUND,
                TraceId::generate(),
            ));
        }
        let bytes = std::fs::read(&path).map_err(map_io(ErrorCode::FILE_NOT_FOUND))?;
        let manifest = serde_json::from_slice(&bytes)
            .map_err(|_| AppError::from_code(ErrorCode::DB_CORRUPT, TraceId::generate()))?;
        Ok((bytes, manifest))
    }

    async fn current_schema_version(&self) -> Result<u32, AppError> {
        let version: i64 = sqlx::query_scalar(
            "SELECT COALESCE(MAX(migration_version), 0) FROM database_migrations
             WHERE execution_status = 'success'",
        )
        .fetch_one(&*self.pool)
        .await
        .map_err(|_| map_sqlx(ErrorCode::DB_CORRUPT))?;
        Ok(version as u32)
    }

    async fn settings_summary(&self) -> Result<Option<serde_json::Value>, AppError> {
        let rows: Vec<(String,)> =
            sqlx::query_as("SELECT setting_key FROM system_settings ORDER BY setting_key ASC")
                .fetch_all(&*self.pool)
                .await
                .map_err(|_| map_sqlx(ErrorCode::DB_CORRUPT))?;
        let keys: Vec<String> = rows
            .into_iter()
            .map(|(key,)| key)
            .filter(|key| !is_sensitive_setting_key(key))
            .collect();
        Ok(Some(serde_json::json!({ "setting_keys": keys })))
    }

    async fn snapshot_database(&self, dir: &Path) -> Result<DbSnapshotEntry, AppError> {
        let snapshot = dir.join("snapshot.db");
        let snapshot_label = snapshot
            .to_str()
            .ok_or_else(|| AppError::from_code(ErrorCode::PATH_NOT_ALLOWED, TraceId::generate()))?;

        // Consistent online snapshot of the WAL database (docs/04 §11.3).
        sqlx::query("VACUUM INTO ?")
            .bind(snapshot_label)
            .execute(&*self.pool)
            .await
            .map_err(|_| map_sqlx(ErrorCode::BACKUP_FAILED))?;

        // SEC-03：快照文件落地后显式 0600（Unix）。
        permissions::lock_down_file(&snapshot).map_err(map_io(ErrorCode::BACKUP_FAILED))?;

        let integrity = integrity_check(&snapshot).await?;
        let (checksum, size) = hash_file(&snapshot)?;
        Ok(DbSnapshotEntry {
            file_name: "snapshot.db".to_string(),
            size_bytes: size,
            checksum_sha256: checksum,
            integrity_check: integrity,
        })
    }

    async fn inventory_assets(&self, dir: &Path) -> Result<Vec<AssetBackupEntry>, AppError> {
        let mut files = Vec::new();
        if self.paths.assets_root.exists() {
            collect_files(&self.paths.assets_root, &mut files)?;
        }

        let mut entries = Vec::with_capacity(files.len());
        for file in files {
            let relative = relative_posix(&file, &self.paths.assets_root)?;
            let backup_copy = dir.join("assets").join(&relative);
            if let Some(parent) = backup_copy.parent() {
                permissions::prepare_dir(parent).map_err(map_io(ErrorCode::BACKUP_FAILED))?;
            }
            std::fs::copy(&file, &backup_copy).map_err(map_io(ErrorCode::BACKUP_FAILED))?;
            // SEC-03：备份资产副本显式 0600（Unix）。
            permissions::lock_down_file(&backup_copy).map_err(map_io(ErrorCode::BACKUP_FAILED))?;
            let (checksum, size) = hash_file(&backup_copy)?;
            entries.push(AssetBackupEntry {
                relative_path: relative,
                size_bytes: size,
                checksum_sha256: checksum,
            });
        }
        Ok(entries)
    }
}

impl BackupOperationsPort for SqliteBackupOperations {
    async fn create_backup(
        &self,
        backup_id: &str,
        _backup_type: &str,
        scope: &str,
        retention_until: Option<&str>,
        reason: Option<&str>,
    ) -> Result<PhysicalBackup, AppError> {
        self.reject_if_restart_required()?;
        let dir = self.backup_dir(backup_id);
        // SEC-03：应用创建的备份目录在 Unix 下显式 0700。
        permissions::prepare_dir(&dir).map_err(map_io(ErrorCode::BACKUP_FAILED))?;
        permissions::prepare_dir(&dir.join("assets")).map_err(map_io(ErrorCode::BACKUP_FAILED))?;

        let reason = reason
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string);

        let include_database = scope != SCOPE_ASSETS_ONLY;
        let include_assets = scope != SCOPE_DATABASE_ONLY;

        let database = if include_database {
            Some(self.snapshot_database(&dir).await?)
        } else {
            None
        };
        let assets = if include_assets {
            self.inventory_assets(&dir).await?
        } else {
            Vec::new()
        };
        let schema_version = self.current_schema_version().await?;
        let settings_summary = self.settings_summary().await?;

        let manifest = BackupManifest {
            manifest_version: 1,
            created_at: time::current_timestamp_iso(),
            app_version: env!("CARGO_PKG_VERSION").to_string(),
            database_schema_version: schema_version,
            source_database_engine: "sqlite".to_string(),
            scope: scope.to_string(),
            database,
            assets,
            settings_summary,
            reason,
            retention_until: retention_until.map(str::to_string),
        };

        let manifest_bytes = serde_json::to_vec_pretty(&manifest)
            .map_err(|_| AppError::from_code(ErrorCode::INTERNAL_ERROR, TraceId::generate()))?;
        std::fs::write(self.manifest_path(backup_id), &manifest_bytes)
            .map_err(map_io(ErrorCode::BACKUP_FAILED))?;
        // SEC-03：manifest 落地后显式 0600（Unix）。
        permissions::lock_down_file(&self.manifest_path(backup_id))
            .map_err(map_io(ErrorCode::BACKUP_FAILED))?;
        let manifest_checksum = hex_encode(Sha256::digest(&manifest_bytes));

        let total_size: u64 = manifest
            .database
            .as_ref()
            .map(|db| db.size_bytes)
            .unwrap_or(0)
            + manifest
                .assets
                .iter()
                .map(|asset| asset.size_bytes)
                .sum::<u64>();

        Ok(PhysicalBackup {
            manifest,
            backup_location: "local".to_string(),
            total_size,
            manifest_checksum,
        })
    }

    async fn verify_backup(
        &self,
        record: &BackupRecordEntry,
    ) -> Result<VerificationReport, AppError> {
        let (manifest_bytes, manifest) = self.read_manifest_bytes(record).await?;
        let dir = self.backup_dir(&record.id);
        let assets_source_root = dir.join("assets");
        let mut missing_assets = Vec::new();
        let mut hash_mismatches = Vec::new();
        let mut integrity = String::new();

        // Record-level manifest byte checksum: recompute the SHA-256 of the
        // manifest file and compare it with `backup_records.checksum` (docs/15
        // §9.1). A tampered manifest whose entry hashes were rewritten to stay
        // self-consistent is still detected here.
        if let Some(expected) = record.checksum.as_deref() {
            let actual = hex_encode(Sha256::digest(&manifest_bytes));
            if actual != expected {
                hash_mismatches.push("manifest.json".to_string());
            }
        }

        if let Some(database) = &manifest.database {
            let snapshot = join_checked(&dir, &database.file_name)?;
            if !snapshot.exists() {
                missing_assets.push(database.file_name.clone());
            } else {
                match hash_file(&snapshot) {
                    Ok((checksum, _)) => {
                        if checksum != database.checksum_sha256 {
                            hash_mismatches.push(database.file_name.clone());
                        }
                    }
                    Err(_) => missing_assets.push(database.file_name.clone()),
                }
                integrity = integrity_check(&snapshot)
                    .await
                    .unwrap_or_else(|_| "integrity_check failed".to_string());
            }
        }

        for asset in &manifest.assets {
            let copy = join_checked(&assets_source_root, &asset.relative_path)?;
            if !copy.exists() {
                missing_assets.push(asset.relative_path.clone());
                continue;
            }
            match hash_file(&copy) {
                Ok((checksum, _)) => {
                    if checksum != asset.checksum_sha256 {
                        hash_mismatches.push(asset.relative_path.clone());
                    }
                }
                Err(_) => missing_assets.push(asset.relative_path.clone()),
            }
        }

        let database_clean = manifest.database.is_none() || integrity == "ok";
        let ok = missing_assets.is_empty() && hash_mismatches.is_empty() && database_clean;

        Ok(VerificationReport {
            ok,
            integrity_check: integrity,
            checked_assets: manifest.assets.len() as u32,
            missing_assets,
            hash_mismatches,
        })
    }

    async fn read_manifest(&self, record: &BackupRecordEntry) -> Result<BackupManifest, AppError> {
        Ok(self.read_manifest_bytes(record).await?.1)
    }

    async fn restore_backup(
        &self,
        record: &BackupRecordEntry,
    ) -> Result<PhysicalRestoreReport, AppError> {
        self.reject_if_restart_required()?;
        let manifest = self.read_manifest(record).await?;
        let dir = self.backup_dir(&record.id);
        let assets_source_root = dir.join("assets");
        let database_restored = manifest.database.is_some();

        // Stage 1: staged copy + integrity check before touching live data.
        if let Some(database) = &manifest.database {
            let snapshot = join_checked(&dir, &database.file_name)?;
            if !snapshot.exists() {
                return Err(AppError::from_code(
                    ErrorCode::FILE_NOT_FOUND,
                    TraceId::generate(),
                ));
            }
            let staging = dir.join("staging-restore.db");
            std::fs::copy(&snapshot, &staging).map_err(map_io(ErrorCode::RESTORE_FAILED))?;
            // SEC-03：恢复暂存文件显式 0600（Unix）。
            permissions::lock_down_file(&staging).map_err(map_io(ErrorCode::RESTORE_FAILED))?;
            let staging_integrity = integrity_check(&staging).await?;
            if staging_integrity != "ok" {
                return Err(AppError::new(
                    ErrorCode::DB_CORRUPT,
                    "暂存数据库完整性校验未通过，已中止恢复",
                    None,
                    TraceId::generate(),
                ));
            }

            // Stage 2: close the live pool before swapping the database file, so no
            // stale connection or WAL segment replays over the replaced snapshot.
            // The closed pool cannot be reused in-process; the process must restart
            // (docs/04 V1.2.15 第 1/10 步).
            self.pool.close().await;

            if let Some(parent) = self.paths.database_file.parent() {
                permissions::prepare_dir(parent).map_err(map_io(ErrorCode::RESTORE_FAILED))?;
            }
            std::fs::copy(&snapshot, &self.paths.database_file)
                .map_err(map_io(ErrorCode::RESTORE_FAILED))?;
            // SEC-03：恢复落地的数据库文件显式 0600（Unix）。
            permissions::lock_down_file(&self.paths.database_file)
                .map_err(map_io(ErrorCode::RESTORE_FAILED))?;
            remove_stale_wal_shm(&self.paths.database_file);
        }

        let mut restored_assets = 0u32;
        for asset in &manifest.assets {
            let source = join_checked(&assets_source_root, &asset.relative_path)?;
            if !source.exists() {
                return Err(AppError::new(
                    ErrorCode::FILE_NOT_FOUND,
                    "恢复资产缺失，已中止恢复",
                    Some(serde_json::json!({ "asset": asset.relative_path })),
                    TraceId::generate(),
                ));
            }
            let target = join_checked(&self.paths.assets_root, &asset.relative_path)?;
            if let Some(parent) = target.parent() {
                permissions::prepare_dir(parent).map_err(map_io(ErrorCode::RESTORE_FAILED))?;
            }
            std::fs::copy(&source, &target).map_err(map_io(ErrorCode::RESTORE_FAILED))?;
            // SEC-03：恢复落地的资产副本显式 0600（Unix）。
            permissions::lock_down_file(&target).map_err(map_io(ErrorCode::RESTORE_FAILED))?;
            restored_assets += 1;
        }

        // Database restores closed the live pool before the file swap; mark the
        // restart-required state so backup/restore writes are rejected until the
        // process restarts and reopens a fresh pool. Assets-only restores leave
        // the pool valid (docs/04 V1.2.15 第 10 步).
        let restart_required = if database_restored {
            self.restart_required.store(true, Ordering::SeqCst);
            true
        } else {
            false
        };

        Ok(PhysicalRestoreReport {
            restored_schema_version: manifest.database_schema_version,
            integrity_check: manifest
                .database
                .as_ref()
                .map(|db| db.integrity_check.clone())
                .unwrap_or_else(|| "n/a".to_string()),
            restored_assets,
            restart_required,
        })
    }
}

/// Opens a snapshot read-only and runs `PRAGMA integrity_check` plus `PRAGMA foreign_key_check`
/// (docs/15 §9.2、docs/16 §10). Returns `ok` when both are clean; otherwise a combined summary.
async fn integrity_check(path: &Path) -> Result<String, AppError> {
    let options = SqliteConnectOptions::new()
        .filename(path)
        .read_only(true)
        .create_if_missing(false);
    let pool = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(options)
        .await
        .map_err(|_| {
            AppError::new(
                ErrorCode::DB_CORRUPT,
                "快照数据库无法打开",
                None,
                TraceId::generate(),
            )
        })?;
    let (integrity,): (String,) = sqlx::query_as("PRAGMA integrity_check")
        .fetch_one(&pool)
        .await
        .map_err(|_| {
            AppError::new(
                ErrorCode::DB_CORRUPT,
                "完整性校验执行失败",
                None,
                TraceId::generate(),
            )
        })?;
    let fk_violations: Vec<(String, Option<i64>, String, Option<i64>)> =
        sqlx::query_as("PRAGMA foreign_key_check")
            .fetch_all(&pool)
            .await
            .map_err(|_| {
                AppError::new(
                    ErrorCode::DB_CORRUPT,
                    "外键校验执行失败",
                    None,
                    TraceId::generate(),
                )
            })?;
    pool.close().await;

    if integrity == "ok" && fk_violations.is_empty() {
        Ok("ok".to_string())
    } else {
        Ok(format!(
            "integrity={integrity}; fk_violations={}",
            fk_violations.len()
        ))
    }
}

fn hash_file(path: &Path) -> Result<(String, u64), AppError> {
    let bytes = std::fs::read(path)
        .map_err(|_| AppError::from_code(ErrorCode::FILE_NOT_FOUND, TraceId::generate()))?;
    let digest = Sha256::digest(&bytes);
    Ok((hex_encode(digest), bytes.len() as u64))
}

fn collect_files(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), AppError> {
    for entry in std::fs::read_dir(dir).map_err(map_io(ErrorCode::BACKUP_FAILED))? {
        let entry = entry.map_err(map_io(ErrorCode::BACKUP_FAILED))?;
        let file_type = entry
            .file_type()
            .map_err(map_io(ErrorCode::BACKUP_FAILED))?;
        // Reject symlinks / directory junctions: they may point outside the
        // storage root and must not be followed into the backup (docs/16 §5.1).
        if file_type.is_symlink() {
            return Err(AppError::new(
                ErrorCode::PATH_NOT_ALLOWED,
                "资产目录含符号链接或目录联接，已拒绝备份",
                None,
                TraceId::generate(),
            ));
        }
        let path = entry.path();
        if file_type.is_dir() {
            collect_files(&path, out)?;
        } else if file_type.is_file() {
            out.push(path);
        }
    }
    Ok(())
}

/// Joins `root` with a manifest-supplied relative path and verifies the result
/// stays inside `root` (docs/16 §5.1): rejects absolute paths, `..` traversal,
/// prefix components, and symlink / junction escape via real-path containment.
fn join_checked(root: &Path, relative: &str) -> Result<PathBuf, AppError> {
    let rel = Path::new(relative);
    for component in rel.components() {
        match component {
            Component::Normal(_) | Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(AppError::new(
                    ErrorCode::PATH_NOT_ALLOWED,
                    "路径包含越界成分，已拒绝",
                    Some(serde_json::json!({ "relative": relative })),
                    TraceId::generate(),
                ));
            }
        }
    }
    let joined = root.join(relative);

    let canonical_root = root
        .canonicalize()
        .map_err(map_io(ErrorCode::PATH_NOT_ALLOWED))?;

    // Canonicalize the nearest existing ancestor so a not-yet-created target can
    // still be checked against the real root (catches symlinks on parents).
    let mut probe = joined.clone();
    loop {
        if probe.exists() {
            let canonical_probe = probe
                .canonicalize()
                .map_err(map_io(ErrorCode::PATH_NOT_ALLOWED))?;
            if !canonical_probe.starts_with(&canonical_root) {
                return Err(AppError::new(
                    ErrorCode::PATH_NOT_ALLOWED,
                    "路径越出存储根目录，已拒绝",
                    Some(serde_json::json!({ "relative": relative })),
                    TraceId::generate(),
                ));
            }
            break;
        }
        match probe.parent() {
            Some(parent) => probe = parent.to_path_buf(),
            None => {
                return Err(AppError::from_code(
                    ErrorCode::PATH_NOT_ALLOWED,
                    TraceId::generate(),
                ))
            }
        }
    }
    Ok(joined)
}

fn relative_posix(path: &Path, base: &Path) -> Result<String, AppError> {
    let relative = path.strip_prefix(base).map_err(|_| {
        AppError::new(
            ErrorCode::PATH_NOT_ALLOWED,
            "资产路径越界",
            None,
            TraceId::generate(),
        )
    })?;
    Ok(relative
        .components()
        .map(|component| component.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("/"))
}

fn remove_stale_wal_shm(database_file: &Path) {
    let Some(stem) = database_file.file_stem() else {
        return;
    };
    for suffix in ["-wal", "-shm"] {
        let mut stale = database_file.to_path_buf();
        stale.set_file_name(format!("{}{}", stem.to_string_lossy(), suffix));
        let _ = std::fs::remove_file(stale);
    }
}

fn map_io(code: ErrorCode) -> impl Fn(std::io::Error) -> AppError {
    move |_| AppError::new(code, code.default_message, None, TraceId::generate())
}

fn map_sqlx(code: ErrorCode) -> AppError {
    AppError::new(code, code.default_message, None, TraceId::generate())
}
