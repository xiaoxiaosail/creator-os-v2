//! Tauri application shell and composition root for Creator OS.

mod commands;
mod state;

use state::AppState;
use tauri_specta::Builder;

/// Builds the tauri-specta builder and registers every IPC command exactly once.
pub fn builder() -> Builder<tauri::Wry> {
    commands::register(Builder::<tauri::Wry>::new())
}

/// Runs the Creator OS desktop application.
pub fn run() {
    let specta_builder = builder();

    let result = tauri::Builder::default()
        .manage(AppState::default())
        .invoke_handler(specta_builder.invoke_handler())
        .run(tauri::generate_context!());

    if let Err(error) = result {
        eprintln!("Creator OS failed to start: {error}");
        std::process::exit(1);
    }
}
