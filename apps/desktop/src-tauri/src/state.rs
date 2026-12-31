//! Application state injection point.
//!
//! Later cards append services and runtime handles here; W1-001 keeps the
//! registered state empty so command modules can already take `State<AppState>`.

/// Shared application state managed by Tauri.
#[derive(Debug, Default)]
pub struct AppState {}
