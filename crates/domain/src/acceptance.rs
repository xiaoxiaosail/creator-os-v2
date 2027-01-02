//! AI 任务验收规则引擎：值对象与检查器端口（docs/12 §3 通用检查、§4 分任务类型检查）。
//!
//! 本层只定义检查输入快照、字段级发现、验收报告与检查器端口；9 条通用自动检查
//! 由 application 规则引擎执行，类型检查器由 infra-ai 适配器注册。引擎不接触数据库 /
//! 网络：引用是否存在、目标对象是否可达等事实，由调用方经仓储校验后以快照字段传入；
//! 检查结果仅作人工审核辅助，不自动跳过人工审核，也不写回业务表（docs/12 §1.3、
//! §2.2、AI-A12）。

use serde::{Deserialize, Serialize};

/// 检查严重级别（docs/12 §2.2）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CheckSeverity {
    /// 硬性失败：对应 §3 通用检查不通过，任务不得进入可接受状态。
    Hard,
    /// 警告：信息不足 / 待验证，留给人工审核判断（§7.2 不设统一硬阈值）。
    Warn,
}

/// 单条检查发现：字段级、可读可定位（docs/12 §7.1-5）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CheckFinding {
    /// 检查编号，形如 `generic.input_valid` / `type.storyboard.shots`。
    pub check_id: String,
    pub severity: CheckSeverity,
    /// 本次检查是否通过。
    pub passed: bool,
    /// 定位字段（可空）。
    pub field: Option<String>,
    /// 人类可读原因。
    pub message: String,
}

impl CheckFinding {
    /// 构造一条通过发现。
    pub fn pass(check_id: &str, message: impl Into<String>) -> Self {
        Self {
            check_id: check_id.to_owned(),
            severity: CheckSeverity::Hard,
            passed: true,
            field: None,
            message: message.into(),
        }
    }

    /// 构造一条失败发现。
    pub fn fail(
        check_id: &str,
        severity: CheckSeverity,
        field: Option<&str>,
        message: impl Into<String>,
    ) -> Self {
        Self {
            check_id: check_id.to_owned(),
            severity,
            passed: false,
            field: field.map(|f| f.to_owned()),
            message: message.into(),
        }
    }
}

/// 引用条目（docs/12 §3-5：`source_refs` / `evidence_refs`）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AcceptanceReference {
    /// 引用标识（source_id / evidence_id / 外部链接 / 文献题录）。
    pub reference: String,
    /// 是否外部来源；内部引用须由调用方标注是否已在系统中解析。
    pub external: bool,
    /// 内部引用是否已在系统中找到对应记录；外部来源为是否附可验证信息。
    pub resolved: bool,
    /// 外部来源可验证说明（题录 / 链接 / 出处）。
    pub verifiable_note: Option<String>,
}

/// 验收检查输入快照：调用方从任务 / 运行 / 产出物记录与产出内容装配。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AcceptanceInput {
    /// 任务类型代码（docs/08 §7.2；docs/12 §4）。
    pub task_type: String,
    /// 连接类型（`external_mcp` / `direct_api` / `manual`）。
    pub connection_type: String,
    /// 目标对象是否存在且可访问（调用方经仓储校验后传入）。
    pub target_object_present: bool,
    pub target_object_type: Option<String>,
    pub target_object_id: Option<String>,
    pub target_object_version: Option<String>,
    /// 本次运行记录 ID。
    pub run_id: Option<String>,
    /// 所用 Skill 版本（必填绑定项，docs/12 §3-3）。
    pub skill_version: Option<String>,
    /// 直接 API 通道模型版本；MCP 通道可为空。
    pub model_version: Option<String>,
    /// 产出物引用（`artifact_reference`）。
    pub artifact_reference: String,
    /// 解析后的结构化产出内容；无法解析时为 `None`。
    pub content: Option<serde_json::Value>,
    /// 任务上下文范围已经用户确认（docs/05 §8.2）。
    pub context_confirmed: bool,
    /// 输出已填写 certainty / confidence 或等效确定性标记。
    pub certainty_declared: bool,
    /// AI 推断被写入“实际数据”字段（docs/12 §3-4）。
    pub inference_in_actual_data: bool,
    /// 引用条目。
    pub references: Vec<AcceptanceReference>,
    /// 数据不足：允许部分结果 / 无法判定，禁止编造数值（docs/12 §3-6）。
    pub insufficient_data: bool,
    /// 安全扫描检出的敏感 / 越权片段（空 = 未检出）。
    pub security_flags: Vec<String>,
    /// MCP 通道无法获取的 Token / 成本保持 NULL / unknown（docs/12 §3-8、AI-A10）。
    pub usage_unknown: bool,
    /// 执行过程是否直接改写业务表（必须为 `false`；docs/12 §3-9、AI-A12）。
    pub direct_business_write: bool,
}

/// 验收检查聚合报告。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AcceptanceReport {
    /// 全部字段级发现（按执行顺序）。
    pub findings: Vec<CheckFinding>,
    /// 硬性失败条数。
    pub hard_failures: usize,
    /// 警告条数。
    pub warnings: usize,
    /// 是否可进入人工审核（无硬性失败）；警告不阻断。
    pub acceptable: bool,
}

impl AcceptanceReport {
    /// 由发现列表聚合：硬性失败阻断，警告仅计数。
    pub fn from_findings(findings: Vec<CheckFinding>) -> Self {
        let hard_failures = findings
            .iter()
            .filter(|f| !f.passed && f.severity == CheckSeverity::Hard)
            .count();
        let warnings = findings
            .iter()
            .filter(|f| !f.passed && f.severity == CheckSeverity::Warn)
            .count();
        Self {
            findings,
            hard_failures,
            warnings,
            acceptable: hard_failures == 0,
        }
    }
}

/// 分任务类型检查器端口（docs/12 §4）。
pub trait TypeSpecificChecker: Send + Sync + 'static {
    /// 适用的任务类型代码（可多个别名）。
    fn supported_types(&self) -> &'static [&'static str];
    /// 对产出物快照执行类型检查，返回字段级发现。
    fn check(&self, input: &AcceptanceInput) -> Vec<CheckFinding>;
}

/// 检查器注册表端口：按任务类型返回已注册的类型检查器。
pub trait CheckerRegistry: Send + Sync {
    /// 返回适用于该任务类型的全部类型检查器；无注册类型时返回空切片。
    fn checkers_for(&self, task_type: &str) -> Vec<&dyn TypeSpecificChecker>;
}
