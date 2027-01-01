//! Application state injection point.
//!
//! 账号域服务句柄在本卡登记；连接池打开与句柄装配归 W1-04 启动引导（composition
//! root）。在此之前 [`AppState::account_handles`] 为 `None`，账号命令返回
//! `INTERNAL_ERROR` 安全错误，不暴露内部细节。

use application::{CreatorAccountService, PlatformService};
use infra_sqlite::account::{SqliteCreatorAccountRepository, SqlitePlatformRepository};
use infra_sqlite::audit::SqliteAuditRepository;

/// 账号域已装配的服务句柄（仓储 + 审计适配器已绑定连接池）。
pub struct AccountHandles {
    pub platform: PlatformService<SqlitePlatformRepository>,
    pub account: CreatorAccountService<
        SqliteCreatorAccountRepository,
        SqlitePlatformRepository,
        SqliteAuditRepository,
    >,
}

/// Shared application state managed by Tauri.
#[derive(Default)]
pub struct AppState {
    pub account_handles: Option<AccountHandles>,
}
