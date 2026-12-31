//! IPC command modules and central command registration.

pub mod system;

use tauri::Wry;
use tauri_specta::{collect_commands, Builder};

/// Registers every IPC command with the tauri-specta builder.
pub fn register(builder: Builder<Wry>) -> Builder<Wry> {
    builder.commands(collect_commands![system::app_ping])
}
