//! 账号 / 平台子域模型与端口（CORE-002，docs/02 §4.2；docs/04 §5.1）。
//!
//! 本模块只承载领域实体、状态枚举、列表查询条件与仓储/审计端口；不出现 SQL、
//! 运行时或 IPC 类型（docs/06 §5.1）。SQLite 适配器在 `infra-sqlite` 实现。

use serde::Serialize;
use shared::audit::AuditEntry;
use shared::error::AppError;
use shared::pagination::{PageResult, ValidatedPage};

/// 平台状态（docs/04 §5.1 `platforms.status`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum PlatformStatus {
    Active,
    Inactive,
}

impl PlatformStatus {
    /// 落库 / 对外稳定字符串。
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Inactive => "inactive",
        }
    }

    /// 从落库字符串解析；非法值返回 `None`。
    pub fn from_code(value: &str) -> Option<Self> {
        match value {
            "active" => Some(Self::Active),
            "inactive" => Some(Self::Inactive),
            _ => None,
        }
    }
}

/// 创作者账号状态（docs/04 §5.1 `creator_accounts.status`；停用/归档走状态字段，不物理删除）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum AccountStatus {
    Active,
    Archived,
}

impl AccountStatus {
    /// 落库 / 对外稳定字符串。
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Archived => "archived",
        }
    }

    /// 从落库字符串解析；非法值返回 `None`。
    pub fn from_code(value: &str) -> Option<Self> {
        match value {
            "active" => Some(Self::Active),
            "archived" => Some(Self::Archived),
            _ => None,
        }
    }
}

/// 平台字典条目（只读；平台新增 / 维护属后续系统域卡）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Platform {
    pub id: String,
    pub platform_code: String,
    pub platform_name: String,
    pub platform_type: String,
    pub status: PlatformStatus,
    pub created_at: String,
    pub updated_at: String,
}

/// 实际运营的自媒体账号（单人多账号；与用户表 RBAC 区分，docs/04 §5.1、docs/02 CORE-002）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CreatorAccount {
    pub id: String,
    pub name: String,
    pub platform_id: String,
    pub account_identifier: Option<String>,
    pub account_type: Option<String>,
    pub homepage_url: Option<String>,
    pub positioning: Option<String>,
    pub content_direction: Option<String>,
    pub target_audience: Option<String>,
    pub content_style: Option<String>,
    pub operation_goal: Option<String>,
    pub business_goal: Option<String>,
    pub update_frequency: Option<String>,
    pub description: Option<String>,
    pub note: Option<String>,
    pub status: AccountStatus,
    /// 乐观锁版本号，从 1 起；更新成功后 +1（docs/04 V1.2.3）。
    pub revision: i64,
    pub created_at: String,
    pub updated_at: String,
    pub deleted_at: Option<String>,
}

/// 账号列表过滤条件。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AccountListQuery {
    pub platform_id: Option<String>,
    pub status: Option<AccountStatus>,
}

/// 平台字典仓储端口。
#[allow(async_fn_in_trait)]
pub trait PlatformRepository {
    /// 列出所有 `active` 平台，按名称 / 编码稳定排序。
    async fn list_active(&self) -> Result<Vec<Platform>, AppError>;

    /// 按 id 读取处于 `active` 状态的平台；不存在或已停用返回 `None`。
    async fn find_active_by_id(&self, id: &str) -> Result<Option<Platform>, AppError>;
}

/// 创作者账号仓储端口。
#[allow(async_fn_in_trait)]
pub trait CreatorAccountRepository {
    /// 插入新账号；唯一约束冲突由适配器映射为 `CONFLICT`。
    async fn create(&self, account: &CreatorAccount) -> Result<(), AppError>;

    /// 按 `id = ? AND revision = expected_revision` 更新字段并把版本号 +1；
    /// 返回受影响行数，0 表示版本已变化（乐观锁冲突）。
    async fn update(
        &self,
        account: &CreatorAccount,
        expected_revision: i64,
    ) -> Result<u64, AppError>;

    /// 按 `id = ? AND revision = expected_revision` 归档账号；
    /// 返回受影响行数，0 表示版本已变化（乐观锁冲突）。
    async fn archive(
        &self,
        id: &str,
        expected_revision: i64,
        archived_at: &str,
    ) -> Result<u64, AppError>;

    /// 按 id 读取账号（含已归档）；不存在返回 `None`。
    async fn find_by_id(&self, id: &str) -> Result<Option<CreatorAccount>, AppError>;

    /// 按过滤条件分页查询。
    async fn list(
        &self,
        query: &AccountListQuery,
        page: &ValidatedPage,
    ) -> Result<PageResult<CreatorAccount>, AppError>;
}

/// 账号域审计写入端口。
///
/// 说明：W1-03 冻结的 `domain::port::AuditPort` 为同步 trait，无法在异步 SQLite
/// 适配器内直接调用；本卡为账号域另定义异步审计端口，不改动既有同步端口。
/// 审计条目在构造时已完成快照脱敏（shared `AuditEntry`）。
#[allow(async_fn_in_trait)]
pub trait AccountAuditPort {
    /// 追加一条审计记录。
    async fn record(&self, entry: AuditEntry) -> Result<(), AppError>;
}
