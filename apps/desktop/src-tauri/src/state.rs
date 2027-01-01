//! Application state injection point: services wired to the SQLite repositories.

use std::sync::Arc;

use application::{BackupRestoreService, SystemService};
use infra_sqlite::repository::{
    SqliteAuditLogRepository, SqliteBackupRepository, SqliteMigrationRepository,
    SqliteNotificationRepository, SqliteSettingsRepository, SqliteSystemLogRepository,
};
use infra_sqlite::SqliteBackupOperations;

/// Concrete system service type shared by the system commands.
pub type AppSystemService = SystemService<
    SqliteSettingsRepository,
    SqliteSystemLogRepository,
    SqliteAuditLogRepository,
    SqliteNotificationRepository,
    SqliteMigrationRepository,
>;

/// Concrete backup/restore service type shared by the backup commands.
pub type AppBackupService = BackupRestoreService<SqliteBackupRepository, SqliteBackupOperations>;

/// Shared application state managed by Tauri.
#[derive(Default)]
pub struct AppState {
    /// Initialized during startup setup; commands read it via [`tauri::State`].
    pub service: Option<Arc<AppSystemService>>,
    /// Backup / restore service; initialized alongside the system service.
    pub backup_service: Option<Arc<AppBackupService>>,
}
