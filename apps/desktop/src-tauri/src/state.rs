//! Application state injection point: system service wired to the SQLite repositories.

use std::sync::Arc;

use application::SystemService;
use infra_sqlite::repository::{
    SqliteAuditLogRepository, SqliteMigrationRepository, SqliteNotificationRepository,
    SqliteSettingsRepository, SqliteSystemLogRepository,
};

/// Concrete system service type shared by the system commands.
pub type AppSystemService = SystemService<
    SqliteSettingsRepository,
    SqliteSystemLogRepository,
    SqliteAuditLogRepository,
    SqliteNotificationRepository,
    SqliteMigrationRepository,
>;

/// Shared application state managed by Tauri.
#[derive(Default)]
pub struct AppState {
    /// Initialized during startup setup; commands read it via [`tauri::State`].
    pub service: Option<Arc<AppSystemService>>,
}
