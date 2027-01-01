//! 文案目标的产出物写回适配器（W2 公开服务委托；docs/12 §5.1；docs/05 §8.8）。
//!
//! P0 仅支持 `script` 目标类型：把产出物引用中的规范化文档 JSON 段落经
//! [`ScriptService`] 追加为不可变新版本（`version_source = ai`），不覆盖历史版本。
//! 其余目标类型返回 `VALIDATION_FAILED`，待对应内容域应用服务就绪后扩展；
//! 本适配器只做引用到 W2 入参的薄翻译，不实现内容域业务规则。

use domain::project::ProjectRepository;
use domain::script::{ScriptAuditPort, ScriptRepository, ScriptVersionSource};
use domain::writeback::{
    ArtifactWritebackPort, WritebackOutcome, WritebackPayload, WritebackTarget,
};
use serde_json::Value;
use shared::error::{AppError, ErrorCode};
use shared::trace::TraceId;

use crate::script_service::{AddScriptVersionInput, ScriptService};

/// 文案写回适配器：内部持有 W2 文案应用服务。
pub struct ScriptWritebackAdapter<Repo, Project, Audit> {
    scripts: ScriptService<Repo, Project, Audit>,
}

impl<Repo, Project, Audit> ScriptWritebackAdapter<Repo, Project, Audit> {
    /// 以 W2 文案应用服务构造适配器。
    pub fn new(scripts: ScriptService<Repo, Project, Audit>) -> Self {
        Self { scripts }
    }
}

impl<Repo, Project, Audit> ArtifactWritebackPort for ScriptWritebackAdapter<Repo, Project, Audit>
where
    Repo: ScriptRepository + Send + Sync,
    Project: ProjectRepository + Send + Sync,
    Audit: ScriptAuditPort + Send + Sync,
{
    async fn read_current_revision(
        &self,
        object_type: &str,
        object_id: &str,
    ) -> Result<Option<i64>, AppError> {
        if object_type != "script" {
            return Ok(None);
        }
        let trace = TraceId::generate();
        match self.scripts.get(object_id, &trace).await {
            Ok(script) => Ok(Some(script.revision)),
            Err(err) if err.code == ErrorCode::NOT_FOUND.code => Ok(None),
            Err(err) => Err(err),
        }
    }

    async fn create_version(
        &self,
        target: &WritebackTarget,
        payload: &WritebackPayload,
    ) -> Result<WritebackOutcome, AppError> {
        let trace = TraceId::generate();
        if target.object_type != "script" {
            return Err(validation_failed(
                "target_object_type",
                "暂不支持该目标类型写回",
                &trace,
            ));
        }

        let reference: Value = serde_json::from_str(&payload.artifact_reference).map_err(|_| {
            validation_failed("artifact_reference", "产出物引用不是合法 JSON", &trace)
        })?;

        let hashtags = reference
            .get("hashtags")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| item.as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default();
        let change_summary = reference
            .get("change_summary")
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .map(str::to_owned);

        let version = self
            .scripts
            .add_version(
                AddScriptVersionInput {
                    script_id: target.object_id.clone(),
                    expected_revision: target.baseline_revision.ok_or_else(|| {
                        validation_failed("artifact_version", "缺少基准版本号", &trace)
                    })?,
                    title: reference
                        .get("title")
                        .and_then(Value::as_str)
                        .filter(|s| !s.trim().is_empty())
                        .map(str::to_owned),
                    opening: segment(&reference, "opening"),
                    body: segment(&reference, "body"),
                    ending: segment(&reference, "ending"),
                    call_to_action: segment(&reference, "call_to_action"),
                    publish_caption: segment(&reference, "publish_caption"),
                    hashtags,
                    change_summary,
                    version_source: ScriptVersionSource::Ai,
                },
                &trace,
            )
            .await?;

        Ok(WritebackOutcome {
            target_object_type: "script".to_owned(),
            target_object_id: target.object_id.clone(),
            new_version_id: version.id,
            new_version_number: version.version_number,
        })
    }
}

/// 从引用 JSON 取一个文档段落；缺省为空文档（W2 服务端按空文档规范化）。
fn segment(reference: &Value, key: &str) -> String {
    reference
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

fn validation_failed(field: &str, message: &str, trace: &TraceId) -> AppError {
    AppError::new(
        ErrorCode::VALIDATION_FAILED,
        message,
        Some(serde_json::json!({ "field": field })),
        trace.clone(),
    )
}
