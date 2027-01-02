//! 存储根与素材 IPC 命令（docs/17 §5.3；W0 裁决 W0-2027-01-01-W2-04）。
//!
//! 命令层只做：反序列化 → 取调用上下文 → 调 application 服务 → 转 DTO；
//! 业务规则与错误码由服务层返回，错误统一走 `AppError` 信封。

use application::{
    parse_media_type, parse_storage_status, parse_storage_type, ProjectAssetInput,
    RemoveProjectAssetInput,
};
use domain::asset::AssetListQuery;
use domain::asset_import::{ImportJob, ImportListQuery, ImportStatus};
use serde::{Deserialize, Serialize};
use shared::error::{AppError, ErrorCode};
use shared::pagination::{PageRequest, PageResult};
use shared::trace::TraceId;
use specta::Type;

use crate::state::{resolve_asset_handles, AssetHandles};

fn i32_bound(value: i64) -> i32 {
    i32::try_from(value).unwrap_or(i32::MAX)
}

/// 存储根 DTO（字段与 docs/04 §5.4 storage_roots 同名 snake_case）。
#[derive(Debug, Clone, Serialize, Type)]
pub struct StorageRootDto {
    pub id: String,
    pub storage_name: String,
    pub storage_type: String,
    pub root_path: String,
    pub priority: i32,
    pub status: String,
    pub last_checked_at: Option<String>,
    pub last_error: Option<String>,
    pub capabilities_json: Option<String>,
    pub is_default: bool,
    pub created_at: String,
    pub updated_at: String,
}

impl From<domain::asset::StorageRoot> for StorageRootDto {
    fn from(root: domain::asset::StorageRoot) -> Self {
        Self {
            id: root.id,
            storage_name: root.storage_name,
            storage_type: root.storage_type.as_str().to_owned(),
            root_path: root.root_path,
            priority: root.priority,
            status: root.status.as_str().to_owned(),
            last_checked_at: root.last_checked_at,
            last_error: root.last_error,
            capabilities_json: root.capabilities_json,
            is_default: root.is_default,
            created_at: root.created_at,
            updated_at: root.updated_at,
        }
    }
}

/// 素材 DTO（字段与 docs/04 §5.4 assets 同名 snake_case）。
#[derive(Debug, Clone, Serialize, Type)]
pub struct AssetDto {
    pub id: String,
    pub file_name: String,
    pub original_file_name: String,
    pub file_extension: Option<String>,
    pub mime_type: Option<String>,
    pub file_size: i32,
    pub sha256: Option<String>,
    pub media_type: String,
    pub duration_ms: Option<i32>,
    pub width: Option<i32>,
    pub height: Option<i32>,
    pub storage_status: String,
    pub archived_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

impl From<domain::asset::Asset> for AssetDto {
    fn from(asset: domain::asset::Asset) -> Self {
        Self {
            id: asset.id,
            file_name: asset.file_name,
            original_file_name: asset.original_file_name,
            file_extension: asset.file_extension,
            mime_type: asset.mime_type,
            file_size: i32_bound(asset.file_size),
            sha256: asset.sha256,
            media_type: asset.media_type.as_str().to_owned(),
            duration_ms: asset.duration_ms.map(i32_bound),
            width: asset.width,
            height: asset.height,
            storage_status: asset.storage_status.as_str().to_owned(),
            archived_at: asset.archived_at,
            created_at: asset.created_at,
            updated_at: asset.updated_at,
        }
    }
}

/// 标签 DTO（docs/04 V1.2.9 tags）。
#[derive(Debug, Clone, Serialize, Type)]
pub struct TagDto {
    pub id: String,
    pub tag_code: String,
    pub tag_name: String,
    pub tag_category: Option<String>,
    pub description: Option<String>,
    pub status: String,
    pub created_at: String,
    pub updated_at: String,
}

impl From<domain::asset::Tag> for TagDto {
    fn from(tag: domain::asset::Tag) -> Self {
        Self {
            id: tag.id,
            tag_code: tag.tag_code,
            tag_name: tag.tag_name,
            tag_category: tag.tag_category,
            description: tag.description,
            status: tag.status.as_str().to_owned(),
            created_at: tag.created_at,
            updated_at: tag.updated_at,
        }
    }
}

/// 素材 + 标签聚合返回。
#[derive(Debug, Clone, Serialize, Type)]
pub struct AssetWithTagsDto {
    #[serde(flatten)]
    pub asset: AssetDto,
    pub tags: Vec<TagDto>,
}

/// 物理位置 DTO（字段与 docs/04 §5.4 asset_locations 同名 snake_case）。
#[derive(Debug, Clone, Serialize, Type)]
pub struct AssetLocationDto {
    pub id: String,
    pub asset_id: String,
    pub storage_root_id: String,
    pub relative_path: String,
    pub availability_status: String,
    pub last_checked_at: Option<String>,
    pub created_at: String,
}

impl From<domain::asset::AssetLocation> for AssetLocationDto {
    fn from(loc: domain::asset::AssetLocation) -> Self {
        Self {
            id: loc.id,
            asset_id: loc.asset_id,
            storage_root_id: loc.storage_root_id,
            relative_path: loc.relative_path,
            availability_status: loc.availability_status.as_str().to_owned(),
            last_checked_at: loc.last_checked_at,
            created_at: loc.created_at,
        }
    }
}

/// 素材引用计数 DTO（删除前引用检查；docs/02 §16.3、docs/06 §7.3）。
#[derive(Debug, Clone, Serialize, Type)]
pub struct AssetReferencesDto {
    pub project_count: i32,
    pub shot_count: i32,
}

impl From<domain::asset::AssetReferences> for AssetReferencesDto {
    fn from(value: domain::asset::AssetReferences) -> Self {
        Self {
            project_count: i32_bound(value.project_count),
            shot_count: i32_bound(value.shot_count),
        }
    }
}

/// 项目 ↔ 素材关联 DTO（W0 裁决 W0-2027-01-02-04 §二）。
#[derive(Debug, Clone, Serialize, Type)]
pub struct ProjectAssetDto {
    pub id: String,
    pub project_id: String,
    pub asset_id: String,
    pub usage_type: String,
    pub description: Option<String>,
    pub created_at: String,
}

// ---------------------------------------------------------------------------
// 入参
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize, Type)]
pub struct ListStorageRootsQuery {
    pub page: Option<u32>,
    pub page_size: Option<u32>,
    pub sort_by: Option<String>,
    pub sort_order: Option<shared::pagination::SortOrder>,
}

#[derive(Debug, Deserialize, Type)]
pub struct CreateStorageRootPayload {
    pub storage_name: String,
    pub storage_type: String,
    pub root_path: String,
    pub priority: Option<i32>,
    pub is_default: Option<bool>,
    pub capabilities_json: Option<String>,
}

#[derive(Debug, Deserialize, Type)]
pub struct UpdateStorageRootPayload {
    pub id: String,
    pub storage_name: Option<String>,
    pub storage_type: Option<String>,
    pub root_path: Option<String>,
    pub priority: Option<i32>,
    pub is_default: Option<bool>,
    pub capabilities_json: Option<String>,
}

#[derive(Debug, Deserialize, Type)]
pub struct IdPayload {
    pub id: String,
}

#[derive(Debug, Deserialize, Type)]
pub struct AssetIdPayload {
    pub asset_id: String,
}

/// 项目 ↔ 素材关联入参。
#[derive(Debug, Deserialize, Type)]
pub struct ProjectAssetPayload {
    pub project_id: String,
    pub asset_id: String,
    pub usage_type: Option<String>,
    pub description: Option<String>,
}

/// 移除项目 ↔ 素材关联入参。
#[derive(Debug, Deserialize, Type)]
pub struct RemoveProjectAssetPayload {
    pub project_id: String,
    pub asset_id: String,
}

#[derive(Debug, Deserialize, Type)]
pub struct AssetLocationIdPayload {
    pub asset_location_id: String,
}

#[derive(Debug, Deserialize, Type)]
pub struct ListAssetsQuery {
    pub page: Option<u32>,
    pub page_size: Option<u32>,
    pub sort_by: Option<String>,
    pub sort_order: Option<shared::pagination::SortOrder>,
    pub keyword: Option<String>,
    pub media_type: Option<String>,
    pub storage_status: Option<String>,
    pub tag_id: Option<String>,
    pub project_id: Option<String>,
}

#[derive(Debug, Deserialize, Type)]
pub struct UpdateAssetTagsPayload {
    pub asset_id: String,
    pub tag_ids: Vec<String>,
}

#[derive(Debug, Deserialize, Type)]
pub struct CreateTagPayload {
    pub tag_name: String,
    pub tag_code: Option<String>,
    pub tag_category: Option<String>,
    pub description: Option<String>,
}

#[derive(Debug, Deserialize, Type)]
pub struct UpdateTagPayload {
    pub id: String,
    pub tag_name: Option<String>,
    pub tag_category: Option<String>,
    pub description: Option<String>,
}

#[derive(Debug, Deserialize, Type)]
pub struct RelocateLocationPayload {
    pub asset_location_id: String,
    pub storage_root_id: Option<String>,
    pub relative_path: String,
}

fn handles<'a>(
    state: &'a tauri::State<'_, crate::state::AppState>,
    trace: &TraceId,
) -> Result<&'a AssetHandles, AppError> {
    resolve_asset_handles(state, trace)
}

/// 存储根分页列表（`storage_root_list`）。
#[tauri::command]
pub async fn storage_root_list(
    state: tauri::State<'_, crate::state::AppState>,
    query: ListStorageRootsQuery,
) -> Result<PageResult<StorageRootDto>, AppError> {
    let trace = TraceId::generate();
    let handles = handles(&state, &trace)?;
    let page = PageRequest {
        page: query.page,
        page_size: query.page_size,
        sort_by: query.sort_by,
        sort_order: query.sort_order,
    }
    .validated(&trace)?;
    let result = handles.asset.list_storage_roots(&page, &trace).await?;
    Ok(PageResult {
        items: result.items.into_iter().map(StorageRootDto::from).collect(),
        total: result.total,
        page: result.page,
        page_size: result.page_size,
    })
}

/// 创建存储根（`storage_root_create`）。
#[tauri::command]
pub async fn storage_root_create(
    state: tauri::State<'_, crate::state::AppState>,
    payload: CreateStorageRootPayload,
) -> Result<StorageRootDto, AppError> {
    let trace = TraceId::generate();
    let handles = handles(&state, &trace)?;
    let root = handles
        .asset
        .create_storage_root(
            payload.storage_name,
            parse_storage_type(&payload.storage_type, &trace)?,
            payload.root_path,
            payload.priority.unwrap_or(0),
            payload.is_default.unwrap_or(false),
            payload.capabilities_json,
            &trace,
        )
        .await?;
    Ok(StorageRootDto::from(root))
}

/// 更新存储根（`storage_root_update`）。
#[tauri::command]
pub async fn storage_root_update(
    state: tauri::State<'_, crate::state::AppState>,
    payload: UpdateStorageRootPayload,
) -> Result<StorageRootDto, AppError> {
    let trace = TraceId::generate();
    let handles = handles(&state, &trace)?;
    let storage_type = payload
        .storage_type
        .as_deref()
        .map(|v| parse_storage_type(v, &trace))
        .transpose()?;
    let root = handles
        .asset
        .update_storage_root(
            &payload.id,
            payload.storage_name,
            storage_type,
            payload.root_path,
            payload.priority,
            payload.is_default,
            payload.capabilities_json,
            &trace,
        )
        .await?;
    Ok(StorageRootDto::from(root))
}

/// 存储根连接测试（`storage_root_test`；成功 online，失败 offline + last_error）。
#[tauri::command]
pub async fn storage_root_test(
    state: tauri::State<'_, crate::state::AppState>,
    payload: IdPayload,
) -> Result<StorageRootDto, AppError> {
    let trace = TraceId::generate();
    let handles = handles(&state, &trace)?;
    let root = handles.asset.test_storage_root(&payload.id, &trace).await?;
    Ok(StorageRootDto::from(root))
}

/// 素材分页列表（`asset_list`）。
#[tauri::command]
pub async fn asset_list(
    state: tauri::State<'_, crate::state::AppState>,
    query: ListAssetsQuery,
) -> Result<PageResult<AssetDto>, AppError> {
    let trace = TraceId::generate();
    let handles = handles(&state, &trace)?;
    let page = PageRequest {
        page: query.page,
        page_size: query.page_size,
        sort_by: query.sort_by,
        sort_order: query.sort_order,
    }
    .validated(&trace)?;
    let media_type = query
        .media_type
        .as_deref()
        .map(|v| parse_media_type(v, &trace))
        .transpose()?;
    let storage_status = query
        .storage_status
        .as_deref()
        .map(|v| parse_storage_status(v, &trace))
        .transpose()?;
    let result = handles
        .asset
        .list_assets(
            &AssetListQuery {
                keyword: query.keyword,
                media_type,
                storage_status,
                tag_id: query.tag_id,
                project_id: query.project_id,
            },
            &page,
            &trace,
        )
        .await?;
    Ok(PageResult {
        items: result.items.into_iter().map(AssetDto::from).collect(),
        total: result.total,
        page: result.page,
        page_size: result.page_size,
    })
}

/// 素材详情（`asset_get`）。
#[tauri::command]
pub async fn asset_get(
    state: tauri::State<'_, crate::state::AppState>,
    payload: IdPayload,
) -> Result<AssetWithTagsDto, AppError> {
    let trace = TraceId::generate();
    let handles = handles(&state, &trace)?;
    let (asset, tags) = handles.asset.get_asset(&payload.id, &trace).await?;
    Ok(AssetWithTagsDto {
        asset: AssetDto::from(asset),
        tags: tags.into_iter().map(TagDto::from).collect(),
    })
}

/// 整体替换素材标签（`asset_update_tags`）。
#[tauri::command]
pub async fn asset_update_tags(
    state: tauri::State<'_, crate::state::AppState>,
    payload: UpdateAssetTagsPayload,
) -> Result<AssetWithTagsDto, AppError> {
    let trace = TraceId::generate();
    let handles = handles(&state, &trace)?;
    let (asset, tags) = handles
        .asset
        .update_asset_tags(&payload.asset_id, &payload.tag_ids, &trace)
        .await?;
    Ok(AssetWithTagsDto {
        asset: AssetDto::from(asset),
        tags: tags.into_iter().map(TagDto::from).collect(),
    })
}

/// 归档素材（`asset_archive`；不物理删除）。
#[tauri::command]
pub async fn asset_archive(
    state: tauri::State<'_, crate::state::AppState>,
    payload: IdPayload,
) -> Result<AssetDto, AppError> {
    let trace = TraceId::generate();
    let handles = handles(&state, &trace)?;
    let asset = handles.asset.archive_asset(&payload.id, &trace).await?;
    Ok(AssetDto::from(asset))
}

/// 查看物理位置列表（`asset_location_list`）。
#[tauri::command]
pub async fn asset_location_list(
    state: tauri::State<'_, crate::state::AppState>,
    payload: AssetIdPayload,
) -> Result<Vec<AssetLocationDto>, AppError> {
    let trace = TraceId::generate();
    let handles = handles(&state, &trace)?;
    let locations = handles
        .asset
        .list_asset_locations(&payload.asset_id, &trace)
        .await?;
    Ok(locations.into_iter().map(AssetLocationDto::from).collect())
}

/// 校验物理位置与哈希并联动资产状态（`asset_verify`）。
#[tauri::command]
pub async fn asset_verify(
    state: tauri::State<'_, crate::state::AppState>,
    payload: AssetLocationIdPayload,
) -> Result<AssetLocationDto, AppError> {
    let trace = TraceId::generate();
    let handles = handles(&state, &trace)?;
    let location = handles
        .asset
        .verify_asset_location(&payload.asset_location_id, &trace)
        .await?;
    Ok(AssetLocationDto::from(location))
}

// ---------------------------------------------------------------------------
// 标签字典 / 引用检查 / 重定位 / 删除（W2-06）
// ---------------------------------------------------------------------------

/// 标签字典列表（`tag_list`）。
#[tauri::command]
pub async fn tag_list(
    state: tauri::State<'_, crate::state::AppState>,
) -> Result<Vec<TagDto>, AppError> {
    let trace = TraceId::generate();
    let handles = handles(&state, &trace)?;
    let tags = handles.asset.list_tags().await?;
    Ok(tags.into_iter().map(TagDto::from).collect())
}

/// 新建标签（`tag_create`）。
#[tauri::command]
pub async fn tag_create(
    state: tauri::State<'_, crate::state::AppState>,
    payload: CreateTagPayload,
) -> Result<TagDto, AppError> {
    let trace = TraceId::generate();
    let handles = handles(&state, &trace)?;
    let tag = handles
        .asset
        .create_tag(
            payload.tag_name,
            payload.tag_code,
            payload.tag_category,
            payload.description,
            &trace,
        )
        .await?;
    Ok(TagDto::from(tag))
}

/// 更新标签（`tag_update`）。
#[tauri::command]
pub async fn tag_update(
    state: tauri::State<'_, crate::state::AppState>,
    payload: UpdateTagPayload,
) -> Result<TagDto, AppError> {
    let trace = TraceId::generate();
    let handles = handles(&state, &trace)?;
    let tag = handles
        .asset
        .update_tag(
            &payload.id,
            payload.tag_name,
            payload.tag_category,
            payload.description,
            &trace,
        )
        .await?;
    Ok(TagDto::from(tag))
}

/// 归档标签（`tag_archive`；软删除）。
#[tauri::command]
pub async fn tag_archive(
    state: tauri::State<'_, crate::state::AppState>,
    payload: IdPayload,
) -> Result<TagDto, AppError> {
    let trace = TraceId::generate();
    let handles = handles(&state, &trace)?;
    let tag = handles.asset.archive_tag(&payload.id, &trace).await?;
    Ok(TagDto::from(tag))
}

/// 素材引用计数（`asset_references`；删除前引用检查）。
#[tauri::command]
pub async fn asset_references(
    state: tauri::State<'_, crate::state::AppState>,
    payload: AssetIdPayload,
) -> Result<AssetReferencesDto, AppError> {
    let trace = TraceId::generate();
    let handles = handles(&state, &trace)?;
    let references = handles
        .asset
        .asset_references(&payload.asset_id, &trace)
        .await?;
    Ok(AssetReferencesDto::from(references))
}

/// 永久删除素材（`asset_delete`；存在项目 / 镜头引用时拒绝）。
#[tauri::command]
pub async fn asset_delete(
    state: tauri::State<'_, crate::state::AppState>,
    payload: AssetIdPayload,
) -> Result<(), AppError> {
    let trace = TraceId::generate();
    let handles = handles(&state, &trace)?;
    handles
        .asset
        .delete_asset(&payload.asset_id, &trace)
        .await?;
    Ok(())
}

/// 把素材关联到项目（`project_asset_add`；重复关联由唯一约束返回冲突码）。
#[tauri::command]
pub async fn project_asset_add(
    state: tauri::State<'_, crate::state::AppState>,
    payload: ProjectAssetPayload,
) -> Result<ProjectAssetDto, AppError> {
    let trace = TraceId::generate();
    let handles = handles(&state, &trace)?;
    let input = ProjectAssetInput {
        project_id: payload.project_id,
        asset_id: payload.asset_id,
        usage_type: payload.usage_type,
        description: payload.description,
    };
    let link = handles.asset.add_project_asset(input, &trace).await?;
    Ok(ProjectAssetDto {
        id: link.id,
        project_id: link.project_id,
        asset_id: link.asset_id,
        usage_type: link.usage_type,
        description: link.description,
        created_at: link.created_at,
    })
}

/// 移出项目关联（`project_asset_remove`；素材仍被镜头引用时拒绝，关联不存在返回未找到）。
#[tauri::command]
pub async fn project_asset_remove(
    state: tauri::State<'_, crate::state::AppState>,
    payload: RemoveProjectAssetPayload,
) -> Result<(), AppError> {
    let trace = TraceId::generate();
    let handles = handles(&state, &trace)?;
    let input = RemoveProjectAssetInput {
        project_id: payload.project_id,
        asset_id: payload.asset_id,
    };
    handles.asset.remove_project_asset(input, &trace).await?;
    Ok(())
}

/// 重新定位物理位置（`asset_relocate`）。
#[tauri::command]
pub async fn asset_relocate(
    state: tauri::State<'_, crate::state::AppState>,
    payload: RelocateLocationPayload,
) -> Result<AssetLocationDto, AppError> {
    let trace = TraceId::generate();
    let handles = handles(&state, &trace)?;
    let location = handles
        .asset
        .relocate_location(
            &payload.asset_location_id,
            payload.storage_root_id,
            payload.relative_path,
            &trace,
        )
        .await?;
    Ok(AssetLocationDto::from(location))
}

// ---------------------------------------------------------------------------
// 素材导入任务（W2-05；docs/17 §5.3 `asset_import_start`、§7 长任务）
// ---------------------------------------------------------------------------

/// 导入任务 DTO（字段与 docs/04 §5.4 `file_import_jobs` 同名 snake_case）。
#[derive(Debug, Clone, Serialize, Type)]
pub struct ImportJobDto {
    pub id: String,
    pub source_path: String,
    pub target_storage_id: String,
    pub asset_id: Option<String>,
    pub status: String,
    pub progress: i32,
    pub original_file_name: String,
    pub file_name: Option<String>,
    pub file_extension: Option<String>,
    pub mime_type: Option<String>,
    pub file_size: Option<i32>,
    pub sha256: Option<String>,
    pub media_type: Option<String>,
    pub thumbnail_relative_path: Option<String>,
    pub thumbnail_status: Option<String>,
    pub error_message: Option<String>,
    pub error_code: Option<String>,
    pub attempt_count: i32,
    pub created_at: String,
    pub completed_at: Option<String>,
    pub updated_at: String,
}

impl From<ImportJob> for ImportJobDto {
    fn from(job: ImportJob) -> Self {
        Self {
            id: job.id,
            source_path: job.source_path,
            target_storage_id: job.target_storage_id,
            asset_id: job.asset_id,
            status: job.status.as_str().to_owned(),
            progress: job.progress,
            original_file_name: job.original_file_name,
            file_name: job.file_name,
            file_extension: job.file_extension,
            mime_type: job.mime_type,
            file_size: job.file_size.map(i32_bound),
            sha256: job.sha256,
            media_type: job.media_type.map(|m| m.as_str().to_owned()),
            thumbnail_relative_path: job.thumbnail_relative_path,
            thumbnail_status: job.thumbnail_status,
            error_message: job.error_message,
            error_code: job.error_code,
            attempt_count: job.attempt_count,
            created_at: job.created_at,
            completed_at: job.completed_at,
            updated_at: job.updated_at,
        }
    }
}

#[derive(Debug, Deserialize, Type)]
pub struct StartImportPayload {
    pub target_storage_id: String,
    pub source_path: String,
    pub media_type: Option<String>,
}

#[derive(Debug, Deserialize, Type)]
pub struct ListImportJobsQuery {
    pub page: Option<u32>,
    pub page_size: Option<u32>,
    pub sort_by: Option<String>,
    pub sort_order: Option<shared::pagination::SortOrder>,
    pub status: Option<String>,
}

fn parse_import_status(value: &str, trace: &TraceId) -> Result<ImportStatus, AppError> {
    ImportStatus::from_code(value)
        .ok_or_else(|| AppError::from_code(ErrorCode::VALIDATION_FAILED, trace.clone()))
}

/// 启动文件导入（`asset_import_start`）：预检 → 复制 → 校验 → 完成；P0 同步执行并返回最终任务记录。
#[tauri::command]
pub async fn asset_import_start(
    state: tauri::State<'_, crate::state::AppState>,
    payload: StartImportPayload,
) -> Result<ImportJobDto, AppError> {
    let trace = TraceId::generate();
    let handles = handles(&state, &trace)?;
    let media_type = payload
        .media_type
        .as_deref()
        .map(|v| parse_media_type(v, &trace))
        .transpose()?;
    let job = handles
        .import
        .start_import(
            &payload.target_storage_id,
            &payload.source_path,
            media_type,
            &trace,
        )
        .await?;
    // 内容哈希重复时预检即复用已有素材并置为完成，不再走复制 / 校验链路。
    let executed = if job.status == ImportStatus::Completed {
        job
    } else {
        handles.import.execute_import(&job.id, &trace).await?
    };
    Ok(ImportJobDto::from(executed))
}

/// 导入任务分页列表（`asset_import_list`）。
#[tauri::command]
pub async fn asset_import_list(
    state: tauri::State<'_, crate::state::AppState>,
    query: ListImportJobsQuery,
) -> Result<PageResult<ImportJobDto>, AppError> {
    let trace = TraceId::generate();
    let handles = handles(&state, &trace)?;
    let page = PageRequest {
        page: query.page,
        page_size: query.page_size,
        sort_by: query.sort_by,
        sort_order: query.sort_order,
    }
    .validated(&trace)?;
    let status = query
        .status
        .as_deref()
        .map(|v| parse_import_status(v, &trace))
        .transpose()?;
    let result = handles
        .import
        .list_imports(&ImportListQuery { status }, &page)
        .await?;
    Ok(PageResult {
        items: result.items.into_iter().map(ImportJobDto::from).collect(),
        total: result.total,
        page: result.page,
        page_size: result.page_size,
    })
}

/// 导入任务详情（`asset_import_get`）。
#[tauri::command]
pub async fn asset_import_get(
    state: tauri::State<'_, crate::state::AppState>,
    payload: IdPayload,
) -> Result<ImportJobDto, AppError> {
    let trace = TraceId::generate();
    let handles = handles(&state, &trace)?;
    let job = handles.import.get_import(&payload.id, &trace).await?;
    Ok(ImportJobDto::from(job))
}

/// 取消导入（`asset_import_cancel`）。
#[tauri::command]
pub async fn asset_import_cancel(
    state: tauri::State<'_, crate::state::AppState>,
    payload: IdPayload,
) -> Result<ImportJobDto, AppError> {
    let trace = TraceId::generate();
    let handles = handles(&state, &trace)?;
    let job = handles.import.cancel_import(&payload.id, &trace).await?;
    Ok(ImportJobDto::from(job))
}

/// 失败任务重试（`asset_import_retry`）。
#[tauri::command]
pub async fn asset_import_retry(
    state: tauri::State<'_, crate::state::AppState>,
    payload: IdPayload,
) -> Result<ImportJobDto, AppError> {
    let trace = TraceId::generate();
    let handles = handles(&state, &trace)?;
    let job = handles.import.retry_import(&payload.id, &trace).await?;
    Ok(ImportJobDto::from(job))
}
