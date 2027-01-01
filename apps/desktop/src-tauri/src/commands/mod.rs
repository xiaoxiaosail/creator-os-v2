//! IPC command modules and central command registration.

pub mod account;
pub mod backup;
pub mod project;
pub mod system;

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
    ])
}
