//! IPC 命令注册表契约（docs/17 §5.1–5.3）。
//!
//! 解析桌面端 `commands/mod.rs` 中 `collect_commands!` 注册的命令名，核对 M1 已落地
//! 链路（应用/设置、账号、项目、选题/灵感、素材、研究、文案、分镜、制作）的冻结命令
//! 均已注册。P1/P2 规划命令（评分/预测/发布/运营/实验/商业/知识库、Provider/凭据/
//! 模型/路由/用量、MCP 服务/Skills/工作流/后台任务等）不在本用例要求范围内，缺口
//! 与归口见 `team/W8-测试与质量工程师/feedback/W8-03.md`。

use std::collections::BTreeSet;

const COMMANDS_MOD: &str = include_str!("../../../apps/desktop/src-tauri/src/commands/mod.rs");

/// docs/17 §5.1–5.3 中 M1 链路必须注册的命令（裸命令名）。
const REQUIRED_COMMANDS: &[&str] = &[
    // 5.1 应用与设置
    "app_bootstrap",
    "app_health_get",
    "settings_get",
    "settings_update",
    "notification_list",
    "notification_mark_read",
    // 5.2 账号 / 项目 / 选题 / 灵感
    "platform_list",
    "account_list",
    "account_get",
    "account_create",
    "account_update",
    "account_archive",
    "project_list",
    "project_get",
    "project_create",
    "project_update",
    "project_archive",
    "project_stage_advance",
    "project_task_list",
    "project_task_create",
    "project_task_update",
    "project_note_list",
    "project_note_create",
    "inspiration_list",
    "inspiration_get",
    "inspiration_create",
    "inspiration_update",
    "inspiration_archive",
    "inspiration_convert_to_topic",
    "topic_list",
    "topic_get",
    "topic_create",
    "topic_update",
    "topic_archive",
    "topic_convert_to_project",
    "topic_link_research",
    // 5.3 素材 / 研究 / 文案 / 分镜 / 制作
    "storage_root_list",
    "storage_root_create",
    "storage_root_update",
    "storage_root_test",
    "asset_list",
    "asset_get",
    "asset_import_start",
    "asset_update_tags",
    "asset_archive",
    "asset_location_list",
    "asset_verify",
    "research_task_list",
    "research_task_get",
    "research_task_create",
    "research_task_update",
    "research_source_list",
    "research_source_get",
    "research_source_create",
    "research_source_update",
    "research_evidence_list",
    "research_evidence_create",
    "research_report_list",
    "research_report_get",
    "research_report_create",
    "research_report_review",
    "script_list",
    "script_get",
    "script_create",
    "script_version_create",
    "script_version_get",
    "script_version_list",
    "script_version_compare",
    "script_version_restore",
    "storyboard_list",
    "storyboard_get",
    "storyboard_create",
    "storyboard_version_create",
    "storyboard_shot_list",
    "storyboard_shot_update",
    "production_record_list",
    "production_record_create",
    "production_version_create",
    // 5.4 评分（W6-01 落地的 docs/17 冻结命令）
    "scoring_model_list",
    "scoring_model_create",
    "scoring_model_version_create",
    "scoring_model_version_enable",
    "scoring_run_create",
    "scoring_run_execute",
    "scoring_run_get",
    "scoring_run_list",
    "scoring_run_compare",
    // 5.4 预测（W6-02 落地的 docs/17 冻结命令）
    "prediction_model_list",
    "prediction_model_version_create",
    "prediction_model_version_enable",
    "prediction_run_create",
    "prediction_run_execute",
    "prediction_run_get",
    "prediction_run_list",
    "prediction_run_compare",
    "prediction_error_list",
    "prediction_error_recalculate",
    // 5.4 发布 / 运营（W6-03 落地的 docs/17 冻结命令）
    "publish_record_list",
    "publish_record_get",
    "publish_record_create",
    "publish_record_update",
    "publish_snapshot_create",
    "performance_observation_list",
    "performance_observation_create",
    "analytics_summary_get",
    "analytics_report_list",
    "analytics_report_get",
    "analytics_report_create",
    // 5.4 创作实验（W6-04 落地的 docs/17 冻结命令）
    "experiment_list",
    "experiment_get",
    "experiment_create",
    "experiment_update",
    "experiment_result_create",
];

fn registered_commands() -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for line in COMMANDS_MOD.lines() {
        let trimmed = line.trim().trim_end_matches(',');
        let Some((module, name)) = trimmed.split_once("::") else {
            continue;
        };
        if !module
            .chars()
            .all(|ch| ch.is_ascii_lowercase() || ch == '_')
        {
            continue;
        }
        if !name
            .chars()
            .all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '_')
        {
            continue;
        }
        names.insert(name.to_owned());
    }
    names
}

#[test]
fn m1_chain_commands_registered() {
    let registered = registered_commands();
    for required in REQUIRED_COMMANDS {
        assert!(
            registered.contains(*required),
            "docs/17 §5 冻结命令 `{required}` 未在 collect_commands! 注册表中出现"
        );
    }
}

#[test]
fn registered_command_names_are_snake_case() {
    for name in registered_commands() {
        assert!(
            name.chars()
                .all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '_'),
            "命令名 `{name}` 不是 snake_case"
        );
    }
}
