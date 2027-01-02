//! 分镜域 IPC 命令（docs/17 §5.3：storyboard_list / storyboard_get / storyboard_create /
//! storyboard_version_create / storyboard_shot_list / storyboard_shot_update；本卡补齐镜头
//! 增删改 / 排序 / 素材关联命令，命名与冻结表不冲突）。
//!
//! 命令层只做：反序列化 → 取调用上下文 → 调 application 服务 → 转 DTO；业务规则、
//! 校验与错误码由服务层返回，错误统一走 [`AppError`] 信封。

use application::{
    AddShotInput, CreateStoryboardInput, DeleteShotInput, LinkAssetInput,
    NewStoryboardVersionInput, ReorderShotsInput, ShotAssetInput, ShotDraft, StoryboardService,
    UpdateShotInput,
};
use domain::project::ProjectRepository;
use domain::script::ScriptRepository;
use domain::storyboard::{
    ShotAsset, StoryboardAuditPort, StoryboardRepository, StoryboardShot, StoryboardVersion,
    StoryboardVersionListQuery,
};
use serde::Deserialize;
use shared::error::AppError;
use shared::pagination::{PageRequest, PageResult, SortOrder};
use shared::trace::TraceId;
use specta::Type;

use crate::state::resolve_storyboard_handles;

/// i64 落库值收敛到前端安全的 i32；越界回退为最大值（与既有命令层口径一致）。
fn i32_bound(value: i64) -> i32 {
    i32::try_from(value).unwrap_or(i32::MAX)
}

// ---------------------------------------------------------------------------
// DTO
// ---------------------------------------------------------------------------

/// 镜头-素材关联 DTO。
#[derive(Debug, Clone, serde::Serialize, Type)]
pub struct ShotAssetDto {
    pub id: String,
    pub shot_id: String,
    pub asset_id: String,
    pub usage_type: String,
    pub created_at: String,
}

/// 镜头 DTO。
#[derive(Debug, Clone, serde::Serialize, Type)]
pub struct StoryboardShotDto {
    pub id: String,
    pub storyboard_version_id: String,
    pub shot_number: i32,
    pub duration_ms: Option<i32>,
    pub shot_size: Option<String>,
    pub camera_movement: Option<String>,
    pub visual_description: String,
    pub voiceover: Option<String>,
    pub subtitle: Option<String>,
    pub audio_notes: Option<String>,
    pub location: Option<String>,
    pub production_notes: Option<String>,
    pub assets: Vec<ShotAssetDto>,
}

/// 分镜版本 DTO（详情携带镜头；列表摘要镜头为空）。
#[derive(Debug, Clone, serde::Serialize, Type)]
pub struct StoryboardVersionDto {
    pub id: String,
    pub project_id: String,
    pub script_version_id: String,
    pub version_number: i32,
    pub revision: i32,
    pub total_duration_ms: Option<i32>,
    pub storyboard_status: String,
    pub restored_from_version_id: Option<String>,
    pub created_by: Option<String>,
    pub created_at: String,
    pub shots: Vec<StoryboardShotDto>,
}

// ---------------------------------------------------------------------------
// 入参
// ---------------------------------------------------------------------------

/// 镜头素材关联入参。
#[derive(Debug, Deserialize, Type)]
pub struct ShotAssetPayload {
    pub asset_id: String,
    pub usage_type: Option<String>,
}

/// 镜头草稿入参。
#[derive(Debug, Deserialize, Type)]
pub struct ShotPayload {
    pub shot_number: i32,
    pub duration_ms: Option<i32>,
    pub shot_size: Option<String>,
    pub camera_movement: Option<String>,
    pub visual_description: String,
    pub voiceover: Option<String>,
    pub subtitle: Option<String>,
    pub audio_notes: Option<String>,
    pub location: Option<String>,
    pub production_notes: Option<String>,
    pub assets: Option<Vec<ShotAssetPayload>>,
}

/// 创建分镜入参（绑定真实文案版本，同时写入首个版本及其镜头）。
#[derive(Debug, Deserialize, Type)]
pub struct CreateStoryboardPayload {
    pub project_id: String,
    pub script_version_id: String,
    pub created_by: Option<String>,
    pub shots: Option<Vec<ShotPayload>>,
}

/// 追加分镜版本入参（可选基于历史版本复制镜头）。
#[derive(Debug, Deserialize, Type)]
pub struct NewStoryboardVersionPayload {
    pub project_id: String,
    pub source_version_id: Option<String>,
    pub created_by: Option<String>,
    pub shots: Option<Vec<ShotPayload>>,
}

/// 追加镜头入参。
#[derive(Debug, Deserialize, Type)]
pub struct AddShotPayload {
    pub storyboard_version_id: String,
    pub shot_number: i32,
    pub duration_ms: Option<i32>,
    pub shot_size: Option<String>,
    pub camera_movement: Option<String>,
    pub visual_description: String,
    pub voiceover: Option<String>,
    pub subtitle: Option<String>,
    pub audio_notes: Option<String>,
    pub location: Option<String>,
    pub production_notes: Option<String>,
    pub assets: Option<Vec<ShotAssetPayload>>,
}

/// 镜头更新入参；`Option<Option<T>>` 区分“未传”与“置空”；`expected_revision` 为版本级乐观锁。
#[derive(Debug, Deserialize, Type)]
pub struct UpdateShotPayload {
    pub id: String,
    pub expected_revision: i32,
    pub duration_ms: Option<Option<i32>>,
    pub shot_size: Option<Option<String>>,
    pub camera_movement: Option<Option<String>>,
    pub visual_description: Option<String>,
    pub voiceover: Option<Option<String>>,
    pub subtitle: Option<Option<String>>,
    pub audio_notes: Option<Option<String>>,
    pub location: Option<Option<String>>,
    pub production_notes: Option<Option<String>>,
}

/// 镜头删除入参（携带版本级乐观锁期望版本号）。
#[derive(Debug, Deserialize, Type)]
pub struct DeleteShotPayload {
    pub id: String,
    pub expected_revision: i32,
}

/// 镜头重排入参（携带版本级乐观锁期望版本号）。
#[derive(Debug, Deserialize, Type)]
pub struct ReorderShotsPayload {
    pub storyboard_version_id: String,
    pub expected_revision: i32,
    pub shot_ids: Vec<String>,
}

/// 镜头-素材关联写入入参。
#[derive(Debug, Deserialize, Type)]
pub struct LinkAssetPayload {
    pub shot_id: String,
    pub asset_id: String,
    pub usage_type: Option<String>,
}

/// 分镜版本列表查询。
#[derive(Debug, Deserialize, Type)]
pub struct ListStoryboardsQuery {
    pub project_id: Option<String>,
    pub page: Option<u32>,
    pub page_size: Option<u32>,
    pub sort_by: Option<String>,
    pub sort_order: Option<SortOrder>,
}

// ---------------------------------------------------------------------------
// 映射辅助
// ---------------------------------------------------------------------------

fn draft_from_payload(payload: ShotPayload) -> ShotDraft {
    ShotDraft {
        shot_number: i64::from(payload.shot_number),
        duration_ms: payload.duration_ms.map(i64::from),
        shot_size: payload.shot_size,
        camera_movement: payload.camera_movement,
        visual_description: payload.visual_description,
        voiceover: payload.voiceover,
        subtitle: payload.subtitle,
        audio_notes: payload.audio_notes,
        location: payload.location,
        production_notes: payload.production_notes,
        assets: payload
            .assets
            .unwrap_or_default()
            .into_iter()
            .map(|a| ShotAssetInput {
                asset_id: a.asset_id,
                usage_type: a.usage_type,
            })
            .collect(),
    }
}

fn asset_dto(asset: ShotAsset) -> ShotAssetDto {
    ShotAssetDto {
        id: asset.id,
        shot_id: asset.shot_id,
        asset_id: asset.asset_id,
        usage_type: asset.usage_type,
        created_at: asset.created_at,
    }
}

// ---------------------------------------------------------------------------
// 分镜版本命令
// ---------------------------------------------------------------------------

/// 分页查询分镜版本（可按项目过滤；版本号倒序）。
#[tauri::command]
pub async fn storyboard_list(
    state: tauri::State<'_, crate::state::AppState>,
    query: ListStoryboardsQuery,
) -> Result<PageResult<StoryboardVersionDto>, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_storyboard_handles(&state, &trace)?;
    let page = PageRequest {
        page: query.page,
        page_size: query.page_size,
        sort_by: query.sort_by,
        sort_order: query.sort_order,
    }
    .validated(&trace)?;

    let result = handles
        .storyboard
        .list(
            &StoryboardVersionListQuery {
                project_id: query.project_id,
            },
            &page,
        )
        .await?;

    Ok(PageResult {
        items: result.items.into_iter().map(version_summary_dto).collect(),
        total: result.total,
        page: result.page,
        page_size: result.page_size,
    })
}

/// 按版本 id 读取分镜版本（含镜头与镜头素材，镜头编号升序）。
#[tauri::command]
pub async fn storyboard_get(
    state: tauri::State<'_, crate::state::AppState>,
    version_id: String,
) -> Result<StoryboardVersionDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_storyboard_handles(&state, &trace)?;
    let (version, shots) = handles.storyboard.get_detail(&version_id, &trace).await?;
    let mut dtos = Vec::with_capacity(shots.len());
    for shot in shots {
        dtos.push(shot_with_assets(&handles.storyboard, shot, &trace).await?);
    }
    Ok(version_dto(version, dtos))
}

/// 创建分镜（项目与文案版本必须存在且归属同一项目）。
#[tauri::command]
pub async fn storyboard_create(
    state: tauri::State<'_, crate::state::AppState>,
    payload: CreateStoryboardPayload,
) -> Result<StoryboardVersionDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_storyboard_handles(&state, &trace)?;
    let version = handles
        .storyboard
        .create(
            CreateStoryboardInput {
                project_id: payload.project_id,
                script_version_id: payload.script_version_id,
                created_by: payload.created_by,
                shots: payload
                    .shots
                    .unwrap_or_default()
                    .into_iter()
                    .map(draft_from_payload)
                    .collect(),
            },
            &trace,
        )
        .await?;
    let shots = handles.storyboard.list_shots(&version.id, &trace).await?;
    let mut dtos = Vec::with_capacity(shots.len());
    for shot in shots {
        dtos.push(shot_with_assets(&handles.storyboard, shot, &trace).await?);
    }
    Ok(version_dto(version, dtos))
}

/// 追加新版本（可选基于历史版本复制镜头；历史版本不覆盖，记录恢复来源）。
#[tauri::command]
pub async fn storyboard_version_create(
    state: tauri::State<'_, crate::state::AppState>,
    payload: NewStoryboardVersionPayload,
) -> Result<StoryboardVersionDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_storyboard_handles(&state, &trace)?;
    let version = handles
        .storyboard
        .create_version(
            NewStoryboardVersionInput {
                project_id: payload.project_id,
                source_version_id: payload.source_version_id,
                created_by: payload.created_by,
                shots: payload
                    .shots
                    .unwrap_or_default()
                    .into_iter()
                    .map(draft_from_payload)
                    .collect(),
            },
            &trace,
        )
        .await?;
    let shots = handles.storyboard.list_shots(&version.id, &trace).await?;
    let mut dtos = Vec::with_capacity(shots.len());
    for shot in shots {
        dtos.push(shot_with_assets(&handles.storyboard, shot, &trace).await?);
    }
    Ok(version_dto(version, dtos))
}

// ---------------------------------------------------------------------------
// 镜头命令
// ---------------------------------------------------------------------------

/// 列出某版本镜头（编号升序，含素材）。
#[tauri::command]
pub async fn storyboard_shot_list(
    state: tauri::State<'_, crate::state::AppState>,
    version_id: String,
) -> Result<Vec<StoryboardShotDto>, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_storyboard_handles(&state, &trace)?;
    let shots = handles.storyboard.list_shots(&version_id, &trace).await?;
    let mut dtos = Vec::with_capacity(shots.len());
    for shot in shots {
        dtos.push(shot_with_assets(&handles.storyboard, shot, &trace).await?);
    }
    Ok(dtos)
}

/// 追加一条镜头（含其素材关联）。
#[tauri::command]
pub async fn storyboard_shot_create(
    state: tauri::State<'_, crate::state::AppState>,
    payload: AddShotPayload,
) -> Result<StoryboardShotDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_storyboard_handles(&state, &trace)?;
    let shot = handles
        .storyboard
        .add_shot(
            AddShotInput {
                storyboard_version_id: payload.storyboard_version_id,
                shot_number: i64::from(payload.shot_number),
                duration_ms: payload.duration_ms.map(i64::from),
                shot_size: payload.shot_size,
                camera_movement: payload.camera_movement,
                visual_description: payload.visual_description,
                voiceover: payload.voiceover,
                subtitle: payload.subtitle,
                audio_notes: payload.audio_notes,
                location: payload.location,
                production_notes: payload.production_notes,
                assets: payload
                    .assets
                    .unwrap_or_default()
                    .into_iter()
                    .map(|a| ShotAssetInput {
                        asset_id: a.asset_id,
                        usage_type: a.usage_type,
                    })
                    .collect(),
            },
            &trace,
        )
        .await?;
    let assets = handles.storyboard.list_assets(&shot.id, &trace).await?;
    Ok(shot_dto(shot, assets.into_iter().map(asset_dto).collect()))
}

/// 更新镜头可变字段。
#[tauri::command]
pub async fn storyboard_shot_update(
    state: tauri::State<'_, crate::state::AppState>,
    payload: UpdateShotPayload,
) -> Result<StoryboardShotDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_storyboard_handles(&state, &trace)?;
    let shot = handles
        .storyboard
        .update_shot(
            UpdateShotInput {
                id: payload.id,
                expected_revision: i64::from(payload.expected_revision),
                duration_ms: payload.duration_ms.map(|inner| inner.map(i64::from)),
                shot_size: payload.shot_size,
                camera_movement: payload.camera_movement,
                visual_description: payload.visual_description,
                voiceover: payload.voiceover,
                subtitle: payload.subtitle,
                audio_notes: payload.audio_notes,
                location: payload.location,
                production_notes: payload.production_notes,
            },
            &trace,
        )
        .await?;
    let assets = handles.storyboard.list_assets(&shot.id, &trace).await?;
    Ok(shot_dto(shot, assets.into_iter().map(asset_dto).collect()))
}

/// 删除镜头。
#[tauri::command]
pub async fn storyboard_shot_delete(
    state: tauri::State<'_, crate::state::AppState>,
    payload: DeleteShotPayload,
) -> Result<(), AppError> {
    let trace = TraceId::generate();
    let handles = resolve_storyboard_handles(&state, &trace)?;
    handles
        .storyboard
        .delete_shot(
            DeleteShotInput {
                id: payload.id,
                expected_revision: i64::from(payload.expected_revision),
            },
            &trace,
        )
        .await?;
    Ok(())
}

/// 按给定顺序重排镜头编号。
#[tauri::command]
pub async fn storyboard_shot_reorder(
    state: tauri::State<'_, crate::state::AppState>,
    payload: ReorderShotsPayload,
) -> Result<(), AppError> {
    let trace = TraceId::generate();
    let handles = resolve_storyboard_handles(&state, &trace)?;
    handles
        .storyboard
        .reorder_shots(
            ReorderShotsInput {
                storyboard_version_id: payload.storyboard_version_id,
                expected_revision: i64::from(payload.expected_revision),
                shot_ids: payload.shot_ids,
            },
            &trace,
        )
        .await?;
    Ok(())
}

// ---------------------------------------------------------------------------
// 镜头素材命令
// ---------------------------------------------------------------------------

/// 建立镜头-素材关联。
#[tauri::command]
pub async fn storyboard_shot_asset_add(
    state: tauri::State<'_, crate::state::AppState>,
    payload: LinkAssetPayload,
) -> Result<ShotAssetDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_storyboard_handles(&state, &trace)?;
    let link = handles
        .storyboard
        .add_asset(
            LinkAssetInput {
                shot_id: payload.shot_id,
                asset_id: payload.asset_id,
                usage_type: payload.usage_type,
            },
            &trace,
        )
        .await?;
    Ok(asset_dto(link))
}

/// 列出镜头关联素材。
#[tauri::command]
pub async fn storyboard_shot_asset_list(
    state: tauri::State<'_, crate::state::AppState>,
    shot_id: String,
) -> Result<Vec<ShotAssetDto>, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_storyboard_handles(&state, &trace)?;
    let assets = handles.storyboard.list_assets(&shot_id, &trace).await?;
    Ok(assets.into_iter().map(asset_dto).collect())
}

/// 删除镜头-素材关联。
#[tauri::command]
pub async fn storyboard_shot_asset_remove(
    state: tauri::State<'_, crate::state::AppState>,
    id: String,
) -> Result<(), AppError> {
    let trace = TraceId::generate();
    let handles = resolve_storyboard_handles(&state, &trace)?;
    handles.storyboard.remove_asset(&id, &trace).await?;
    Ok(())
}

// ---------------------------------------------------------------------------
// DTO 组装
// ---------------------------------------------------------------------------

async fn shot_with_assets<R, P, S, A>(
    service: &StoryboardService<R, P, S, A>,
    shot: StoryboardShot,
    trace: &TraceId,
) -> Result<StoryboardShotDto, AppError>
where
    R: StoryboardRepository,
    P: ProjectRepository,
    S: ScriptRepository,
    A: StoryboardAuditPort,
{
    let assets = service.list_assets(&shot.id, trace).await?;
    Ok(shot_dto(shot, assets.into_iter().map(asset_dto).collect()))
}

fn shot_dto(shot: StoryboardShot, assets: Vec<ShotAssetDto>) -> StoryboardShotDto {
    StoryboardShotDto {
        id: shot.id,
        storyboard_version_id: shot.storyboard_version_id,
        shot_number: i32_bound(shot.shot_number),
        duration_ms: shot.duration_ms.map(i32_bound),
        shot_size: shot.shot_size,
        camera_movement: shot.camera_movement,
        visual_description: shot.visual_description,
        voiceover: shot.voiceover,
        subtitle: shot.subtitle,
        audio_notes: shot.audio_notes,
        location: shot.location,
        production_notes: shot.production_notes,
        assets,
    }
}

fn version_summary_dto(version: StoryboardVersion) -> StoryboardVersionDto {
    version_dto(version, Vec::new())
}

fn version_dto(version: StoryboardVersion, shots: Vec<StoryboardShotDto>) -> StoryboardVersionDto {
    StoryboardVersionDto {
        id: version.id,
        project_id: version.project_id,
        script_version_id: version.script_version_id,
        version_number: i32_bound(version.version_number),
        revision: i32_bound(version.revision),
        total_duration_ms: version.total_duration_ms.map(i32_bound),
        storyboard_status: version.storyboard_status.as_str().to_owned(),
        restored_from_version_id: version.restored_from_version_id,
        created_by: version.created_by,
        created_at: version.created_at,
        shots,
    }
}
