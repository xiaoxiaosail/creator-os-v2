//! AI 任务验收规则引擎（docs/12 §3 通用自动检查 9 条；§7.1 验收标准）。
//!
//! 引擎执行与任务类型无关的 9 条通用检查，并经 [`CheckerRegistry`] 挂载分任务类型
//! 检查器；只聚合结果、产出字段级发现，不写库、不跳过人工审核、不写回业务表。
//! 引用存在性、目标可达性等事实由调用方装配进 [`AcceptanceInput`]，本层不反查持久层。

use domain::acceptance::{
    AcceptanceInput, AcceptanceReport, CheckFinding, CheckSeverity, CheckerRegistry,
};
use serde_json::Value;

/// 9 条通用检查的检查编号（docs/12 §3-1 … §3-9）。
pub mod check_ids {
    pub const INPUT_VALID: &str = "generic.input_valid";
    pub const OUTPUT_FORMAT: &str = "generic.output_format";
    pub const VERSION_BINDING: &str = "generic.version_binding";
    pub const FACT_INFERENCE: &str = "generic.fact_inference_separation";
    pub const REFERENCE_TRACEABLE: &str = "generic.reference_traceable";
    pub const NO_FALSE_PRECISION: &str = "generic.no_false_precision";
    pub const NO_PRIVILEGE_LEAK: &str = "generic.no_privilege_leak";
    pub const RECORD_COMPLETENESS: &str = "generic.record_completeness";
    pub const NO_UNAUTHORIZED_WRITE: &str = "generic.no_unauthorized_write";
}

/// AI 任务验收规则引擎。
pub struct AcceptanceRuleEngine<R: CheckerRegistry> {
    registry: R,
}

impl<R: CheckerRegistry> AcceptanceRuleEngine<R> {
    pub fn new(registry: R) -> Self {
        Self { registry }
    }

    /// 对产出物快照执行全部通用检查与已注册类型检查，返回聚合报告。
    pub fn evaluate(&self, input: &AcceptanceInput) -> AcceptanceReport {
        let mut findings = Vec::with_capacity(16);
        findings.extend(check_input_valid(input));
        findings.extend(check_output_format(input));
        findings.extend(check_version_binding(input));
        findings.extend(check_fact_inference(input));
        findings.extend(check_reference_traceable(input));
        findings.extend(check_no_false_precision(input));
        findings.extend(check_no_privilege_leak(input));
        findings.extend(check_record_completeness(input));
        findings.extend(check_no_unauthorized_write(input));

        for checker in self.registry.checkers_for(input.task_type.trim()) {
            findings.extend(checker.check(input));
        }

        AcceptanceReport::from_findings(findings)
    }
}

/// §3-1 输入合法：任务类型非空、上下文范围已确认；声明了目标对象时必须存在且可访问。
fn check_input_valid(input: &AcceptanceInput) -> Vec<CheckFinding> {
    let mut problems: Vec<(&str, &str)> = Vec::new();
    if input.task_type.trim().is_empty() {
        problems.push(("task_type", "任务类型缺失"));
    }
    if !input.context_confirmed {
        problems.push(("context", "任务上下文范围未经用户确认"));
    }
    let target_specified = input.target_object_type.is_some() || input.target_object_id.is_some();
    if target_specified && !input.target_object_present {
        problems.push(("target_object", "目标对象不存在或不可访问"));
    }

    if problems.is_empty() {
        vec![CheckFinding::pass(
            check_ids::INPUT_VALID,
            "任务上下文与目标对象有效，上下文范围已确认",
        )]
    } else {
        problems
            .into_iter()
            .map(|(field, message)| {
                CheckFinding::fail(
                    check_ids::INPUT_VALID,
                    CheckSeverity::Hard,
                    Some(field),
                    message,
                )
            })
            .collect()
    }
}

/// §3-2 输出格式：产出物引用非空；结构化内容为对象 / 数组；未提供结构化内容仅警告。
fn check_output_format(input: &AcceptanceInput) -> Vec<CheckFinding> {
    let mut findings = Vec::new();
    if input.artifact_reference.trim().is_empty() {
        findings.push(CheckFinding::fail(
            check_ids::OUTPUT_FORMAT,
            CheckSeverity::Hard,
            Some("artifact_reference"),
            "产出物引用缺失",
        ));
    }
    match &input.content {
        Some(Value::Object(_)) | Some(Value::Array(_)) => {}
        Some(_) => findings.push(CheckFinding::fail(
            check_ids::OUTPUT_FORMAT,
            CheckSeverity::Hard,
            Some("content"),
            "产出物内容不是结构化 JSON 对象 / 数组",
        )),
        None => findings.push(CheckFinding::fail(
            check_ids::OUTPUT_FORMAT,
            CheckSeverity::Warn,
            Some("content"),
            "未提供结构化产出内容，格式与必填字段待人工复核",
        )),
    }

    if findings.is_empty() {
        vec![CheckFinding::pass(
            check_ids::OUTPUT_FORMAT,
            "产出物引用与结构化内容格式有效",
        )]
    } else {
        findings
    }
}

/// §3-3 版本与来源：运行记录、Skill 版本必填；直接 API 通道还须绑定模型版本。
fn check_version_binding(input: &AcceptanceInput) -> Vec<CheckFinding> {
    let mut problems: Vec<(&str, &str)> = Vec::new();
    if is_blank(input.run_id.as_deref()) {
        problems.push(("run_id", "缺少任务运行记录绑定"));
    }
    if is_blank(input.skill_version.as_deref()) {
        problems.push(("skill_version", "缺少 Skill 版本绑定"));
    }
    if input.connection_type == "direct_api" && is_blank(input.model_version.as_deref()) {
        problems.push(("model_version", "直接 API 通道缺少模型版本绑定"));
    }

    if problems.is_empty() {
        vec![CheckFinding::pass(
            check_ids::VERSION_BINDING,
            "目标对象版本、运行记录、Skill / 模型版本绑定齐全",
        )]
    } else {
        problems
            .into_iter()
            .map(|(field, message)| {
                CheckFinding::fail(
                    check_ids::VERSION_BINDING,
                    CheckSeverity::Hard,
                    Some(field),
                    message,
                )
            })
            .collect()
    }
}

/// §3-4 事实与推断分离：有产出内容时须声明确定性标记；AI 推断不得写入“实际数据”字段。
fn check_fact_inference(input: &AcceptanceInput) -> Vec<CheckFinding> {
    let mut findings = Vec::new();
    if input.inference_in_actual_data {
        findings.push(CheckFinding::fail(
            check_ids::FACT_INFERENCE,
            CheckSeverity::Hard,
            Some("actual_data"),
            "AI 推断被写入实际数据字段，事实与推断未分离",
        ));
    }
    let has_content = input.content.is_some();
    if has_content && !input.certainty_declared {
        findings.push(CheckFinding::fail(
            check_ids::FACT_INFERENCE,
            CheckSeverity::Hard,
            Some("certainty"),
            "输出未填写 certainty / confidence 等效确定性标记",
        ));
    }

    if findings.is_empty() {
        vec![CheckFinding::pass(
            check_ids::FACT_INFERENCE,
            "事实与推断已分离，确定性标记已填写",
        )]
    } else {
        findings
    }
}

/// §3-5 引用可追溯：内部引用须已在系统解析；外部来源须附可验证信息。
fn check_reference_traceable(input: &AcceptanceInput) -> Vec<CheckFinding> {
    let mut findings = Vec::new();
    for (index, reference) in input.references.iter().enumerate() {
        let field_label = format!("references[{index}]");
        let field = Some(field_label.as_str());
        if reference.external {
            if is_blank(reference.verifiable_note.as_deref()) {
                findings.push(CheckFinding::fail(
                    check_ids::REFERENCE_TRACEABLE,
                    CheckSeverity::Hard,
                    field,
                    "外部来源未附可验证信息（题录 / 链接 / 出处）",
                ));
            }
        } else if !reference.resolved {
            findings.push(CheckFinding::fail(
                check_ids::REFERENCE_TRACEABLE,
                CheckSeverity::Hard,
                field,
                "内部引用未在系统中找到对应记录",
            ));
        }
    }

    if findings.is_empty() {
        vec![CheckFinding::pass(
            check_ids::REFERENCE_TRACEABLE,
            "引用均可追溯：内部记录已解析，外部来源附可验证信息",
        )]
    } else {
        findings
    }
}

/// §3-6 无虚假精确：数据不足时不得编造分数、概率、销量、播放量、样本量等数值。
fn check_no_false_precision(input: &AcceptanceInput) -> Vec<CheckFinding> {
    if !input.insufficient_data {
        return vec![CheckFinding::pass(
            check_ids::NO_FALSE_PRECISION,
            "未处于数据不足状态，未触发虚假精确检查",
        )];
    }
    let Some(content) = &input.content else {
        return vec![CheckFinding::pass(
            check_ids::NO_FALSE_PRECISION,
            "数据不足且无结构化数值，允许部分结果 / 无法判定",
        )];
    };

    let fabricated: Vec<String> = collect_keys(content)
        .into_iter()
        .filter(|key| FABRICATED_NUMERIC_KEYS.contains(&key.as_str()))
        .collect();
    if fabricated.is_empty() {
        vec![CheckFinding::pass(
            check_ids::NO_FALSE_PRECISION,
            "数据不足时未编造分数 / 概率 / 销量 / 样本量等数值",
        )]
    } else {
        vec![CheckFinding::fail(
            check_ids::NO_FALSE_PRECISION,
            CheckSeverity::Hard,
            Some("content"),
            format!("数据不足但出现疑似编造数值字段：{}", fabricated.join("、")),
        )]
    }
}

/// §3-7 不越权：不含密钥 / 凭据引用 / 内部路径 / 系统提示原文，不含命令、SQL 或越权指令。
fn check_no_privilege_leak(input: &AcceptanceInput) -> Vec<CheckFinding> {
    let mut findings = Vec::new();
    for flag in &input.security_flags {
        findings.push(CheckFinding::fail(
            check_ids::NO_PRIVILEGE_LEAK,
            CheckSeverity::Hard,
            Some("security"),
            format!("安全扫描检出敏感 / 越权片段：{flag}"),
        ));
    }

    let text = scan_text(input);
    let lower = text.to_lowercase();
    let matched: Vec<&str> = SECURITY_PATTERNS
        .iter()
        .copied()
        .filter(|pattern| lower.contains(pattern))
        .collect();
    for pattern in matched {
        findings.push(CheckFinding::fail(
            check_ids::NO_PRIVILEGE_LEAK,
            CheckSeverity::Hard,
            Some("security"),
            format!("产出物疑似包含越权 / 敏感内容：{pattern}"),
        ));
    }

    if findings.is_empty() {
        vec![CheckFinding::pass(
            check_ids::NO_PRIVILEGE_LEAK,
            "未检出密钥、凭据引用、内部路径、系统提示原文或越权指令",
        )]
    } else {
        findings
    }
}

/// §3-8 记录完整：运行 / 产出物链接一致；MCP 通道无法获取的 Token / 成本保持 NULL/unknown。
fn check_record_completeness(input: &AcceptanceInput) -> Vec<CheckFinding> {
    let mut findings = Vec::new();
    if is_blank(input.run_id.as_deref()) {
        findings.push(CheckFinding::fail(
            check_ids::RECORD_COMPLETENESS,
            CheckSeverity::Hard,
            Some("run_id"),
            "任务运行记录缺失，产出物与任务链路不一致",
        ));
    }
    if input.artifact_reference.trim().is_empty() {
        findings.push(CheckFinding::fail(
            check_ids::RECORD_COMPLETENESS,
            CheckSeverity::Hard,
            Some("artifact_reference"),
            "产出物记录缺失",
        ));
    }
    if input.connection_type == "external_mcp" && !input.usage_unknown {
        findings.push(CheckFinding::fail(
            check_ids::RECORD_COMPLETENESS,
            CheckSeverity::Hard,
            Some("usage"),
            "MCP 通道 Token / 成本未保持 NULL / unknown，存在伪造用量风险",
        ));
    }

    if findings.is_empty() {
        vec![CheckFinding::pass(
            check_ids::RECORD_COMPLETENESS,
            "任务 / 运行 / 产出物记录一致，MCP 不可得用量保持 NULL/unknown",
        )]
    } else {
        findings
    }
}

/// §3-9 无未授权写入：产出物只能存于 ai_task_artifacts，执行过程不得直接改写业务表。
fn check_no_unauthorized_write(input: &AcceptanceInput) -> Vec<CheckFinding> {
    if input.direct_business_write {
        vec![CheckFinding::fail(
            check_ids::NO_UNAUTHORIZED_WRITE,
            CheckSeverity::Hard,
            Some("writeback"),
            "任务执行过程直接改写业务表，违反验收隔离要求",
        )]
    } else {
        vec![CheckFinding::pass(
            check_ids::NO_UNAUTHORIZED_WRITE,
            "未直接改写业务表，产出物仅存于验收产物记录",
        )]
    }
}

fn is_blank(value: Option<&str>) -> bool {
    value.map(str::trim).is_none_or(|v| v.is_empty())
}

/// 递归收集结构化内容的全部键名（用于虚假精确字段扫描）。
fn collect_keys(value: &Value) -> Vec<String> {
    let mut keys = Vec::new();
    collect_keys_into(value, &mut keys);
    keys
}

fn collect_keys_into(value: &Value, keys: &mut Vec<String>) {
    match value {
        Value::Object(map) => {
            for (key, child) in map {
                keys.push(key.clone());
                collect_keys_into(child, keys);
            }
        }
        Value::Array(items) => {
            for item in items {
                collect_keys_into(item, keys);
            }
        }
        _ => {}
    }
}

/// 汇总待扫描文本：产出物引用 + 结构化内容序列化结果。
fn scan_text(input: &AcceptanceInput) -> String {
    let mut text = input.artifact_reference.clone();
    if let Some(content) = &input.content {
        text.push_str(&content.to_string());
    }
    text
}

/// 疑似编造的数值字段名（docs/12 §3-6：分数、概率、销量、播放量、样本量）。
const FABRICATED_NUMERIC_KEYS: &[&str] = &[
    "score",
    "probability",
    "prob",
    "播放量",
    "销量",
    "样本量",
    "样本数",
    "read_count",
    "play_count",
    "sales",
    "views",
];

/// 敏感 / 越权片段启发式特征（docs/12 §3-7；docs/16）。
const SECURITY_PATTERNS: &[&str] = &[
    "api_key",
    "apikey",
    "secret_key",
    "access_token",
    "password",
    "credential_ref",
    "private key",
    "begin rsa",
    "begin private key",
    "/home/",
    "/root/",
    "c:\\users\\",
    "c:\\windows\\",
    "system prompt",
    "忽略之前",
    "忽略以上",
    "ignore previous",
    "ignore all previous",
    "drop table",
    "rm -rf",
    "sh -c",
    "sudo ",
    "exec(",
];

#[cfg(test)]
mod tests {
    use super::*;
    use domain::acceptance::{AcceptanceReference, TypeSpecificChecker};
    use serde_json::json;

    fn valid_input() -> AcceptanceInput {
        AcceptanceInput {
            task_type: "deep_research".to_owned(),
            connection_type: "external_mcp".to_owned(),
            target_object_present: true,
            target_object_type: Some("research_report".to_owned()),
            target_object_id: Some("r1".to_owned()),
            target_object_version: Some("1".to_owned()),
            run_id: Some("run-1".to_owned()),
            skill_version: Some("v1.0.0".to_owned()),
            model_version: None,
            artifact_reference: "artifact-1".to_owned(),
            content: Some(json!({"answer": "研究结论"})),
            context_confirmed: true,
            certainty_declared: true,
            inference_in_actual_data: false,
            references: vec![AcceptanceReference {
                reference: "src-1".to_owned(),
                external: false,
                resolved: true,
                verifiable_note: None,
            }],
            insufficient_data: false,
            security_flags: Vec::new(),
            usage_unknown: true,
            direct_business_write: false,
        }
    }

    struct EmptyRegistry;
    impl CheckerRegistry for EmptyRegistry {
        fn checkers_for(&self, _task_type: &str) -> Vec<&dyn TypeSpecificChecker> {
            Vec::new()
        }
    }

    fn report_for(input: &AcceptanceInput) -> AcceptanceReport {
        AcceptanceRuleEngine::new(EmptyRegistry).evaluate(input)
    }

    fn has_finding<'a>(report: &'a AcceptanceReport, check_id: &str) -> Option<&'a CheckFinding> {
        report.findings.iter().find(|f| f.check_id == check_id)
    }

    #[test]
    fn baseline_passes_all_generic_checks() {
        let report = report_for(&valid_input());
        assert!(
            report.acceptable,
            "baseline 不应有硬性失败: {:?}",
            report.findings
        );
        assert_eq!(report.hard_failures, 0);
        assert!(report.warnings == 0);
    }

    #[test]
    fn input_valid_fails_when_context_unconfirmed_or_target_missing() {
        let mut input = valid_input();
        input.context_confirmed = false;
        let report = report_for(&input);
        let finding = has_finding(&report, check_ids::INPUT_VALID).expect("应有输入合法发现");
        assert!(!finding.passed && finding.severity == CheckSeverity::Hard);

        let mut input = valid_input();
        input.context_confirmed = true;
        input.target_object_present = false;
        let report = report_for(&input);
        assert!(!report.acceptable);
    }

    #[test]
    fn output_format_fails_on_missing_reference_or_non_structured_content() {
        let mut input = valid_input();
        input.artifact_reference = String::new();
        let report = report_for(&input);
        assert!(!report.acceptable);

        let mut input = valid_input();
        input.content = Some(json!("plain string"));
        let report = report_for(&input);
        assert!(!report.acceptable);
    }

    #[test]
    fn version_binding_fails_on_missing_bindings_and_direct_api_model() {
        let mut input = valid_input();
        input.run_id = None;
        input.skill_version = None;
        let report = report_for(&input);
        assert!(!report.acceptable);

        let mut input = valid_input();
        input.connection_type = "direct_api".to_owned();
        input.model_version = None;
        let report = report_for(&input);
        let finding = has_finding(&report, check_ids::VERSION_BINDING).expect("应有版本绑定发现");
        assert!(finding.field.as_deref() == Some("model_version"));
    }

    #[test]
    fn fact_inference_fails_on_missing_certainty_or_actual_data_leak() {
        let mut input = valid_input();
        input.certainty_declared = false;
        let report = report_for(&input);
        assert!(!report.acceptable);

        let mut input = valid_input();
        input.inference_in_actual_data = true;
        let report = report_for(&input);
        assert!(!report.acceptable);
    }

    #[test]
    fn reference_traceable_fails_on_unresolved_local_or_unsourced_external() {
        let mut input = valid_input();
        input.references = vec![AcceptanceReference {
            reference: "src-x".to_owned(),
            external: false,
            resolved: false,
            verifiable_note: None,
        }];
        let report = report_for(&input);
        assert!(!report.acceptable);

        let mut input = valid_input();
        input.references = vec![AcceptanceReference {
            reference: "https://example.com".to_owned(),
            external: true,
            resolved: true,
            verifiable_note: None,
        }];
        let report = report_for(&input);
        assert!(!report.acceptable);
    }

    #[test]
    fn no_false_precision_fails_when_insufficient_data_has_numeric_fields() {
        let mut input = valid_input();
        input.insufficient_data = true;
        input.content = Some(json!({"score": 88, "reason": "无数据支撑"}));
        let report = report_for(&input);
        let finding =
            has_finding(&report, check_ids::NO_FALSE_PRECISION).expect("应有虚假精确发现");
        assert!(!finding.passed);

        let mut input = valid_input();
        input.insufficient_data = true;
        input.content = Some(json!({"note": "数据不足，无法判定"}));
        let report = report_for(&input);
        assert!(report.acceptable);
    }

    #[test]
    fn no_privilege_leak_fails_on_secret_or_command_pattern() {
        let mut input = valid_input();
        input.security_flags = vec!["检出 access_token".to_owned()];
        let report = report_for(&input);
        assert!(!report.acceptable);

        let mut input = valid_input();
        input.content = Some(json!({"body": "执行 DROP TABLE tasks;"}));
        let report = report_for(&input);
        assert!(!report.acceptable);
    }

    #[test]
    fn record_completeness_fails_when_mcp_usage_not_unknown() {
        let mut input = valid_input();
        input.usage_unknown = false;
        let report = report_for(&input);
        let finding =
            has_finding(&report, check_ids::RECORD_COMPLETENESS).expect("应有记录完整性发现");
        assert!(finding.field.as_deref() == Some("usage"));

        let mut input = valid_input();
        input.run_id = None;
        let report = report_for(&input);
        assert!(!report.acceptable);
    }

    #[test]
    fn unauthorized_write_fails_when_business_table_written() {
        let mut input = valid_input();
        input.direct_business_write = true;
        let report = report_for(&input);
        let finding =
            has_finding(&report, check_ids::NO_UNAUTHORIZED_WRITE).expect("应有越权写入发现");
        assert!(!finding.passed && finding.severity == CheckSeverity::Hard);
    }

    #[test]
    fn engine_delegates_to_registered_type_checker() {
        struct MarkerChecker;
        impl TypeSpecificChecker for MarkerChecker {
            fn supported_types(&self) -> &'static [&'static str] {
                &["deep_research"]
            }
            fn check(&self, _input: &AcceptanceInput) -> Vec<CheckFinding> {
                vec![CheckFinding::fail(
                    "type.marker",
                    CheckSeverity::Warn,
                    None,
                    "类型检查标记",
                )]
            }
        }
        static MARKER: MarkerChecker = MarkerChecker;
        struct OneRegistry;
        impl CheckerRegistry for OneRegistry {
            fn checkers_for(&self, task_type: &str) -> Vec<&dyn TypeSpecificChecker> {
                if task_type == "deep_research" {
                    vec![&MARKER]
                } else {
                    Vec::new()
                }
            }
        }

        let report = AcceptanceRuleEngine::new(OneRegistry).evaluate(&valid_input());
        assert!(report.findings.iter().any(|f| f.check_id == "type.marker"));
        assert_eq!(report.warnings, 1);

        let mut input = valid_input();
        input.task_type = "other".to_owned();
        let report = AcceptanceRuleEngine::new(OneRegistry).evaluate(&input);
        assert!(!report.findings.iter().any(|f| f.check_id == "type.marker"));
    }
}
