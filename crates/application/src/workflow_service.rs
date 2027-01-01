//! 工作流定义与运行实例用例服务（docs/10 §2、§4、§5；docs/06 §9.4）。
//!
//! P0 范围：播种 6 个内置工作流定义、创建 / 查询 / 取消运行实例、步骤运行状态
//! 持久化编排。AI / 审批 / 人工步骤的具体执行与上下文交接归 W3-02 / W3-03 /
//! W3-14；本服务不复制内容域业务规则，不直接改业务表。

use domain::repository::{
    NewWorkflowRun, SeedWorkflowDefinition, WorkflowDefinitionRecord, WorkflowDefinitionRepository,
    WorkflowRunRecord, WorkflowRunRepository,
};
use domain::status::WorkflowRunStatus;
use serde_json::{json, Value};
use shared::error::{AppError, ErrorCode};
use shared::id::new_uuid;
use shared::trace::TraceId;

/// P0 工作流定义版本（docs/10 §4.1）。
const P0_WORKFLOW_VERSION: &str = "1.0.0";

/// 启动一个工作流运行实例入参。
#[derive(Debug, Clone)]
pub struct StartRunInput {
    pub workflow_code: String,
    pub related_project_id: Option<String>,
    pub context_json: Option<String>,
}

/// 工作流用例服务。
pub struct WorkflowService<DefRepo, RunRepo> {
    definitions: DefRepo,
    runs: RunRepo,
}

impl<DefRepo, RunRepo> WorkflowService<DefRepo, RunRepo>
where
    DefRepo: WorkflowDefinitionRepository,
    RunRepo: WorkflowRunRepository,
{
    pub fn new(definitions: DefRepo, runs: RunRepo) -> Self {
        Self { definitions, runs }
    }

    /// 列出全部启用的 P0 工作流定义（缺失定义先幂等播种）。
    pub async fn list_definitions(
        &self,
        _trace: &TraceId,
    ) -> Result<Vec<WorkflowDefinitionRecord>, AppError> {
        self.definitions.seed_if_missing(&p0_catalog()).await?;
        self.definitions.list_enabled().await
    }

    /// 按编码查询启用定义；不存在或已停用返回 `PRECONDITION_FAILED`。
    pub async fn find_definition(
        &self,
        code: &str,
        trace: &TraceId,
    ) -> Result<WorkflowDefinitionRecord, AppError> {
        self.definitions
            .find_enabled_by_code(code)
            .await?
            .ok_or_else(|| {
                AppError::new(
                    ErrorCode::PRECONDITION_FAILED,
                    "工作流定义不存在或未启用",
                    Some(json!({ "workflow_code": code })),
                    trace.clone(),
                )
            })
    }

    /// 创建运行实例：先持久化为 `pending`，再推进到 `running`。
    pub async fn start_run(
        &self,
        input: StartRunInput,
        trace: &TraceId,
    ) -> Result<WorkflowRunRecord, AppError> {
        let definition = self.find_definition(&input.workflow_code, trace).await?;

        let run = self
            .runs
            .create(NewWorkflowRun {
                id: new_uuid(),
                workflow_definition_id: definition.id.clone(),
                related_project_id: input.related_project_id,
                status: WorkflowRunStatus::Pending,
                current_step: None,
                execution_context_json: input.context_json,
            })
            .await?;

        WorkflowRunStatus::Pending
            .transition(WorkflowRunStatus::Running)
            .map_err(|_| AppError::from_code(ErrorCode::WORKFLOW_STATE_INVALID, trace.clone()))?;
        self.runs
            .update_status(&run.id, WorkflowRunStatus::Running)
            .await?;

        self.runs
            .find_by_id(&run.id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))
    }

    /// 按 ID 查询运行实例。
    pub async fn get_run(&self, id: &str, trace: &TraceId) -> Result<WorkflowRunRecord, AppError> {
        self.runs
            .find_by_id(id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))
    }

    /// 列出运行实例（可按项目过滤），最新在前。
    pub async fn list_runs(
        &self,
        related_project_id: Option<&str>,
        limit: u32,
    ) -> Result<Vec<WorkflowRunRecord>, AppError> {
        self.runs.list_runs(related_project_id, limit).await
    }

    /// 取消运行实例：排队 / 运行中 / 等待输入 / 等待审批状态可取消；终态拒绝。
    pub async fn cancel_run(&self, id: &str, trace: &TraceId) -> Result<(), AppError> {
        let run = self
            .runs
            .find_by_id(id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;
        run.status
            .transition(WorkflowRunStatus::Cancelled)
            .map_err(|_| AppError::from_code(ErrorCode::TASK_CANCELLED, trace.clone()))?;
        self.runs
            .update_status(id, WorkflowRunStatus::Cancelled)
            .await
    }
}

/// 构造一个步骤定义节点。
fn step(step_code: &str, name: &str, step_type: &str, depends_on: &[&str]) -> Value {
    json!({
        "step_code": step_code,
        "name": name,
        "step_type": step_type,
        "depends_on": depends_on,
    })
}

/// 6 个 P0 内置工作流定义（docs/10 §4.1 核心步骤；内容域动作由对应 application 服务承接）。
fn p0_catalog() -> Vec<SeedWorkflowDefinition> {
    let definitions: Vec<(&str, &str, Vec<Value>)> = vec![
        (
            "project_pipeline",
            "内容项目生产主流程",
            vec![
                step("confirm_scope", "确认项目范围", "manual", &[]),
                step("research", "选题研究", "ai_task", &["confirm_scope"]),
                step("topic", "选题", "ai_task", &["research"]),
                step("copywriting", "文案", "ai_task", &["topic"]),
                step("storyboard", "分镜", "ai_task", &["copywriting"]),
                step("production", "制作", "background_job", &["storyboard"]),
                step("publish", "发布", "approval", &["production"]),
                step("data_collect", "数据回收", "background_job", &["publish"]),
                step("review", "复盘", "ai_task", &["data_collect"]),
            ],
        ),
        (
            "research_task_flow",
            "研究任务流程",
            vec![
                step("create_task", "创建研究任务", "service", &[]),
                step(
                    "research",
                    "AI 研究 / 人工整理",
                    "ai_task",
                    &["create_task"],
                ),
                step("verify", "核查", "manual", &["research"]),
                step("report_review", "报告审核", "approval", &["verify"]),
                step("complete", "完成", "service", &["report_review"]),
            ],
        ),
        (
            "ai_task_flow",
            "通用 AI 任务流程",
            vec![
                step("create", "创建任务", "service", &[]),
                step("route_wait", "路由 / 等待领取", "ai_task", &["create"]),
                step("execute", "执行", "ai_task", &["route_wait"]),
                step("format_check", "格式校验", "service", &["execute"]),
                step(
                    "artifact_review",
                    "产出物审核",
                    "approval",
                    &["format_check"],
                ),
                step("writeback", "写回", "service", &["artifact_review"]),
            ],
        ),
        (
            "asset_import_flow",
            "文件导入与扫描流程",
            vec![
                step("enqueue", "入队", "background_job", &[]),
                step(
                    "copy_register",
                    "复制或登记位置",
                    "background_job",
                    &["enqueue"],
                ),
                step("hash", "计算哈希", "background_job", &["copy_register"]),
                step("metadata", "元数据提取", "background_job", &["hash"]),
                step(
                    "thumbnail",
                    "缩略图 / 转码（可选）",
                    "background_job",
                    &["metadata"],
                ),
                step("complete", "完成", "service", &["thumbnail"]),
            ],
        ),
        (
            "backup_flow",
            "备份流程",
            vec![
                step("precheck", "预检查", "service", &[]),
                step("backup_db", "备份数据库", "background_job", &["precheck"]),
                step(
                    "manifest_verify",
                    "备份清单与校验",
                    "background_job",
                    &["backup_db"],
                ),
                step("record", "记录结果", "service", &["manifest_verify"]),
            ],
        ),
        (
            "data_import_flow",
            "数据导入流程",
            vec![
                step("read_template", "读取模板", "service", &[]),
                step("validate", "字段校验", "background_job", &["read_template"]),
                step(
                    "dry_run",
                    "预演（dry-run）",
                    "background_job",
                    &["validate"],
                ),
                step("confirm", "确认", "manual", &["dry_run"]),
                step("write", "写入", "background_job", &["confirm"]),
                step("report", "报告", "service", &["write"]),
            ],
        ),
    ];

    definitions
        .into_iter()
        .map(|(code, name, steps)| {
            let definition_json = serde_json::to_string(&json!({
                "schema_version": "1.1",
                "trigger": { "type": "manual" },
                "steps": steps,
            }))
            .unwrap_or_else(|_| "{}".to_owned());
            SeedWorkflowDefinition {
                workflow_code: code.to_owned(),
                workflow_name: name.to_owned(),
                workflow_version: P0_WORKFLOW_VERSION.to_owned(),
                definition_json,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn p0_catalog_covers_six_required_workflows() {
        let catalog = p0_catalog();
        let codes: Vec<&str> = catalog.iter().map(|d| d.workflow_code.as_str()).collect();
        let expected = [
            "project_pipeline",
            "research_task_flow",
            "ai_task_flow",
            "asset_import_flow",
            "backup_flow",
            "data_import_flow",
        ];
        for code in expected {
            assert!(codes.contains(&code), "missing workflow: {code}");
        }
        assert_eq!(catalog.len(), 6);
    }

    #[test]
    fn catalog_definitions_are_valid_json_with_steps() {
        for definition in p0_catalog() {
            let parsed: Value = serde_json::from_str(&definition.definition_json)
                .expect("definition_json must be valid JSON");
            let steps = parsed["steps"].as_array().expect("steps array");
            assert!(
                !steps.is_empty(),
                "{} has no steps",
                definition.workflow_code
            );
            assert_eq!(parsed["schema_version"], "1.1");
        }
    }
}
