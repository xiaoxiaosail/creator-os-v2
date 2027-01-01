//! 存储根与素材用例服务（docs/04 §5.4、V1.2.4 F；docs/17 §5.3；W0 裁决 W0-2027-01-01-W2-04）。
//!
//! 编排顺序：输入校验 → 加载聚合 → 领域规则 → 仓储端口 → 审计追加；
//! 存储探测与哈希计算严格在事务外执行（docs/06 §5.3、§7.3）。
//! 本层不写 SQL、不接触运行时；错误只用 shared 冻结错误码，不新增码。

use domain::asset::{
    is_safe_relative_path, Asset, AssetAuditPort, AssetListQuery, AssetLocation, AssetMediaType,
    AssetRepository, AssetStorageStatus, AssetTagRepository, LocationAvailability,
    StorageProbePort, StorageRoot, StorageRootRepository, StorageRootStatus, StorageType, Tag,
};
use serde_json::json;
use shared::audit::{ActorType, AuditEntry, OperationStatus};
use shared::error::{AppError, ErrorCode};
use shared::id::new_uuid;
use shared::pagination::{PageResult, ValidatedPage};
use shared::time::current_timestamp_iso;
use shared::trace::TraceId;

const NAME_MAX: usize = 200;
const PATH_MAX: usize = 1024;

/// 存储根与素材用例服务。
pub struct AssetService<R, S, T, P, A>
where
    R: AssetRepository,
    S: StorageRootRepository,
    T: AssetTagRepository,
    P: StorageProbePort,
    A: AssetAuditPort,
{
    assets: R,
    roots: S,
    tags: T,
    probe: P,
    audit: A,
}

impl<R, S, T, P, A> AssetService<R, S, T, P, A>
where
    R: AssetRepository,
    S: StorageRootRepository,
    T: AssetTagRepository,
    P: StorageProbePort,
    A: AssetAuditPort,
{
    pub fn new(assets: R, roots: S, tags: T, probe: P, audit: A) -> Self {
        Self {
            assets,
            roots,
            tags,
            probe,
            audit,
        }
    }

    async fn audit(
        &self,
        action: &str,
        resource_type: &str,
        resource_id: &str,
        after: serde_json::Value,
        trace: &TraceId,
    ) -> Result<(), AppError> {
        self.audit
            .record(
                AuditEntry::new(
                    ActorType::User,
                    action,
                    resource_type,
                    OperationStatus::Success,
                    None,
                    Some(after),
                )
                .with_resource_id(resource_id)
                .with_trace_id(trace.as_str()),
            )
            .await
    }

    // -----------------------------------------------------------------------
    // 存储根
    // -----------------------------------------------------------------------

    pub async fn list_storage_roots(
        &self,
        page: &ValidatedPage,
        _trace: &TraceId,
    ) -> Result<PageResult<StorageRoot>, AppError> {
        self.roots.list(page).await
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn create_storage_root(
        &self,
        storage_name: String,
        storage_type: StorageType,
        root_path: String,
        priority: i32,
        is_default: bool,
        capabilities_json: Option<String>,
        trace: &TraceId,
    ) -> Result<StorageRoot, AppError> {
        if storage_name.trim().is_empty() || storage_name.len() > NAME_MAX {
            return Err(AppError::from_code(
                ErrorCode::VALIDATION_FAILED,
                trace.clone(),
            ));
        }
        if root_path.trim().is_empty() || root_path.len() > PATH_MAX {
            return Err(AppError::from_code(
                ErrorCode::VALIDATION_FAILED,
                trace.clone(),
            ));
        }
        if let Some(caps) = &capabilities_json {
            if serde_json::from_str::<serde_json::Value>(caps).is_err() {
                return Err(AppError::from_code(
                    ErrorCode::VALIDATION_FAILED,
                    trace.clone(),
                ));
            }
        }
        let now = current_timestamp_iso();
        let root = StorageRoot {
            id: new_uuid(),
            storage_name,
            storage_type,
            root_path,
            priority,
            status: StorageRootStatus::Offline,
            last_checked_at: None,
            last_error: None,
            capabilities_json,
            is_default,
            created_at: now.clone(),
            updated_at: now,
        };
        // root_path 是根配置，允许本机绝对路径或 NAS/SMB UNC 路径；不对外作为素材定位。
        self.roots.create(&root).await?;
        self.audit(
            "storage_root.create",
            "storage_root",
            &root.id,
            json!({ "storage_name": root.storage_name, "storage_type": root.storage_type.as_str() }),
            trace,
        )
        .await?;
        Ok(root)
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn update_storage_root(
        &self,
        id: &str,
        storage_name: Option<String>,
        storage_type: Option<StorageType>,
        root_path: Option<String>,
        priority: Option<i32>,
        is_default: Option<bool>,
        capabilities_json: Option<String>,
        trace: &TraceId,
    ) -> Result<StorageRoot, AppError> {
        let mut root = self
            .roots
            .find_by_id(id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;
        if let Some(name) = storage_name {
            if name.trim().is_empty() || name.len() > NAME_MAX {
                return Err(AppError::from_code(
                    ErrorCode::VALIDATION_FAILED,
                    trace.clone(),
                ));
            }
            root.storage_name = name;
        }
        if let Some(kind) = storage_type {
            root.storage_type = kind;
        }
        if let Some(path) = root_path {
            if path.trim().is_empty() || path.len() > PATH_MAX {
                return Err(AppError::from_code(
                    ErrorCode::VALIDATION_FAILED,
                    trace.clone(),
                ));
            }
            root.root_path = path;
        }
        if let Some(p) = priority {
            root.priority = p;
        }
        if let Some(d) = is_default {
            root.is_default = d;
        }
        if let Some(caps) = capabilities_json {
            if serde_json::from_str::<serde_json::Value>(&caps).is_err() {
                return Err(AppError::from_code(
                    ErrorCode::VALIDATION_FAILED,
                    trace.clone(),
                ));
            }
            root.capabilities_json = Some(caps);
        }
        root.updated_at = current_timestamp_iso();
        self.roots.update(&root).await?;
        self.audit(
            "storage_root.update",
            "storage_root",
            &root.id,
            json!({ "storage_name": root.storage_name, "status": root.status.as_str() }),
            trace,
        )
        .await?;
        Ok(root)
    }

    /// 连接测试：在事务外探测，成功置 online、失败置 offline 并写入 last_error / last_checked_at。
    pub async fn test_storage_root(
        &self,
        id: &str,
        trace: &TraceId,
    ) -> Result<StorageRoot, AppError> {
        let root = self
            .roots
            .find_by_id(id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;
        let now = current_timestamp_iso();
        let (status, error) = match self.probe.test_root(&root).await {
            Ok(()) => (StorageRootStatus::Online, None),
            Err(err) => (StorageRootStatus::Offline, Some(safe_error_summary(&err))),
        };
        let updated = self
            .roots
            .update_probe_status(id, status, error.as_deref(), &now)
            .await?;
        self.audit(
            "storage_root.test",
            "storage_root",
            &updated.id,
            json!({ "status": updated.status.as_str(), "has_error": updated.last_error.is_some() }),
            trace,
        )
        .await?;
        Ok(updated)
    }

    // -----------------------------------------------------------------------
    // 素材
    // -----------------------------------------------------------------------

    pub async fn list_assets(
        &self,
        query: &AssetListQuery,
        page: &ValidatedPage,
        _trace: &TraceId,
    ) -> Result<PageResult<Asset>, AppError> {
        self.assets.list(query, page).await
    }

    pub async fn get_asset(
        &self,
        id: &str,
        trace: &TraceId,
    ) -> Result<(Asset, Vec<Tag>), AppError> {
        let asset = self
            .assets
            .find_by_id(id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;
        let tags = self.tags.list_tags_for_asset(id).await?;
        Ok((asset, tags))
    }

    /// 按 digest 去重查询（asset_hashes / assets.sha256）。
    pub async fn find_by_sha256(&self, digest: &str) -> Result<Vec<Asset>, AppError> {
        self.assets.find_by_sha256(digest).await
    }

    /// 归档素材：只写 archived_at，不物理删除、不删关联或历史。
    pub async fn archive_asset(&self, id: &str, trace: &TraceId) -> Result<Asset, AppError> {
        let existing = self
            .assets
            .find_by_id(id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;
        if existing.archived_at.is_some() {
            return Ok(existing);
        }
        let now = current_timestamp_iso();
        let archived = self.assets.archive(id, &now).await?;
        self.audit(
            "asset.archive",
            "asset",
            &archived.id,
            json!({ "archived_at": archived.archived_at }),
            trace,
        )
        .await?;
        Ok(archived)
    }

    /// 整体替换素材标签；不存在的 tag_id 返回 NOT_FOUND。
    pub async fn update_asset_tags(
        &self,
        asset_id: &str,
        tag_ids: &[String],
        trace: &TraceId,
    ) -> Result<(Asset, Vec<Tag>), AppError> {
        let asset = self
            .assets
            .find_by_id(asset_id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;
        let mut unique: Vec<String> = Vec::new();
        for id in tag_ids {
            if !unique.contains(id) {
                unique.push(id.clone());
            }
        }
        if !unique.is_empty() {
            let found = self.tags.find_tags_by_ids(&unique).await?;
            if found.len() != unique.len() {
                return Err(AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()));
            }
        }
        self.tags
            .replace_tags(asset_id, &unique, &current_timestamp_iso())
            .await?;
        let tags = self.tags.list_tags_for_asset(asset_id).await?;
        self.audit(
            "asset.update_tags",
            "asset",
            &asset.id,
            json!({ "tag_ids": unique }),
            trace,
        )
        .await?;
        Ok((asset, tags))
    }

    pub async fn list_asset_locations(
        &self,
        asset_id: &str,
        trace: &TraceId,
    ) -> Result<Vec<AssetLocation>, AppError> {
        let asset = self
            .assets
            .find_by_id(asset_id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;
        self.assets.list_locations(&asset.id).await
    }

    /// 校验物理位置（相对路径/文件存在/哈希），更新 availability_status 并联动 assets.storage_status。
    pub async fn verify_asset_location(
        &self,
        location_id: &str,
        trace: &TraceId,
    ) -> Result<AssetLocation, AppError> {
        let location = self
            .assets
            .find_location_by_id(location_id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;
        let root = self
            .roots
            .find_by_id(&location.storage_root_id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;
        let asset = self
            .assets
            .find_by_id(&location.asset_id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;

        let now = current_timestamp_iso();
        let probe = if !is_safe_relative_path(&location.relative_path) {
            Ok(domain::asset::StorageProbeResult {
                exists: false,
                sha256: None,
                error: Some("invalid relative path".to_owned()),
            })
        } else {
            self.probe
                .probe_location(&root, &location.relative_path)
                .await
        };

        let availability = match probe {
            Ok(result) if result.exists => match (&asset.sha256, &result.sha256) {
                (Some(expected), Some(actual)) if !expected.eq_ignore_ascii_case(actual) => {
                    LocationAvailability::Unavailable
                }
                (None, Some(digest)) => {
                    // 真实探测所得哈希，按 W0 裁决同时写 assets.sha256 与 asset_hashes。
                    self.assets
                        .save_sha256_hash(&asset.id, digest, Some(&now), &now)
                        .await?;
                    LocationAvailability::Available
                }
                _ => LocationAvailability::Available,
            },
            _ => LocationAvailability::Unavailable,
        };

        let updated = self
            .assets
            .update_location_status(location_id, availability, &now)
            .await?;
        let all = self.assets.list_locations(&asset.id).await?;
        let derived = AssetStorageStatus::derive(
            &all.iter()
                .map(|l| l.availability_status)
                .collect::<Vec<_>>(),
        );
        self.assets
            .update_storage_status(&asset.id, derived)
            .await?;
        self.audit(
            "asset.verify",
            "asset_location",
            &updated.id,
            json!({
                "availability_status": updated.availability_status.as_str(),
                "asset_storage_status": derived.as_str()
            }),
            trace,
        )
        .await?;
        Ok(updated)
    }

    pub async fn metadata_exists(&self, asset_id: &str) -> Result<bool, AppError> {
        self.assets.metadata_exists(asset_id).await
    }

    pub async fn project_asset_exists(&self, asset_id: &str) -> Result<bool, AppError> {
        self.assets.project_asset_exists(asset_id).await
    }
}

/// 对外安全错误摘要：只保留错误码/描述，不带路径或 SQL 片段。
fn safe_error_summary(err: &AppError) -> String {
    err.code.to_owned()
}

/// 解析媒体类型代码；非法值返回 `VALIDATION_FAILED`。
pub fn parse_media_type(value: &str, trace: &TraceId) -> Result<AssetMediaType, AppError> {
    AssetMediaType::from_code(value)
        .ok_or_else(|| AppError::from_code(ErrorCode::VALIDATION_FAILED, trace.clone()))
}

/// 解析素材存储状态代码；非法值返回 `VALIDATION_FAILED`。
pub fn parse_storage_status(value: &str, trace: &TraceId) -> Result<AssetStorageStatus, AppError> {
    AssetStorageStatus::from_code(value)
        .ok_or_else(|| AppError::from_code(ErrorCode::VALIDATION_FAILED, trace.clone()))
}

/// 解析存储类型代码；非法值返回 `VALIDATION_FAILED`。
pub fn parse_storage_type(value: &str, trace: &TraceId) -> Result<StorageType, AppError> {
    StorageType::from_code(value)
        .ok_or_else(|| AppError::from_code(ErrorCode::VALIDATION_FAILED, trace.clone()))
}
