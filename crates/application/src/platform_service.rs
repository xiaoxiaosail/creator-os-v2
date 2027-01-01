//! 平台字典用例服务（只读）。
//!
//! 平台新增 / 维护属后续系统域卡；本服务仅提供当前可用平台的字典读取，供账号创建 /
//! 编辑下拉选择（docs/17 §5.2 `platform_list`）。

use domain::account::Platform;
use domain::account::PlatformRepository;

/// 平台字典只读服务。
pub struct PlatformService<R> {
    repo: R,
}

impl<R: PlatformRepository> PlatformService<R> {
    /// 以平台仓储端口构造服务。
    pub fn new(repo: R) -> Self {
        Self { repo }
    }

    /// 列出当前可用（`active`）平台。
    pub async fn list_active(&self) -> Result<Vec<Platform>, shared::error::AppError> {
        self.repo.list_active().await
    }
}
