//! MCP 冻结工具目录契约（docs/07 §4.1 业务工具、§4.2 任务协作工具、§3.6 权限级别、
//! §3.7 幂等键、§3.8 工具版本）。
//!
//! 校验冻结清单恰好 17 个工具；名称集合与权限矩阵与 docs/07 冻结表一致；本版无
//! high_risk 工具；写工具入参 schema 携带 `idempotency_key`；每个工具带非空版本。

use mcp_server::tools::{FrozenCatalog, Permission};
use serde_json::Value;

/// docs/07 §4.1 + §4.2 冻结清单：工具名 → 权限级别。
const FROZEN_MATRIX: &[(&str, &str)] = &[
    // §4.1 业务工具
    ("project_query", "read"),
    ("project_create", "write"),
    ("topic_query", "read"),
    ("topic_create", "write"),
    ("asset_query", "read"),
    ("research_task_create", "write"),
    ("research_report_query", "read"),
    ("script_save", "write"),
    ("storyboard_create", "write"),
    ("scoring_execute", "write"),
    ("prediction_execute", "write"),
    ("publish_record", "write"),
    ("review_report_generate", "write"),
    // §4.2 AI 任务协作工具
    ("ai_task_list", "read"),
    ("ai_task_get", "read"),
    ("ai_task_claim", "write"),
    ("ai_task_submit_result", "write"),
];

fn properties(tool: &mcp_server::tools::FrozenToolDef) -> Option<&serde_json::Map<String, Value>> {
    tool.input_schema
        .as_object()?
        .get("properties")?
        .as_object()
}

#[test]
fn freezes_exactly_seventeen_tools() {
    assert_eq!(FrozenCatalog::len(), 17);
    assert_eq!(FrozenCatalog::all().len(), 17);
}

#[test]
fn frozen_name_set_matches_docs() {
    let expected: std::collections::BTreeSet<&str> =
        FROZEN_MATRIX.iter().map(|(name, _)| *name).collect();
    let actual: std::collections::BTreeSet<&str> =
        FrozenCatalog::all().iter().map(|tool| tool.name).collect();
    assert_eq!(actual, expected);
}

#[test]
fn permission_matrix_matches_docs() {
    for (name, expected_permission) in FROZEN_MATRIX {
        let tool = FrozenCatalog::find(name).expect("frozen tool present");
        assert_eq!(
            tool.permission.as_str(),
            *expected_permission,
            "工具 `{name}` 权限级别与 docs/07 冻结表不一致"
        );
    }
}

#[test]
fn no_high_risk_tool_in_this_release() {
    for tool in FrozenCatalog::all() {
        assert_ne!(
            tool.permission,
            Permission::HighRisk,
            "本版冻结清单不应包含 high_risk 工具：{}",
            tool.name
        );
        assert!(!tool.permission.requires_approval());
    }
}

#[test]
fn every_tool_has_non_empty_version() {
    for tool in FrozenCatalog::all() {
        assert!(!tool.version.is_empty(), "工具 `{}` 缺少版本号", tool.name);
    }
}

#[test]
fn write_tools_carry_idempotency_key() {
    for tool in FrozenCatalog::all() {
        let props = properties(tool).expect("input_schema properties");
        match tool.permission {
            Permission::Write => {
                assert!(
                    props.contains_key("idempotency_key"),
                    "写工具 `{}` 入参缺少 idempotency_key",
                    tool.name
                );
            }
            Permission::Read => {
                assert!(
                    !props.contains_key("idempotency_key"),
                    "只读工具 `{}` 不应携带幂等键",
                    tool.name
                );
            }
            Permission::HighRisk => unreachable!("本版无 high_risk 工具"),
        }
    }
}

#[test]
fn output_schema_requires_data_payload() {
    for tool in FrozenCatalog::all() {
        let required = tool
            .output_schema
            .get("required")
            .and_then(Value::as_array)
            .expect("output_schema.required");
        assert!(
            required.iter().any(|v| v == "data"),
            "工具 `{}` 输出缺少 data",
            tool.name
        );
    }
}
