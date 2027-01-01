//! Application state injection point.
//!
//! 账号域服务句柄在本卡登记；连接池打开与句柄装配归 W1-04 启动引导（composition
//! root）。在此之前 [`AppState::account_handles`] 为 `None`，账号命令返回
//! `INTERNAL_ERROR` 安全错误，不暴露内部细节。

use std::sync::Arc;

use application::{CreatorAccountService, PlatformService, SystemService};
use infra_sqlite::account::{SqliteCreatorAccountRepository, SqlitePlatformRepository};
use infra_sqlite::audit::SqliteAuditRepository;
use infra_sqlite::repository::{
    SqliteAuditLogRepository, SqliteMigrationRepository, SqliteNotificationRepository,
    SqliteSettingsRepository, SqliteSystemLogRepository,
};

/// 账号域已装配的服务句柄（仓储 + 审计适配器已绑定连接池）。
pub struct AccountHandles {
    pub platform: PlatformService<SqlitePlatformRepository>,
    pub account: CreatorAccountService<
        SqliteCreatorAccountRepository,
        SqlitePlatformRepository,
        SqliteAuditRepository,
    >,
}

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
    pub account_handles: Option<AccountHandles>,
}
