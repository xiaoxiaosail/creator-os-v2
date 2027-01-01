//! 文案聚合与不可变版本用例服务（docs/04 §5.6；docs/02 CREA-003；docs/05 §7.6；
//! W0 冻结 F2/F4/F6：规范化文档 JSON 入库、后端派生纯文本、入库前校验清洗）。
//!
//! 编排顺序：输入校验 → 加载聚合 → 领域规则（项目归属 / 乐观锁 / 版本不可变）→
//! 仓储端口 → 审计追加（docs/06 §5.3）。本层不写 SQL、不接触运行时；错误口径：
//! 校验失败 `VALIDATION_FAILED`；项目缺失 `PROJECT_NOT_FOUND`；关联版本缺失
//! `NOT_FOUND`；并发修改 `OPTIMISTIC_LOCK_FAILED`（均为 shared 冻结错误码，不新增码）。

use domain::project::ProjectRepository;
use domain::script::{
    Script, ScriptAuditPort, ScriptListQuery, ScriptRepository, ScriptStatus, ScriptVersion,
    ScriptVersionSource,
};
use serde_json::json;
use shared::audit::{ActorType, AuditEntry, OperationStatus};
use shared::error::{AppError, ErrorCode};
use shared::id::new_uuid;
use shared::pagination::{PageResult, ValidatedPage};
use shared::time::current_timestamp_iso;
use shared::trace::TraceId;

use crate::rich_text;

/// 名称类字段最大长度。
const NAME_MAX: usize = 100;
/// 可选文本字段最大长度。
const TEXT_MAX: usize = 500;
/// 标签单项最大长度。
const HASHTAG_MAX: usize = 100;

// ---------------------------------------------------------------------------
// 入参
// ---------------------------------------------------------------------------

/// 创建文案入参（同时写入版本 1；五个富文本段均为规范化文档 JSON 字符串）。
#[derive(Debug, Clone)]
pub struct CreateScriptInput {
    pub project_id: String,
    pub title: String,
    pub opening: String,
    pub body: String,
    pub ending: String,
    pub call_to_action: String,
    pub publish_caption: String,
    pub hashtags: Vec<String>,
    pub change_summary: Option<String>,
    pub version_source: ScriptVersionSource,
}

/// 追加文案版本入参（标题等可选字段缺省沿用当前版本；富文本段为规范化文档 JSON）。
#[derive(Debug, Clone)]
pub struct AddScriptVersionInput {
    pub script_id: String,
    pub expected_revision: i64,
    pub title: Option<String>,
    pub opening: String,
    pub body: String,
    pub ending: String,
    pub call_to_action: String,
    pub publish_caption: String,
    pub hashtags: Vec<String>,
    pub change_summary: Option<String>,
    pub version_source: ScriptVersionSource,
}

/// 从历史版本恢复为新版本入参（docs/05 §7.6：不覆盖历史版本，记录恢复来源）。
#[derive(Debug, Clone)]
pub struct RestoreScriptVersionInput {
    pub id: String,
    pub source_version_id: String,
    pub created_by: Option<String>,
}

// ---------------------------------------------------------------------------
// 服务
// ---------------------------------------------------------------------------

/// 文案聚合根 + 不可变版本用例服务。
pub struct ScriptService<Repo, Project, Audit> {
    scripts: Repo,
    projects: Project,
    audit: Audit,
}

impl<Repo, Project, Audit> ScriptService<Repo, Project, Audit>
where
    Repo: ScriptRepository,
    Project: ProjectRepository,
    Audit: ScriptAuditPort,
{
    /// 以仓储端口与审计端口构造服务。
    pub fn new(scripts: Repo, projects: Project, audit: Audit) -> Self {
        Self {
            scripts,
            projects,
            audit,
        }
    }

    /// 创建文案（同时写入版本 1；项目必须存在）。
    pub async fn create(
        &self,
        input: CreateScriptInput,
        trace: &TraceId,
    ) -> Result<Script, AppError> {
        let project_id = require_text("project_id", &input.project_id, NAME_MAX, trace)?;
        let title = require_text("title", &input.title, NAME_MAX, trace)?;
        self.projects
            .find_by_id(&project_id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::PROJECT_NOT_FOUND, trace.clone()))?;

        let opening = normalize_rich(&input.opening, trace)?;
        let body = normalize_rich(&input.body, trace)?;
        let ending = normalize_rich(&input.ending, trace)?;
        let call_to_action = normalize_rich(&input.call_to_action, trace)?;
        let publish_caption = normalize_rich(&input.publish_caption, trace)?;
        let plain_text = join_plain(&[
            &opening.1,
            &body.1,
            &ending.1,
            &call_to_action.1,
            &publish_caption.1,
        ]);
        let hashtags_json = normalize_hashtags(input.hashtags, trace)?;

        let now = current_timestamp_iso();
        let script = Script {
            id: new_uuid(),
            project_id,
            title: title.clone(),
            current_version_id: None,
            script_status: ScriptStatus::Draft,
            revision: 1,
            created_at: now.clone(),
            updated_at: now,
        };
        self.scripts.create(&script).await?;

        let version = ScriptVersion {
            id: new_uuid(),
            script_id: script.id.clone(),
            version_number: 1,
            title: title.clone(),
            opening: opening.0,
            body: body.0,
            ending: ending.0,
            call_to_action: call_to_action.0,
            publish_caption: publish_caption.0,
            plain_text,
            hashtags_json,
            version_source: input.version_source,
            change_summary: optional_text("change_summary", input.change_summary, trace)?,
            restored_from_version_id: None,
            created_by: None,
            created_at: current_timestamp_iso(),
        };
        self.scripts.add_version(&version).await?;

        let mut linked = script.clone();
        linked.current_version_id = Some(version.id.clone());
        self.scripts.update_script(&linked, 1).await?;

        self.record(
            "script.create",
            &linked.id,
            None,
            Some(script_snapshot(&linked, Some(&version))),
            trace,
        )
        .await?;

        Ok(linked)
    }

    /// 按 id 读取文案聚合根。
    pub async fn get(&self, id: &str, trace: &TraceId) -> Result<Script, AppError> {
        let id = require_text("id", id, NAME_MAX, trace)?;
        self.scripts
            .find_by_id(&id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))
    }

    /// 分页查询文案。
    pub async fn list(
        &self,
        query: &ScriptListQuery,
        page: &ValidatedPage,
    ) -> Result<PageResult<Script>, AppError> {
        self.scripts.list(query, page).await
    }

    /// 追加新版本（标题等可选字段缺省沿用当前版本；乐观锁校验聚合根 revision）。
    pub async fn add_version(
        &self,
        input: AddScriptVersionInput,
        trace: &TraceId,
    ) -> Result<ScriptVersion, AppError> {
        let script_id = require_text("script_id", &input.script_id, NAME_MAX, trace)?;
        if input.expected_revision < 1 {
            return Err(validation_failed(
                "expected_revision",
                "版本号必须 ≥ 1",
                trace,
            ));
        }
        let existing = self
            .scripts
            .find_by_id(&script_id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;

        let title = match input.title {
            Some(title) => require_text("title", &title, NAME_MAX, trace)?,
            None => existing.title.clone(),
        };
        let opening = normalize_rich(&input.opening, trace)?;
        let body = normalize_rich(&input.body, trace)?;
        let ending = normalize_rich(&input.ending, trace)?;
        let call_to_action = normalize_rich(&input.call_to_action, trace)?;
        let publish_caption = normalize_rich(&input.publish_caption, trace)?;
        let plain_text = join_plain(&[
            &opening.1,
            &body.1,
            &ending.1,
            &call_to_action.1,
            &publish_caption.1,
        ]);
        let hashtags_json = normalize_hashtags(input.hashtags, trace)?;

        let next_number = self.scripts.next_version_number(&existing.id).await?;
        let version = ScriptVersion {
            id: new_uuid(),
            script_id: existing.id.clone(),
            version_number: next_number,
            title,
            opening: opening.0,
            body: body.0,
            ending: ending.0,
            call_to_action: call_to_action.0,
            publish_caption: publish_caption.0,
            plain_text,
            hashtags_json,
            version_source: input.version_source,
            change_summary: optional_text("change_summary", input.change_summary, trace)?,
            restored_from_version_id: None,
            created_by: None,
            created_at: current_timestamp_iso(),
        };
        self.scripts.add_version(&version).await?;

        let mut linked = existing.clone();
        linked.current_version_id = Some(version.id.clone());
        linked.revision += 1;
        linked.updated_at = current_timestamp_iso();
        let updated = self
            .scripts
            .update_script(&linked, input.expected_revision)
            .await?;
        if updated == 0 {
            return Err(AppError::from_code(
                ErrorCode::OPTIMISTIC_LOCK_FAILED,
                trace.clone(),
            ));
        }

        self.record(
            "script.version_create",
            &linked.id,
            Some(script_snapshot(&existing, None)),
            Some(script_snapshot(&linked, Some(&version))),
            trace,
        )
        .await?;

        Ok(version)
    }

    /// 按版本 id 读取版本（服务层只读；不经过聚合根归属校验）。
    pub async fn find_version(
        &self,
        version_id: &str,
        trace: &TraceId,
    ) -> Result<Option<ScriptVersion>, AppError> {
        let version_id = require_text("version_id", version_id, NAME_MAX, trace)?;
        self.scripts.find_version(&version_id).await
    }

    /// 按聚合根列出全部历史版本（版本号升序）。
    pub async fn list_versions(&self, script_id: &str) -> Result<Vec<ScriptVersion>, AppError> {
        self.scripts.list_versions(script_id).await
    }

    /// 对比两个版本（均须属于同一文案；返回源 / 目标版本，只读不写）。
    pub async fn compare(
        &self,
        script_id: &str,
        source_version_id: &str,
        target_version_id: &str,
        trace: &TraceId,
    ) -> Result<(ScriptVersion, ScriptVersion), AppError> {
        let script_id = require_text("script_id", script_id, NAME_MAX, trace)?;
        let source_version_id =
            require_text("source_version_id", source_version_id, NAME_MAX, trace)?;
        let target_version_id =
            require_text("target_version_id", target_version_id, NAME_MAX, trace)?;

        self.scripts
            .find_by_id(&script_id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;
        let source = self
            .scripts
            .find_version(&source_version_id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;
        let target = self
            .scripts
            .find_version(&target_version_id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;

        if source.script_id != script_id || target.script_id != script_id {
            return Err(AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()));
        }

        Ok((source, target))
    }

    /// 从历史版本恢复为新版本（复制源版本内容、版本号递增、记录恢复来源；历史版本不覆盖）。
    pub async fn restore_version(
        &self,
        input: RestoreScriptVersionInput,
        trace: &TraceId,
    ) -> Result<ScriptVersion, AppError> {
        let id = require_text("id", &input.id, NAME_MAX, trace)?;
        let source_version_id = require_text(
            "source_version_id",
            &input.source_version_id,
            NAME_MAX,
            trace,
        )?;

        let script = self
            .scripts
            .find_by_id(&id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;
        let source = self
            .scripts
            .find_version(&source_version_id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;
        if source.script_id != script.id {
            return Err(AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()));
        }

        let next_number = self.scripts.next_version_number(&script.id).await?;
        let restored = ScriptVersion {
            id: new_uuid(),
            script_id: script.id.clone(),
            version_number: next_number,
            title: source.title.clone(),
            opening: source.opening.clone(),
            body: source.body.clone(),
            ending: source.ending.clone(),
            call_to_action: source.call_to_action.clone(),
            publish_caption: source.publish_caption.clone(),
            plain_text: source.plain_text.clone(),
            hashtags_json: source.hashtags_json.clone(),
            version_source: ScriptVersionSource::Restore,
            change_summary: None,
            restored_from_version_id: Some(source.id.clone()),
            created_by: optional_text("created_by", input.created_by, trace)?,
            created_at: current_timestamp_iso(),
        };
        self.scripts.add_version(&restored).await?;

        let mut linked = script.clone();
        linked.current_version_id = Some(restored.id.clone());
        linked.revision += 1;
        linked.updated_at = current_timestamp_iso();
        let updated = self.scripts.update_script(&linked, script.revision).await?;
        if updated == 0 {
            return Err(AppError::from_code(
                ErrorCode::OPTIMISTIC_LOCK_FAILED,
                trace.clone(),
            ));
        }

        self.record(
            "script.version_restore",
            &linked.id,
            Some(script_snapshot(&script, None)),
            Some(script_snapshot(&linked, Some(&restored))),
            trace,
        )
        .await?;

        Ok(restored)
    }

    async fn record(
        &self,
        action: &str,
        resource_id: &str,
        before: Option<serde_json::Value>,
        after: Option<serde_json::Value>,
        trace: &TraceId,
    ) -> Result<(), AppError> {
        self.audit
            .record(
                AuditEntry::new(
                    ActorType::User,
                    action,
                    "script",
                    OperationStatus::Success,
                    before,
                    after,
                )
                .with_resource_id(resource_id)
                .with_trace_id(trace.as_str()),
            )
            .await
    }
}

// ---------------------------------------------------------------------------
// 校验与快照辅助
// ---------------------------------------------------------------------------

/// 校验并规范化单个富文本段；返回 `(规范化文档 JSON, 派生纯文本)`。
fn normalize_rich(raw: &str, trace: &TraceId) -> Result<(String, String), AppError> {
    let doc = rich_text::validate_document(raw, trace)?;
    let doc_json = match &doc {
        Some(value) => serde_json::to_string(value)
            .map_err(|_| AppError::from_code(ErrorCode::INTERNAL_ERROR, trace.clone()))?,
        None => String::new(),
    };
    let plain_text = rich_text::derive_plain_text(doc.as_ref());
    Ok((doc_json, plain_text))
}

/// 合并各段纯文本为版本级纯文本（跳过空段，段间换行）。
fn join_plain(parts: &[&str]) -> String {
    parts
        .iter()
        .filter(|part| !part.is_empty())
        .copied()
        .collect::<Vec<_>>()
        .join("\n")
}

/// 清洗并序列化标签数组；返回 JSON 数组字符串。
fn normalize_hashtags(tags: Vec<String>, trace: &TraceId) -> Result<String, AppError> {
    let mut cleaned: Vec<String> = Vec::new();
    for tag in tags {
        let trimmed = tag.trim().to_owned();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed.chars().count() > HASHTAG_MAX {
            return Err(validation_failed(
                "hashtags",
                &format!("标签长度不能超过 {HASHTAG_MAX} 字符"),
                trace,
            ));
        }
        cleaned.push(trimmed);
    }
    serde_json::to_string(&cleaned)
        .map_err(|_| AppError::from_code(ErrorCode::INTERNAL_ERROR, trace.clone()))
}

fn script_snapshot(script: &Script, version: Option<&ScriptVersion>) -> serde_json::Value {
    let mut value = json!({
        "id": script.id,
        "project_id": script.project_id,
        "title": script.title,
        "current_version_id": script.current_version_id,
        "script_status": script.script_status.as_str(),
        "revision": script.revision,
    });
    if let Some(version) = version {
        value["version_number"] = json!(version.version_number);
        value["version_source"] = json!(version.version_source.as_str());
        value["restored_from_version_id"] = json!(version.restored_from_version_id);
    }
    value
}

fn require_text(field: &str, value: &str, max: usize, trace: &TraceId) -> Result<String, AppError> {
    let trimmed = value.trim().to_owned();
    if trimmed.is_empty() {
        return Err(validation_failed(field, "不能为空", trace));
    }
    if trimmed.chars().count() > max {
        return Err(validation_failed(
            field,
            &format!("长度不能超过 {max} 字符"),
            trace,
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
                require_text(field, &trimmed, TEXT_MAX, trace).map(Some)
            }
        }
        None => Ok(None),
    }
}

fn validation_failed(field: &str, reason: &str, trace: &TraceId) -> AppError {
    AppError::new(
        ErrorCode::VALIDATION_FAILED,
        reason,
        Some(json!({ "field": field })),
        trace.clone(),
    )
}
