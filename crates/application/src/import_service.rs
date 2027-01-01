//! 素材导入用例服务（docs/04 §5.4 `file_import_jobs`；docs/05 §9.1；docs/10 §6.2；
//! docs/17 §5.3 / §7；W2-05）。
//!
//! 链路：预检（存在性 / 类型 / 大小 / 重复哈希）→ 复制 → 校验哈希 → 建素材 / 位置 /
//! 哈希 → 完成；任一中段态可失败 / 取消；失败任务可显式重试；重启回收残留进行中任务。
//! 文件探测、哈希、复制与缩略图严格在事务外经存储端口执行（docs/06 §5.3、§7.3）；
//! 本层不写 SQL、不接触运行时；错误只用 shared 冻结错误码，不新增码。

use domain::asset::{
    Asset, AssetAuditPort, AssetLocation, AssetMediaType, AssetRepository, AssetStorageStatus,
    LocationAvailability, StorageRootRepository,
};
use domain::asset_import::{
    extension_of, ImportJob, ImportJobRepository, ImportListQuery, ImportStatus, ImportStoragePort,
};
use domain::repository::{NewOutboxEvent, OutboxRepository};
use serde_json::json;
use shared::audit::{ActorType, AuditEntry, OperationStatus};
use shared::error::{AppError, ErrorCode};
use shared::id::new_uuid;
use shared::pagination::{PageResult, ValidatedPage};
use shared::time::current_timestamp_iso;
use shared::trace::TraceId;

const PATH_MAX: usize = 1024;

/// 素材导入用例服务。
pub struct ImportService<J, A, R, P, O, Au>
where
    J: ImportJobRepository,
    A: AssetRepository,
    R: StorageRootRepository,
    P: ImportStoragePort,
    O: OutboxRepository,
    Au: AssetAuditPort,
{
    jobs: J,
    assets: A,
    roots: R,
    storage: P,
    outbox: O,
    audit: Au,
}

impl<J, A, R, P, O, Au> ImportService<J, A, R, P, O, Au>
where
    J: ImportJobRepository,
    A: AssetRepository,
    R: StorageRootRepository,
    P: ImportStoragePort,
    O: OutboxRepository,
    Au: AssetAuditPort,
{
    pub fn new(jobs: J, assets: A, roots: R, storage: P, outbox: O, audit: Au) -> Self {
        Self {
            jobs,
            assets,
            roots,
            storage,
            outbox,
            audit,
        }
    }

    async fn audit(
        &self,
        action: &str,
        resource_id: &str,
        after: serde_json::Value,
        trace: &TraceId,
    ) -> Result<(), AppError> {
        self.audit
            .record(
                AuditEntry::new(
                    ActorType::User,
                    action,
                    "file_import_job",
                    OperationStatus::Success,
                    None,
                    Some(after),
                )
                .with_resource_id(resource_id)
                .with_trace_id(trace.as_str()),
            )
            .await
    }

    async fn record_event(
        &self,
        aggregate_id: &str,
        event_type: &str,
        payload: serde_json::Value,
    ) -> Result<(), AppError> {
        self.outbox
            .create(NewOutboxEvent {
                id: new_uuid(),
                aggregate_type: "file_import_job".to_owned(),
                aggregate_id: aggregate_id.to_owned(),
                event_type: event_type.to_owned(),
                event_version: 1,
                payload_json: serde_json::to_string(&payload).unwrap_or_else(|_| "{}".to_owned()),
            })
            .await?;
        Ok(())
    }

    // -----------------------------------------------------------------------
    // 预检与建单
    // -----------------------------------------------------------------------

    /// 预检并创建导入任务（排队态 `pending`）；重复哈希直接引用已有素材并标记完成。
    #[allow(clippy::too_many_arguments)]
    pub async fn start_import(
        &self,
        target_storage_id: &str,
        source_path: &str,
        media_type_hint: Option<AssetMediaType>,
        trace: &TraceId,
    ) -> Result<ImportJob, AppError> {
        if source_path.trim().is_empty() || source_path.len() > PATH_MAX {
            return Err(AppError::from_code(
                ErrorCode::VALIDATION_FAILED,
                trace.clone(),
            ));
        }
        if target_storage_id.trim().is_empty() {
            return Err(AppError::from_code(
                ErrorCode::VALIDATION_FAILED,
                trace.clone(),
            ));
        }

        let root = self
            .roots
            .find_by_id(target_storage_id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;
        let info = self.storage.inspect_source(source_path).await?;
        let media_type = media_type_hint.unwrap_or(info.media_type);
        let digest = self.storage.hash_source(source_path).await?;

        let now = current_timestamp_iso();
        let dedup = self.assets.find_by_sha256(&digest).await?;
        let existing = dedup.into_iter().find(|asset| asset.archived_at.is_none());

        let mut job = ImportJob {
            id: new_uuid(),
            source_path: source_path.to_owned(),
            target_storage_id: root.id.clone(),
            asset_id: None,
            status: ImportStatus::Pending,
            progress: 0,
            original_file_name: info.file_name.clone(),
            file_name: Some(info.file_name.clone()),
            file_extension: info.extension.clone(),
            mime_type: info.mime_type.clone(),
            file_size: Some(info.file_size),
            sha256: Some(digest.clone()),
            media_type: Some(media_type),
            thumbnail_relative_path: None,
            thumbnail_status: None,
            error_message: None,
            error_code: None,
            attempt_count: 1,
            created_at: now.clone(),
            completed_at: None,
            updated_at: now,
        };

        if let Some(asset) = existing {
            // 内容哈希重复：引用已有素材，不复制第二份副本（docs/05 §9.1 去重）。
            job.status = ImportStatus::Completed;
            job.progress = 100;
            job.asset_id = Some(asset.id.clone());
            job.completed_at = Some(current_timestamp_iso());
            self.jobs.create(&job).await?;
            self.record_event(
                &job.id,
                "asset.import.completed",
                json!({ "job_id": job.id, "asset_id": asset.id, "dedup": true }),
            )
            .await?;
            self.audit(
                "asset_import.dedup",
                &job.id,
                json!({ "asset_id": asset.id, "sha256": digest }),
                trace,
            )
            .await?;
            return Ok(job);
        }

        self.jobs.create(&job).await?;
        self.audit(
            "asset_import.start",
            &job.id,
            json!({ "source_file": job.original_file_name, "media_type": media_type.as_str() }),
            trace,
        )
        .await?;
        Ok(job)
    }

    // -----------------------------------------------------------------------
    // 执行链路
    // -----------------------------------------------------------------------

    /// 执行导入链路：复制 → 校验 → 建素材 / 位置 / 哈希 → 完成。
    pub async fn execute_import(
        &self,
        job_id: &str,
        trace: &TraceId,
    ) -> Result<ImportJob, AppError> {
        let mut job = self
            .jobs
            .find_by_id(job_id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;
        job.status.transition(ImportStatus::Copying, trace)?;

        let root = self
            .roots
            .find_by_id(&job.target_storage_id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;

        // 阶段一：复制
        job.status = ImportStatus::Copying;
        job.progress = 20;
        job.updated_at = current_timestamp_iso();
        self.jobs.update(&job).await?;

        let rel_path = relative_dest(&job.original_file_name, &job.id);
        if let Err(err) = self
            .storage
            .copy_into(&root, &rel_path, &job.source_path)
            .await
        {
            return self.fail_job(job, &err, trace).await;
        }

        // 阶段二：校验
        job.status = ImportStatus::Verifying;
        job.progress = 60;
        job.updated_at = current_timestamp_iso();
        self.jobs.update(&job).await?;

        let expected = job
            .sha256
            .clone()
            .ok_or_else(|| AppError::from_code(ErrorCode::INTERNAL_ERROR, trace.clone()))?;
        let actual = match self.storage.hash_location(&root, &rel_path).await {
            Ok(digest) => digest,
            Err(err) => return self.fail_job(job, &err, trace).await,
        };
        if !expected.eq_ignore_ascii_case(&actual) {
            let mismatch = AppError::from_code(ErrorCode::HASH_MISMATCH, trace.clone());
            return self.fail_job(job, &mismatch, trace).await;
        }

        // 阶段三：落素材身份 / 位置 / 哈希（短事务内顺序写仓储）。
        let now = current_timestamp_iso();
        let asset_id = new_uuid();
        let asset = Asset {
            id: asset_id.clone(),
            file_name: job.original_file_name.clone(),
            original_file_name: job.original_file_name.clone(),
            file_extension: job.file_extension.clone(),
            mime_type: job.mime_type.clone(),
            file_size: job.file_size.unwrap_or(0),
            sha256: Some(expected.clone()),
            media_type: job.media_type.unwrap_or(AssetMediaType::Other),
            duration_ms: None,
            width: None,
            height: None,
            storage_status: AssetStorageStatus::Online,
            archived_at: None,
            created_at: now.clone(),
            updated_at: now.clone(),
        };
        self.assets.create(&asset).await?;
        let location = AssetLocation {
            id: new_uuid(),
            asset_id: asset_id.clone(),
            storage_root_id: root.id.clone(),
            relative_path: rel_path.clone(),
            availability_status: LocationAvailability::Available,
            last_checked_at: Some(now.clone()),
            created_at: now.clone(),
        };
        self.assets.create_location(&location).await?;
        self.assets
            .save_sha256_hash(&asset_id, &expected, Some(&now), &now)
            .await?;

        // 缩略图：FFmpeg 缺失 / 失败降级为 unavailable，不阻断导入。
        let thumbnail = self
            .storage
            .generate_thumbnail(&root, &rel_path)
            .await
            .ok()
            .flatten();
        match thumbnail {
            Some(path) => {
                job.thumbnail_relative_path = Some(path);
                job.thumbnail_status = Some("generated".to_owned());
            }
            None => {
                job.thumbnail_relative_path = None;
                job.thumbnail_status = Some("unavailable".to_owned());
            }
        }

        // 完成
        job.status = ImportStatus::Completed;
        job.progress = 100;
        job.asset_id = Some(asset_id.clone());
        job.completed_at = Some(now.clone());
        job.updated_at = now;
        self.jobs.update(&job).await?;

        self.record_event(
            &job.id,
            "asset.import.completed",
            json!({ "job_id": job.id, "asset_id": asset_id, "sha256": expected }),
        )
        .await?;
        self.audit(
            "asset_import.complete",
            &job.id,
            json!({ "asset_id": asset_id, "relative_path": rel_path, "thumbnail_status": job.thumbnail_status }),
            trace,
        )
        .await?;
        Ok(job)
    }

    /// 取消导入；仅进行中态可取消。
    pub async fn cancel_import(
        &self,
        job_id: &str,
        trace: &TraceId,
    ) -> Result<ImportJob, AppError> {
        let mut job = self
            .jobs
            .find_by_id(job_id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;
        job.status.transition(ImportStatus::Cancelled, trace)?;
        job.status = ImportStatus::Cancelled;
        job.updated_at = current_timestamp_iso();
        self.jobs.update(&job).await?;
        self.audit(
            "asset_import.cancel",
            &job.id,
            json!({ "progress": job.progress }),
            trace,
        )
        .await?;
        Ok(job)
    }

    /// 显式重试：仅失败任务可回到排队态，随后重新执行链路。
    pub async fn retry_import(&self, job_id: &str, trace: &TraceId) -> Result<ImportJob, AppError> {
        let mut job = self
            .jobs
            .find_by_id(job_id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;
        job.status.transition(ImportStatus::Pending, trace)?;
        job.status = ImportStatus::Pending;
        job.progress = 0;
        job.error_message = None;
        job.error_code = None;
        job.completed_at = None;
        job.attempt_count += 1;
        job.updated_at = current_timestamp_iso();
        self.jobs.update(&job).await?;
        self.execute_import(job_id, trace).await
    }

    /// 重启恢复：把残留 `copying` / `verifying` 任务重置回 `pending`（docs/10 §6.2）。
    pub async fn recover_interrupted(&self, trace: &TraceId) -> Result<Vec<String>, AppError> {
        let now = current_timestamp_iso();
        let ids = self.jobs.recover_interrupted(&now).await?;
        if !ids.is_empty() {
            self.audit(
                "asset_import.recover",
                "batch",
                json!({ "recovered": ids.len() }),
                trace,
            )
            .await?;
        }
        Ok(ids)
    }

    // -----------------------------------------------------------------------
    // 查询
    // -----------------------------------------------------------------------

    pub async fn list_imports(
        &self,
        query: &ImportListQuery,
        page: &ValidatedPage,
    ) -> Result<PageResult<ImportJob>, AppError> {
        self.jobs.list(query, page).await
    }

    pub async fn get_import(&self, id: &str, trace: &TraceId) -> Result<ImportJob, AppError> {
        self.jobs
            .find_by_id(id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))
    }

    // -----------------------------------------------------------------------
    // 内部
    // -----------------------------------------------------------------------

    /// 记录失败：合法活动态 → `failed`；错误摘要只写冻结错误码，不带路径 / 内部细节。
    async fn fail_job(
        &self,
        mut job: ImportJob,
        err: &AppError,
        trace: &TraceId,
    ) -> Result<ImportJob, AppError> {
        if job.status.can_transition(ImportStatus::Failed) {
            job.status = ImportStatus::Failed;
            job.error_code = Some(err.code.clone());
            job.error_message = Some(err.code.clone());
            job.completed_at = None;
            job.updated_at = current_timestamp_iso();
            self.jobs.update(&job).await?;
            self.audit(
                "asset_import.fail",
                &job.id,
                json!({ "error_code": err.code, "attempt_count": job.attempt_count }),
                trace,
            )
            .await?;
        }
        Err(err.clone())
    }
}

/// 生成存储根下的目标相对路径：`imports/YYYY/MM/<uuid>.<ext>`。
fn relative_dest(file_name: &str, id: &str) -> String {
    let now = current_timestamp_iso();
    let year = &now[0..4];
    let month = &now[5..7];
    let ext = extension_of(file_name).unwrap_or_default();
    if ext.is_empty() {
        format!("imports/{year}/{month}/{id}")
    } else {
        format!("imports/{year}/{month}/{id}.{ext}")
    }
}
