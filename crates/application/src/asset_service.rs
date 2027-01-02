//! 存储根与素材用例服务（docs/04 §5.4、V1.2.4 F；docs/17 §5.3；W0 裁决 W0-2027-01-01-W2-04）。
//!
//! 编排顺序：输入校验 → 加载聚合 → 领域规则 → 仓储端口 → 审计追加；
//! 存储探测与哈希计算严格在事务外执行（docs/06 §5.3、§7.3）。
//! 本层不写 SQL、不接触运行时；错误只用 shared 冻结错误码，不新增码。

use domain::asset::{
    is_safe_relative_path, Asset, AssetAuditPort, AssetListQuery, AssetLocation, AssetMediaType,
    AssetReferences, AssetRepository, AssetStorageStatus, AssetTagRepository, LocationAvailability,
    ProjectAssetLink, StorageProbePort, StorageRoot, StorageRootRepository, StorageRootStatus,
    StorageType, Tag, TagStatus,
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

/// 项目 ↔ 素材关联入参（W0 裁决 W0-2027-01-02-04 §二）。
#[derive(Debug, Clone)]
pub struct ProjectAssetInput {
    pub project_id: String,
    pub asset_id: String,
    pub usage_type: Option<String>,
    pub description: Option<String>,
}

/// 项目 ↔ 素材移除入参（仅项目 + 素材定位）。
#[derive(Debug, Clone)]
pub struct RemoveProjectAssetInput {
    pub project_id: String,
    pub asset_id: String,
}

/// `project_assets.usage_type` 缺省值（落地表既有默认 `reference`）。
const DEFAULT_USAGE_TYPE: &str = "reference";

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

    // -----------------------------------------------------------------------
    // 标签字典（增删改查；归档为软删除）
    // -----------------------------------------------------------------------

    /// 列出全部标签字典（active / archived）。
    pub async fn list_tags(&self) -> Result<Vec<Tag>, AppError> {
        self.tags.list_tags().await
    }

    /// 新建标签；`tag_code` 缺省时取 `tag_name`；编码重复返回 CONFLICT。
    #[allow(clippy::too_many_arguments)]
    pub async fn create_tag(
        &self,
        tag_name: String,
        tag_code: Option<String>,
        tag_category: Option<String>,
        description: Option<String>,
        trace: &TraceId,
    ) -> Result<Tag, AppError> {
        let name = tag_name.trim().to_owned();
        if name.is_empty() || name.len() > NAME_MAX {
            return Err(AppError::from_code(
                ErrorCode::VALIDATION_FAILED,
                trace.clone(),
            ));
        }
        let code = tag_code
            .map(|c| c.trim().to_owned())
            .filter(|c| !c.is_empty())
            .unwrap_or_else(|| name.clone());
        if code.len() > NAME_MAX {
            return Err(AppError::from_code(
                ErrorCode::VALIDATION_FAILED,
                trace.clone(),
            ));
        }
        if self.tags.find_tag_by_code(&code).await?.is_some() {
            return Err(AppError::new(
                ErrorCode::CONFLICT,
                "标签编码已存在",
                Some(json!({ "tag_code": code })),
                trace.clone(),
            ));
        }
        let now = current_timestamp_iso();
        let tag = Tag {
            id: new_uuid(),
            tag_code: code,
            tag_name: name,
            tag_category: tag_category.and_then(trimmed_nonempty),
            description: description.and_then(trimmed_nonempty),
            status: TagStatus::Active,
            created_at: now.clone(),
            updated_at: now,
        };
        self.tags.create_tag(&tag).await?;
        self.audit(
            "tag.create",
            "tag",
            &tag.id,
            json!({ "tag_code": tag.tag_code, "tag_name": tag.tag_name }),
            trace,
        )
        .await?;
        Ok(tag)
    }

    /// 更新标签名称 / 分类 / 描述；空分类与空描述落库为空。
    pub async fn update_tag(
        &self,
        id: &str,
        tag_name: Option<String>,
        tag_category: Option<String>,
        description: Option<String>,
        trace: &TraceId,
    ) -> Result<Tag, AppError> {
        let mut tag = self
            .tags
            .find_tag_by_id(id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;
        if let Some(name) = tag_name {
            let name = name.trim().to_owned();
            if name.is_empty() || name.len() > NAME_MAX {
                return Err(AppError::from_code(
                    ErrorCode::VALIDATION_FAILED,
                    trace.clone(),
                ));
            }
            tag.tag_name = name;
        }
        tag.tag_category = tag_category.and_then(trimmed_nonempty);
        tag.description = description.and_then(trimmed_nonempty);
        tag.updated_at = current_timestamp_iso();
        self.tags.update_tag(&tag).await?;
        self.audit(
            "tag.update",
            "tag",
            &tag.id,
            json!({ "tag_name": tag.tag_name, "tag_category": tag.tag_category }),
            trace,
        )
        .await?;
        Ok(tag)
    }

    /// 软归档标签；已归档直接返回。
    pub async fn archive_tag(&self, id: &str, trace: &TraceId) -> Result<Tag, AppError> {
        let existing = self
            .tags
            .find_tag_by_id(id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;
        if existing.status == TagStatus::Archived {
            return Ok(existing);
        }
        let archived = self.tags.archive_tag(id, &current_timestamp_iso()).await?;
        self.audit(
            "tag.archive",
            "tag",
            id,
            json!({ "tag_code": archived.tag_code }),
            trace,
        )
        .await?;
        Ok(archived)
    }

    // -----------------------------------------------------------------------
    // 位置重定位 / 引用检查 / 删除
    // -----------------------------------------------------------------------

    /// 重新定位物理位置：更新存储根 / 相对路径；新位置在事务外探测可用性并联动素材状态。
    #[allow(clippy::too_many_arguments)]
    pub async fn relocate_location(
        &self,
        location_id: &str,
        storage_root_id: Option<String>,
        relative_path: String,
        trace: &TraceId,
    ) -> Result<AssetLocation, AppError> {
        let location = self
            .assets
            .find_location_by_id(location_id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;
        let root_id = storage_root_id
            .map(|v| v.trim().to_owned())
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| location.storage_root_id.clone());
        let root = self
            .roots
            .find_by_id(&root_id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;
        let relative_path = relative_path.trim().to_owned();
        if relative_path.is_empty()
            || relative_path.len() > PATH_MAX
            || !is_safe_relative_path(&relative_path)
        {
            return Err(AppError::from_code(
                ErrorCode::VALIDATION_FAILED,
                trace.clone(),
            ));
        }
        // 事务外探测新位置；探测失败按不可用处理（docs/06 §5.3、§7.3）。
        let availability = match self.probe.probe_location(&root, &relative_path).await {
            Ok(result) if result.exists => LocationAvailability::Available,
            _ => LocationAvailability::Unavailable,
        };
        let now = current_timestamp_iso();
        let updated = self
            .assets
            .relocate_location(&location.id, &root_id, &relative_path, availability, &now)
            .await?;
        let all = self.assets.list_locations(&location.asset_id).await?;
        let derived = AssetStorageStatus::derive(
            &all.iter()
                .map(|l| l.availability_status)
                .collect::<Vec<_>>(),
        );
        self.assets
            .update_storage_status(&location.asset_id, derived)
            .await?;
        self.audit(
            "asset.relocate",
            "asset_location",
            &updated.id,
            json!({
                "storage_root_id": root_id,
                "availability_status": availability.as_str(),
                "asset_storage_status": derived.as_str(),
            }),
            trace,
        )
        .await?;
        Ok(updated)
    }

    /// 素材引用计数（删除前引用检查）。
    pub async fn asset_references(
        &self,
        asset_id: &str,
        trace: &TraceId,
    ) -> Result<AssetReferences, AppError> {
        self.assets
            .find_by_id(asset_id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;
        self.assets.reference_summary(asset_id).await
    }

    /// 永久删除素材记录：存在项目 / 镜头引用时拒绝；被引用素材不能静默删除。
    /// 物理文件清理与数据库记录删除分别管理，本命令只移除数据库侧记录（docs/02 §16.3、
    /// docs/06 §7.3）。
    pub async fn delete_asset(&self, asset_id: &str, trace: &TraceId) -> Result<(), AppError> {
        let asset = self
            .assets
            .find_by_id(asset_id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;
        let references = self.assets.reference_summary(asset_id).await?;
        if references.has_reference() {
            return Err(AppError::new(
                ErrorCode::CONFLICT,
                "素材已被其他内容引用，不能删除",
                Some(json!({ "references": references })),
                trace.clone(),
            ));
        }
        self.assets.delete_asset(asset_id).await?;
        self.audit(
            "asset.delete",
            "asset",
            asset_id,
            json!({ "file_name": asset.file_name }),
            trace,
        )
        .await?;
        Ok(())
    }

    /// 建立项目 ↔ 素材关联（素材必须存在；重复关联由唯一约束映射 `CONFLICT`）。
    pub async fn add_project_asset(
        &self,
        input: ProjectAssetInput,
        trace: &TraceId,
    ) -> Result<ProjectAssetLink, AppError> {
        let project_id = require_text("project_id", &input.project_id, NAME_MAX, trace)?;
        let asset_id = require_text("asset_id", &input.asset_id, NAME_MAX, trace)?;
        let asset = self
            .assets
            .find_by_id(&asset_id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;

        let usage_type = optional_text("usage_type", input.usage_type, trace)?
            .unwrap_or_else(|| DEFAULT_USAGE_TYPE.to_owned());
        let description = optional_text("description", input.description, trace)?;
        let now = current_timestamp_iso();
        let link = ProjectAssetLink {
            id: new_uuid(),
            project_id,
            asset_id: asset.id.clone(),
            usage_type,
            description,
            created_at: now,
        };
        self.assets.add_project_link(&link).await?;

        self.audit(
            "project_asset.add",
            "project_asset",
            &link.id,
            json!({
                "project_id": link.project_id,
                "asset_id": link.asset_id,
                "usage_type": link.usage_type,
            }),
            trace,
        )
        .await?;
        Ok(link)
    }

    /// 移除项目 ↔ 素材关联；素材仍被镜头引用时拒绝（`CONFLICT`）；关联不存在返回 `NOT_FOUND`。
    pub async fn remove_project_asset(
        &self,
        input: RemoveProjectAssetInput,
        trace: &TraceId,
    ) -> Result<(), AppError> {
        let project_id = require_text("project_id", &input.project_id, NAME_MAX, trace)?;
        let asset_id = require_text("asset_id", &input.asset_id, NAME_MAX, trace)?;
        let asset = self
            .assets
            .find_by_id(&asset_id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;

        let references = self.assets.reference_summary(&asset_id).await?;
        if references.shot_count > 0 {
            return Err(AppError::new(
                ErrorCode::CONFLICT,
                "素材已被镜头引用，不能移出项目",
                Some(json!({ "references": references })),
                trace.clone(),
            ));
        }

        let affected = self
            .assets
            .remove_project_link(&project_id, &asset_id)
            .await?;
        if affected == 0 {
            return Err(AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()));
        }

        self.audit(
            "project_asset.remove",
            "project_asset",
            &asset.id,
            json!({ "project_id": project_id }),
            trace,
        )
        .await?;
        Ok(())
    }
}

/// 去空白后非空才保留，否则落库为空（适配 `Option::and_then`）。
fn trimmed_nonempty(value: String) -> Option<String> {
    let v = value.trim().to_owned();
    if v.is_empty() {
        None
    } else {
        Some(v)
    }
}

fn require_text(field: &str, value: &str, max: usize, trace: &TraceId) -> Result<String, AppError> {
    let trimmed = value.trim().to_owned();
    if trimmed.is_empty() {
        return Err(AppError::new(
            ErrorCode::VALIDATION_FAILED,
            "不能为空",
            Some(json!({ "field": field })),
            trace.clone(),
        ));
    }
    if trimmed.chars().count() > max {
        return Err(AppError::new(
            ErrorCode::VALIDATION_FAILED,
            format!("长度不能超过 {max} 字符"),
            Some(json!({ "field": field })),
            trace.clone(),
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
                require_text(field, &trimmed, NAME_MAX, trace).map(Some)
            }
        }
        None => Ok(None),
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
