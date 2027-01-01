//! The 17 frozen MCP tools (docs/07 §4.1–4.2, §5.1–5.17; docs/22 §8.3
//! decision 1).
//!
//! The frozen list is sealed for this release: the adapter exposes exactly these
//! 17 descriptors. A tool's permission level drives the policy gate in
//! [`crate::policy`]; the actual business execution is delegated through the
//! injected executor port, so this module holds no content-domain rules.

use serde_json::{json, Value};
use std::sync::OnceLock;

/// Tool permission level (docs/07 §3.6, §4.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Permission {
    /// Read-only query; mutates nothing.
    Read,
    /// State-changing write; requires an idempotency key and writes audit.
    Write,
    /// High-risk write; additionally requires a valid pre-execution approval.
    /// This release freezes zero high-risk tools, but the gate path is kept.
    HighRisk,
}

impl Permission {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Permission::Read => "read",
            Permission::Write => "write",
            Permission::HighRisk => "high_risk",
        }
    }

    /// Whether the tool changes persistent state.
    pub const fn is_write(&self) -> bool {
        matches!(self, Permission::Write | Permission::HighRisk)
    }

    /// Whether the tool requires a valid approval before execution.
    pub const fn requires_approval(&self) -> bool {
        matches!(self, Permission::HighRisk)
    }
}

/// One frozen tool descriptor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrozenToolDef {
    /// Stable tool name (docs/07 §4.1).
    pub name: &'static str,
    /// Short description shown in `tools/list`.
    pub description: &'static str,
    /// Permission level.
    pub permission: Permission,
    /// Semantic tool version recorded on every call (docs/06 §10.3).
    pub version: &'static str,
    /// JSON Schema for `arguments`.
    pub input_schema: Value,
    /// JSON Schema for the `structuredContent.data` payload.
    pub output_schema: Value,
}

/// Common optional pagination fields appended to read-tool schemas.
fn pagination_props() -> Vec<(&'static str, Value)> {
    vec![
        (
            "page",
            json!({ "type": "integer", "minimum": 1, "description": "1-based page number" }),
        ),
        (
            "page_size",
            json!({ "type": "integer", "minimum": 1, "maximum": 100, "description": "page size, capped at 100" }),
        ),
    ]
}

/// Common optional audit/correlation field on write calls.
fn idempotency_prop() -> (&'static str, Value) {
    (
        "idempotency_key",
        json!({
            "type": "string",
            "maxLength": 128,
            "description": "write idempotency key; same key replays the original result"
        }),
    )
}

fn object_schema(props: Vec<(&'static str, Value)>, required: &[&str]) -> Value {
    let properties = Value::Object(props.into_iter().map(|(k, v)| (k.to_string(), v)).collect());
    json!({
        "type": "object",
        "properties": properties,
        "required": Value::Array(required.iter().map(|r| Value::String(r.to_string())).collect()),
        "additionalProperties": false,
    })
}

fn output_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "data": { "type": "object", "description": "tool-specific result payload" }
        },
        "required": ["data"]
    })
}

fn string_prop(description: &str, max_len: usize) -> Value {
    json!({ "type": "string", "maxLength": max_len, "description": description })
}

/// The sealed 17-tool registry. Order follows docs/07 §4.1.
fn build_tools() -> Vec<FrozenToolDef> {
    vec![
        FrozenToolDef {
            name: "project_query",
            description: "查询内容项目列表（可按平台/账号/关键词/阶段/状态过滤）",
            permission: Permission::Read,
            version: "1.0.0",
            input_schema: object_schema(
                vec![
                    ("platform_id", string_prop("平台 ID", 36)),
                    ("account_id", string_prop("账号 ID", 36)),
                    ("keyword", string_prop("项目名关键词", 100)),
                    ("stage", string_prop("阶段过滤", 32)),
                    ("status", string_prop("状态过滤", 32)),
                ]
                .into_iter()
                .chain(pagination_props())
                .collect(),
                &[],
            ),
            output_schema: output_schema(),
        },
        FrozenToolDef {
            name: "project_create",
            description: "创建内容项目",
            permission: Permission::Write,
            version: "1.0.0",
            input_schema: object_schema(
                vec![
                    ("platform_id", string_prop("平台 ID", 36)),
                    ("project_name", string_prop("项目名", 100)),
                    ("description", string_prop("项目描述", 500)),
                    ("content_type", string_prop("内容类型", 32)),
                    ("primary_goal", string_prop("核心目标", 200)),
                    ("target_audience", string_prop("目标受众", 200)),
                    idempotency_prop(),
                ],
                &["platform_id", "project_name"],
            ),
            output_schema: output_schema(),
        },
        FrozenToolDef {
            name: "topic_query",
            description: "按项目查询选题库",
            permission: Permission::Read,
            version: "1.0.0",
            input_schema: object_schema(
                vec![("project_id", string_prop("项目 ID", 36))]
                    .into_iter()
                    .chain(pagination_props())
                    .collect(),
                &["project_id"],
            ),
            output_schema: output_schema(),
        },
        FrozenToolDef {
            name: "topic_create",
            description: "在项目下新建选题",
            permission: Permission::Write,
            version: "1.0.0",
            input_schema: object_schema(
                vec![
                    ("project_id", string_prop("项目 ID", 36)),
                    ("topic_title", string_prop("选题标题", 200)),
                    ("hook", string_prop("开头钩子", 300)),
                    ("angle", string_prop("切入角度", 300)),
                    (
                        "suggested_platforms",
                        json!({ "type": "array", "items": { "type": "string" }, "maxItems": 10 }),
                    ),
                    idempotency_prop(),
                ],
                &["project_id", "topic_title"],
            ),
            output_schema: output_schema(),
        },
        FrozenToolDef {
            name: "asset_query",
            description: "查询项目素材库",
            permission: Permission::Read,
            version: "1.0.0",
            input_schema: object_schema(
                vec![
                    ("project_id", string_prop("项目 ID", 36)),
                    ("asset_type", string_prop("素材类型", 32)),
                ]
                .into_iter()
                .chain(pagination_props())
                .collect(),
                &["project_id"],
            ),
            output_schema: output_schema(),
        },
        FrozenToolDef {
            name: "research_report_query",
            description: "读取项目调研/竞品分析报告",
            permission: Permission::Read,
            version: "1.0.0",
            input_schema: object_schema(
                vec![("project_id", string_prop("项目 ID", 36))],
                &["project_id"],
            ),
            output_schema: output_schema(),
        },
        FrozenToolDef {
            name: "research_task_create",
            description: "创建调研任务（竞品/选题/素材）",
            permission: Permission::Write,
            version: "1.0.0",
            input_schema: object_schema(
                vec![
                    ("project_id", string_prop("项目 ID", 36)),
                    ("brief", string_prop("调研 brief", 2000)),
                    ("research_type", string_prop("调研类型", 32)),
                    idempotency_prop(),
                ],
                &["project_id", "brief"],
            ),
            output_schema: output_schema(),
        },
        FrozenToolDef {
            name: "script_save",
            description: "保存/更新项目文案",
            permission: Permission::Write,
            version: "1.0.0",
            input_schema: object_schema(
                vec![
                    ("project_id", string_prop("项目 ID", 36)),
                    ("script_content", string_prop("文案正文", 20000)),
                    ("topic_id", string_prop("关联选题 ID", 36)),
                    idempotency_prop(),
                ],
                &["project_id", "script_content"],
            ),
            output_schema: output_schema(),
        },
        FrozenToolDef {
            name: "storyboard_create",
            description: "基于文案生成分镜草案",
            permission: Permission::Write,
            version: "1.0.0",
            input_schema: object_schema(
                vec![
                    ("project_id", string_prop("项目 ID", 36)),
                    ("script_id", string_prop("文案 ID", 36)),
                    idempotency_prop(),
                ],
                &["project_id", "script_id"],
            ),
            output_schema: output_schema(),
        },
        FrozenToolDef {
            name: "scoring_execute",
            description: "对文案/选题执行内容质量评分",
            permission: Permission::Write,
            version: "1.0.0",
            input_schema: object_schema(
                vec![
                    ("project_id", string_prop("项目 ID", 36)),
                    ("script_id", string_prop("文案 ID", 36)),
                    idempotency_prop(),
                ],
                &["project_id", "script_id"],
            ),
            output_schema: output_schema(),
        },
        FrozenToolDef {
            name: "prediction_execute",
            description: "对文案/选题执行表现预测",
            permission: Permission::Write,
            version: "1.0.0",
            input_schema: object_schema(
                vec![
                    ("project_id", string_prop("项目 ID", 36)),
                    ("script_id", string_prop("文案 ID", 36)),
                    idempotency_prop(),
                ],
                &["project_id", "script_id"],
            ),
            output_schema: output_schema(),
        },
        FrozenToolDef {
            name: "publish_record",
            description: "登记发布结果",
            permission: Permission::Write,
            version: "1.0.0",
            input_schema: object_schema(
                vec![
                    ("project_id", string_prop("项目 ID", 36)),
                    ("platform_id", string_prop("平台 ID", 36)),
                    ("publish_status", string_prop("发布状态", 32)),
                    ("published_at", string_prop("发布时间 ISO-8601", 40)),
                    ("external_url", string_prop("外部链接", 500)),
                    idempotency_prop(),
                ],
                &["project_id", "platform_id", "publish_status"],
            ),
            output_schema: output_schema(),
        },
        FrozenToolDef {
            name: "review_report_generate",
            description: "生成验收/复盘报告",
            permission: Permission::Write,
            version: "1.0.0",
            input_schema: object_schema(
                vec![
                    ("project_id", string_prop("项目 ID", 36)),
                    ("artifact_id", string_prop("产出物 ID", 36)),
                    idempotency_prop(),
                ],
                &["project_id", "artifact_id"],
            ),
            output_schema: output_schema(),
        },
        FrozenToolDef {
            name: "ai_task_list",
            description: "列出 AI 任务（可按状态/类型/连接类型过滤）",
            permission: Permission::Read,
            version: "1.0.0",
            input_schema: object_schema(
                vec![
                    ("task_status", string_prop("任务状态", 32)),
                    ("task_type", string_prop("任务类型", 32)),
                    ("connection_type", string_prop("连接类型", 32)),
                ]
                .into_iter()
                .chain(pagination_props())
                .collect(),
                &[],
            ),
            output_schema: output_schema(),
        },
        FrozenToolDef {
            name: "ai_task_get",
            description: "读取单个 AI 任务详情（含运行、步骤、产出物、审批）",
            permission: Permission::Read,
            version: "1.0.0",
            input_schema: object_schema(
                vec![("task_id", string_prop("任务 ID", 36))],
                &["task_id"],
            ),
            output_schema: output_schema(),
        },
        FrozenToolDef {
            name: "ai_task_claim",
            description: "外部客户端认领一个待领取任务",
            permission: Permission::Write,
            version: "1.0.0",
            input_schema: object_schema(
                vec![
                    ("task_id", string_prop("任务 ID", 36)),
                    ("claim_token", string_prop("认领令牌", 128)),
                    idempotency_prop(),
                ],
                &["task_id"],
            ),
            output_schema: output_schema(),
        },
        FrozenToolDef {
            name: "ai_task_submit_result",
            description: "提交任务执行结果与产出物引用",
            permission: Permission::Write,
            version: "1.0.0",
            input_schema: object_schema(
                vec![
                    ("task_id", string_prop("任务 ID", 36)),
                    ("result_summary", string_prop("结果摘要", 1000)),
                    (
                        "artifact_references",
                        json!({ "type": "array", "items": { "type": "string" }, "maxItems": 20 }),
                    ),
                    idempotency_prop(),
                ],
                &["task_id"],
            ),
            output_schema: output_schema(),
        },
    ]
}

static FROZEN_TOOLS: OnceLock<Vec<FrozenToolDef>> = OnceLock::new();

/// Frozen catalog lookup helpers.
pub struct FrozenCatalog;

impl FrozenCatalog {
    fn tools() -> &'static [FrozenToolDef] {
        FROZEN_TOOLS.get_or_init(build_tools)
    }

    /// Looks up a frozen tool by name.
    pub fn find(name: &str) -> Option<&'static FrozenToolDef> {
        Self::tools().iter().find(|tool| tool.name == name)
    }

    /// All 17 frozen descriptors in registration order.
    pub fn all() -> &'static [FrozenToolDef] {
        Self::tools()
    }

    /// Number of frozen tools (must stay 17 for this release).
    pub fn len() -> usize {
        Self::tools().len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_freezes_exactly_seventeen_tools() {
        assert_eq!(FrozenCatalog::len(), 17);
    }

    #[test]
    fn tool_names_are_unique_and_match_docs() {
        let mut seen = std::collections::HashSet::new();
        for tool in FrozenCatalog::all() {
            assert!(seen.insert(tool.name), "duplicate tool {}", tool.name);
            assert!(!tool.description.is_empty());
            assert!(!tool.version.is_empty());
        }
        let expected = [
            "project_query",
            "project_create",
            "topic_query",
            "topic_create",
            "asset_query",
            "research_report_query",
            "research_task_create",
            "script_save",
            "storyboard_create",
            "scoring_execute",
            "prediction_execute",
            "publish_record",
            "review_report_generate",
            "ai_task_list",
            "ai_task_get",
            "ai_task_claim",
            "ai_task_submit_result",
        ];
        for name in expected {
            assert!(FrozenCatalog::find(name).is_some(), "missing {name}");
        }
    }

    #[test]
    fn permission_matrix_matches_docs() {
        let reads = [
            "project_query",
            "topic_query",
            "asset_query",
            "research_report_query",
            "ai_task_list",
            "ai_task_get",
        ];
        let writes = [
            "project_create",
            "topic_create",
            "research_task_create",
            "script_save",
            "storyboard_create",
            "scoring_execute",
            "prediction_execute",
            "publish_record",
            "review_report_generate",
            "ai_task_claim",
            "ai_task_submit_result",
        ];
        for name in reads {
            let tool = FrozenCatalog::find(name).expect("read tool");
            assert_eq!(tool.permission, Permission::Read);
            assert!(!tool.permission.is_write());
        }
        for name in writes {
            let tool = FrozenCatalog::find(name).expect("write tool");
            assert!(tool.permission.is_write());
            assert!(tool.input_schema["properties"]["idempotency_key"].is_object());
        }
        assert!(FrozenCatalog::all()
            .iter()
            .all(|t| !t.permission.requires_approval()));
    }

    #[test]
    fn schemas_declare_required_fields_and_output_shape() {
        for tool in FrozenCatalog::all() {
            let props = tool.input_schema["properties"]
                .as_object()
                .expect("input props");
            for required in tool.input_schema["required"].as_array().expect("required") {
                let key = required.as_str().expect("key string");
                assert!(props.contains_key(key), "{} missing prop {key}", tool.name);
            }
            assert!(tool.output_schema["properties"]["data"].is_object());
        }
    }
}
