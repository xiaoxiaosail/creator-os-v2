//! IPC command modules and central command registration.

pub mod account;
pub mod system;

use tauri::Wry;
use tauri_specta::{collect_commands, Builder};

/// Registers every IPC command with the tauri-specta builder.
pub fn register(builder: Builder<Wry>) -> Builder<Wry> {
    builder.commands(collect_commands![
        system::app_ping,
        account::platform_list,
        account::account_list,
        account::account_get,
        account::account_create,
        account::account_update,
        account::account_archive,
    ])
}
