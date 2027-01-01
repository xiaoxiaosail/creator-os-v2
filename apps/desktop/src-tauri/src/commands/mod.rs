//! IPC command modules and central command registration.

pub mod account;
pub mod asset;
pub mod backup;
pub mod project;
pub mod research;
pub mod script;
pub mod system;
pub mod topic;

use tauri::Wry;
use tauri_specta::{collect_commands, Builder};

/// Registers every IPC command with the tauri-specta builder.
pub fn register(builder: Builder<Wry>) -> Builder<Wry> {
    builder.commands(collect_commands![
        system::app_ping,
        system::settings_get,
        system::settings_update,
        system::system_log_list,
        system::audit_log_list,
        system::app_bootstrap,
        system::app_health_get,
        system::database_status_get,
        system::database_migration_list,
        system::notification_list,
        system::notification_mark_read,
        system::notification_mark_all_read,
        backup::backup_create,
        backup::backup_list,
        backup::restore_preview,
        backup::restore_execute,
        account::platform_list,
        account::account_list,
        account::account_get,
        account::account_create,
        account::account_update,
        account::account_archive,
        project::project_list,
        project::project_get,
        project::project_create,
        project::project_update,
        project::project_archive,
        project::project_stage_advance,
        project::project_task_list,
        project::project_task_create,
        project::project_task_update,
        project::project_note_list,
        project::project_note_create,
        topic::inspiration_list,
        topic::inspiration_get,
        topic::inspiration_create,
        topic::inspiration_update,
        topic::inspiration_archive,
        topic::inspiration_convert_to_topic,
        topic::topic_list,
        topic::topic_get,
        topic::topic_create,
        topic::topic_update,
        topic::topic_archive,
        topic::topic_convert_to_project,
        research::research_task_list,
        research::research_task_get,
        research::research_task_create,
        research::research_task_update,
        research::research_source_list,
        research::research_source_get,
        research::research_source_create,
        research::research_source_update,
        research::research_evidence_list,
        research::research_evidence_create,
        research::research_report_list,
        research::research_report_get,
        research::research_report_create,
        research::research_report_review,
        research::topic_link_research,
        script::script_list,
        script::script_get,
        script::script_create,
        script::script_version_create,
        script::script_version_get,
        script::script_version_list,
        script::script_version_compare,
        script::script_version_restore,
        asset::storage_root_list,
        asset::storage_root_create,
        asset::storage_root_update,
        asset::storage_root_test,
        asset::asset_list,
        asset::asset_get,
        asset::asset_update_tags,
        asset::asset_archive,
        asset::asset_location_list,
        asset::asset_verify,
    ])
}
