//! 文案域 IPC 命令（docs/17 §5.3：script_list / script_get / script_create /
//! script_version_create / script_version_get / script_version_list /
//! script_version_compare / script_version_restore）。
//!
//! 命令层只做：反序列化 → 取调用上下文 → 调 application 服务 → 转 DTO；业务规则、
//! 富文本校验与错误码由服务层返回，错误统一走 [`AppError`] 信封。

use application::{AddScriptVersionInput, CreateScriptInput, RestoreScriptVersionInput};
use domain::script::{ScriptListQuery, ScriptVersionSource};
use serde::Deserialize;
use shared::error::{AppError, ErrorCode};
use shared::pagination::{PageRequest, PageResult, SortOrder};
use shared::trace::TraceId;
use specta::Type;

use crate::state::resolve_script_handles;

// ---------------------------------------------------------------------------
// DTO
// ---------------------------------------------------------------------------

/// 文案聚合根 DTO（摘要；详情携带当前版本号与派生纯文本）。
#[derive(Debug, Clone, serde::Serialize, Type)]
pub struct ScriptDto {
    pub id: String,
    pub project_id: String,
    pub title: String,
    pub current_version_id: Option<String>,
    pub script_status: String,
    pub revision: i32,
    pub version_number: Option<i32>,
    pub plain_text: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

/// 文案不可变版本 DTO。
#[derive(Debug, Clone, serde::Serialize, Type)]
pub struct ScriptVersionDto {
    pub id: String,
    pub script_id: String,
    pub version_number: i32,
    pub title: String,
    pub opening: String,
    pub body: String,
    pub ending: String,
    pub call_to_action: String,
    pub publish_caption: String,
    pub plain_text: String,
    pub hashtags: Vec<String>,
    pub version_source: String,
    pub change_summary: Option<String>,
    pub restored_from_version_id: Option<String>,
    pub created_by: Option<String>,
    pub created_at: String,
}

/// 版本对比结果 DTO（源 / 目标版本；只读，不写库）。
#[derive(Debug, Clone, serde::Serialize, Type)]
pub struct CompareScriptVersionDto {
    pub script_id: String,
    pub source: ScriptVersionDto,
    pub target: ScriptVersionDto,
}

// ---------------------------------------------------------------------------
// 入参
// ---------------------------------------------------------------------------

/// 创建文案入参（同时写入版本 1；五个富文本段为规范化文档 JSON 字符串）。
#[derive(Debug, Deserialize, Type)]
pub struct CreateScriptPayload {
    pub project_id: String,
    pub title: String,
    pub opening: String,
    pub body: String,
    pub ending: String,
    pub call_to_action: String,
    pub publish_caption: String,
    pub hashtags: Option<Vec<String>>,
    pub change_summary: Option<String>,
    pub version_source: Option<String>,
}

/// 追加版本入参。
#[derive(Debug, Deserialize, Type)]
pub struct AddScriptVersionPayload {
    pub script_id: String,
    pub expected_revision: i32,
    pub title: Option<String>,
    pub opening: String,
    pub body: String,
    pub ending: String,
    pub call_to_action: String,
    pub publish_caption: String,
    pub hashtags: Option<Vec<String>>,
    pub change_summary: Option<String>,
    pub version_source: Option<String>,
}

/// 版本对比入参。
#[derive(Debug, Deserialize, Type)]
pub struct CompareScriptVersionPayload {
    pub script_id: String,
    pub source_version_id: String,
    pub target_version_id: String,
}

/// 恢复为新版本入参。
#[derive(Debug, Deserialize, Type)]
pub struct RestoreScriptVersionPayload {
    pub id: String,
    pub source_version_id: String,
    pub created_by: Option<String>,
}

/// 文案列表查询。
#[derive(Debug, Deserialize, Type)]
pub struct ListScriptsQuery {
    pub project_id: Option<String>,
    pub page: Option<u32>,
    pub page_size: Option<u32>,
    pub sort_by: Option<String>,
    pub sort_order: Option<SortOrder>,
}

// ---------------------------------------------------------------------------
// 映射辅助
// ---------------------------------------------------------------------------

fn script_dto(
    script: domain::script::Script,
    version: Option<domain::script::ScriptVersion>,
) -> ScriptDto {
    let version_number = version
        .as_ref()
        .map(|v| i32::try_from(v.version_number).unwrap_or(i32::MAX));
    let plain_text = version.map(|v| v.plain_text);
    ScriptDto {
        id: script.id,
        project_id: script.project_id,
        title: script.title,
        current_version_id: script.current_version_id,
        script_status: script.script_status.as_str().to_owned(),
        revision: i32::try_from(script.revision).unwrap_or(i32::MAX),
        version_number,
        plain_text,
        created_at: script.created_at,
        updated_at: script.updated_at,
    }
}

fn version_dto(version: domain::script::ScriptVersion) -> ScriptVersionDto {
    ScriptVersionDto {
        id: version.id,
        script_id: version.script_id,
        version_number: i32::try_from(version.version_number).unwrap_or(i32::MAX),
        title: version.title,
        opening: version.opening,
        body: version.body,
        ending: version.ending,
        call_to_action: version.call_to_action,
        publish_caption: version.publish_caption,
        plain_text: version.plain_text,
        hashtags: parse_hashtags(&version.hashtags_json),
        version_source: version.version_source.as_str().to_owned(),
        change_summary: version.change_summary,
        restored_from_version_id: version.restored_from_version_id,
        created_by: version.created_by,
        created_at: version.created_at,
    }
}

fn parse_hashtags(json: &str) -> Vec<String> {
    serde_json::from_str(json).unwrap_or_default()
}

fn parse_version_source(
    raw: Option<String>,
    trace: &TraceId,
) -> Result<ScriptVersionSource, AppError> {
    match raw {
        Some(value) => ScriptVersionSource::from_code(value.trim()).ok_or_else(|| {
            validation_failed(
                "version_source",
                "版本来源必须为 manual / ai / restore",
                trace,
            )
        }),
        None => Ok(ScriptVersionSource::Manual),
    }
}

fn validation_failed(field: &str, reason: &str, trace: &TraceId) -> AppError {
    AppError::new(
        ErrorCode::VALIDATION_FAILED,
        reason,
        Some(serde_json::json!({ "field": field })),
        trace.clone(),
    )
}

// ---------------------------------------------------------------------------
// 文案聚合根命令
// ---------------------------------------------------------------------------

/// 分页查询文案。
#[tauri::command]
pub async fn script_list(
    state: tauri::State<'_, crate::state::AppState>,
    query: ListScriptsQuery,
) -> Result<PageResult<ScriptDto>, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_script_handles(&state, &trace)?;
    let page = PageRequest {
        page: query.page,
        page_size: query.page_size,
        sort_by: query.sort_by,
        sort_order: query.sort_order,
    }
    .validated(&trace)?;

    let result = handles
        .script
        .list(
            &ScriptListQuery {
                project_id: query.project_id,
            },
            &page,
        )
        .await?;

    Ok(PageResult {
        items: result
            .items
            .into_iter()
            .map(|script| script_dto(script, None))
            .collect(),
        total: result.total,
        page: result.page,
        page_size: result.page_size,
    })
}

/// 按 id 读取文案（携带当前版本号与派生纯文本）。
#[tauri::command]
pub async fn script_get(
    state: tauri::State<'_, crate::state::AppState>,
    id: String,
) -> Result<ScriptDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_script_handles(&state, &trace)?;
    let script = handles.script.get(&id, &trace).await?;
    let version = match script.current_version_id.as_deref() {
        Some(version_id) => handles.script.find_version(version_id, &trace).await?,
        None => None,
    };
    Ok(script_dto(script, version))
}

/// 创建文案（同时写入版本 1）。
#[tauri::command]
pub async fn script_create(
    state: tauri::State<'_, crate::state::AppState>,
    payload: CreateScriptPayload,
) -> Result<ScriptDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_script_handles(&state, &trace)?;
    let source = parse_version_source(payload.version_source, &trace)?;
    let script = handles
        .script
        .create(
            CreateScriptInput {
                project_id: payload.project_id,
                title: payload.title,
                opening: payload.opening,
                body: payload.body,
                ending: payload.ending,
                call_to_action: payload.call_to_action,
                publish_caption: payload.publish_caption,
                hashtags: payload.hashtags.unwrap_or_default(),
                change_summary: payload.change_summary,
                version_source: source,
            },
            &trace,
        )
        .await?;
    let version = match script.current_version_id.as_deref() {
        Some(version_id) => handles.script.find_version(version_id, &trace).await?,
        None => None,
    };
    Ok(script_dto(script, version))
}

// ---------------------------------------------------------------------------
// 版本命令
// ---------------------------------------------------------------------------

/// 追加新版本（历史版本永不覆盖）。
#[tauri::command]
pub async fn script_version_create(
    state: tauri::State<'_, crate::state::AppState>,
    payload: AddScriptVersionPayload,
) -> Result<ScriptVersionDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_script_handles(&state, &trace)?;
    let source = parse_version_source(payload.version_source, &trace)?;
    let version = handles
        .script
        .add_version(
            AddScriptVersionInput {
                script_id: payload.script_id,
                expected_revision: i64::from(payload.expected_revision),
                title: payload.title,
                opening: payload.opening,
                body: payload.body,
                ending: payload.ending,
                call_to_action: payload.call_to_action,
                publish_caption: payload.publish_caption,
                hashtags: payload.hashtags.unwrap_or_default(),
                change_summary: payload.change_summary,
                version_source: source,
            },
            &trace,
        )
        .await?;
    Ok(version_dto(version))
}

/// 按版本 id 读取版本。
#[tauri::command]
pub async fn script_version_get(
    state: tauri::State<'_, crate::state::AppState>,
    version_id: String,
) -> Result<ScriptVersionDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_script_handles(&state, &trace)?;
    let version = handles
        .script
        .find_version(&version_id, &trace)
        .await?
        .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;
    Ok(version_dto(version))
}

/// 按文案列出全部历史版本（版本号升序）。
#[tauri::command]
pub async fn script_version_list(
    state: tauri::State<'_, crate::state::AppState>,
    script_id: String,
) -> Result<Vec<ScriptVersionDto>, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_script_handles(&state, &trace)?;
    let versions = handles.script.list_versions(&script_id).await?;
    Ok(versions.into_iter().map(version_dto).collect())
}

/// 对比两个版本（均须属于同一文案；只读不写）。
#[tauri::command]
pub async fn script_version_compare(
    state: tauri::State<'_, crate::state::AppState>,
    payload: CompareScriptVersionPayload,
) -> Result<CompareScriptVersionDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_script_handles(&state, &trace)?;
    let (source, target) = handles
        .script
        .compare(
            &payload.script_id,
            &payload.source_version_id,
            &payload.target_version_id,
            &trace,
        )
        .await?;
    Ok(CompareScriptVersionDto {
        script_id: source.script_id.clone(),
        source: version_dto(source),
        target: version_dto(target),
    })
}

/// 从历史版本恢复为新版本（复制源版本内容，记录恢复来源；历史版本不覆盖）。
#[tauri::command]
pub async fn script_version_restore(
    state: tauri::State<'_, crate::state::AppState>,
    payload: RestoreScriptVersionPayload,
) -> Result<ScriptVersionDto, AppError> {
    let trace = TraceId::generate();
    let handles = resolve_script_handles(&state, &trace)?;
    let restored = handles
        .script
        .restore_version(
            RestoreScriptVersionInput {
                id: payload.id,
                source_version_id: payload.source_version_id,
                created_by: payload.created_by,
            },
            &trace,
        )
        .await?;
    Ok(version_dto(restored))
}
