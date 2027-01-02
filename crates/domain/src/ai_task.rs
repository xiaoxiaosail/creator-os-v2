//! AI 任务上下文构建端口与值对象（docs/05 §8.2、docs/07 §5.15、docs/08 §6.5）。
//!
//! 上下文清单只保存可解析的对象引用（URI / 类型 / ID），不内联大对象内容，
//! 也绝不携带凭据、密钥或敏感参数；权限裁剪规则在 infra-ai 适配器实现，
//! application 层经本端口编排，不直接依赖基础设施 crate（docs/06 §5.1）。

use serde::{Deserialize, Serialize};
use shared::audit::AuditEntry;
use shared::error::AppError;

/// 允许进入 AI 任务上下文的对象类型（与 MCP Resources 边界一致；不含凭据、密钥）。
pub const ALLOWED_CONTEXT_OBJECT_TYPES: &[&str] = &[
    "content_project",
    "topic",
    "asset",
    "research_task",
    "research_report",
    "script",
    "storyboard",
];

/// 候选上下文资源：用户在任务面板勾选或排除的对象引用。
#[derive(Debug, Clone)]
pub struct ContextResourceInput {
    /// 可解析资源 URI（`object_type:object_id` 形式或受控资源地址）。
    pub uri: String,
    pub object_type: String,
    pub object_id: String,
    pub title: Option<String>,
    /// 用户是否勾选纳入；被权限规则裁剪的条目会被强制改为未纳入。
    pub included: bool,
}

/// 落库的上下文资源条目（随任务上下文快照序列化进 `ai_tasks.input_reference`）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContextResource {
    pub uri: String,
    pub object_type: String,
    pub object_id: String,
    pub title: Option<String>,
    pub included: bool,
}

/// 任务上下文快照：只存引用，不存大对象正文与凭据（docs/04 V1.2.5 `input_reference`）。
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct TaskContextSnapshot {
    pub resources: Vec<ContextResource>,
}

/// 上下文构建端口：由 infra-ai 适配器实现；应用服务经该端口完成候选资源的
/// 权限裁剪与快照装配。
pub trait ContextBuildPort {
    /// 按对象类型白名单与引用完整性裁剪候选资源，返回纳入 / 排除后的快照。
    fn build(&self, candidates: &[ContextResourceInput]) -> Result<TaskContextSnapshot, AppError>;
}

/// AI 任务域审计写入端口（与文案 / 研究域一致，另建异步端口，不改动既有同步端口）。
#[allow(async_fn_in_trait)]
pub trait AiTaskAuditPort {
    /// 追加一条只增审计记录。
    async fn record(&self, entry: AuditEntry) -> Result<(), AppError>;
}
