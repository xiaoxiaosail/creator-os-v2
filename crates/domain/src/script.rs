//! 文案子域模型与端口（docs/04 §5.6；docs/02 CREA-003；docs/05 §7.6；
//! W0 冻结 F2/F4/F6：入库规范化文档 JSON、后端派生纯文本、入库前校验清洗）。
//!
//! 本模块只承载领域实体、枚举、列表查询条件与仓储 / 审计端口；不出现 SQL、
//! 运行时或 IPC 类型（docs/06 §5.1）。SQLite 适配器在 `infra-sqlite` 实现。

use serde::Serialize;
use shared::audit::AuditEntry;
use shared::error::AppError;
use shared::pagination::{PageResult, ValidatedPage};

// ---------------------------------------------------------------------------
// 枚举
// ---------------------------------------------------------------------------

/// 文案聚合根状态（草稿 / 已通过；发布状态归后续阶段卡）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum ScriptStatus {
    /// 草稿。
    Draft,
    /// 已通过。
    Approved,
}

impl ScriptStatus {
    /// 落库 / 对外稳定字符串代码。
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Draft => "draft",
            Self::Approved => "approved",
        }
    }

    /// 从字符串代码解析；未知值返回 `None`。
    pub fn from_code(value: &str) -> Option<Self> {
        match value {
            "draft" => Some(Self::Draft),
            "approved" => Some(Self::Approved),
            _ => None,
        }
    }
}

/// 文案版本来源（手工 / AI 生成 / 历史版本恢复；docs/04 §7.2 version_source）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum ScriptVersionSource {
    /// 手工编辑。
    Manual,
    /// AI 生成。
    Ai,
    /// 由历史版本恢复为新版本。
    Restore,
}

impl ScriptVersionSource {
    /// 落库 / 对外稳定字符串代码。
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Manual => "manual",
            Self::Ai => "ai",
            Self::Restore => "restore",
        }
    }

    /// 从字符串代码解析；未知值返回 `None`。
    pub fn from_code(value: &str) -> Option<Self> {
        match value {
            "manual" => Some(Self::Manual),
            "ai" => Some(Self::Ai),
            "restore" => Some(Self::Restore),
            _ => None,
        }
    }
}

// ---------------------------------------------------------------------------
// 实体
// ---------------------------------------------------------------------------

/// 文案聚合根（docs/04 §5.6 scripts；current_version_id 归属由服务层事务校验，
/// 不在数据库层建循环外键）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Script {
    pub id: String,
    pub project_id: String,
    pub title: String,
    pub current_version_id: Option<String>,
    pub script_status: ScriptStatus,
    pub revision: i64,
    pub created_at: String,
    pub updated_at: String,
}

/// 文案不可变版本（docs/04 §5.6 script_versions；恢复只生成新版本，记录恢复来源）。
///
/// `opening` / `body` / `ending` / `call_to_action` / `publish_caption` 存规范化
/// 文档 JSON 字符串；`plain_text` 为后端从文档 JSON 派生的纯文本，用于字数统计与
/// 纯文本 diff（F4）；`hashtags_json` 为 JSON 数组字符串。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ScriptVersion {
    pub id: String,
    pub script_id: String,
    pub version_number: i64,
    pub title: String,
    pub opening: String,
    pub body: String,
    pub ending: String,
    pub call_to_action: String,
    pub publish_caption: String,
    pub plain_text: String,
    pub hashtags_json: String,
    pub version_source: ScriptVersionSource,
    pub change_summary: Option<String>,
    pub restored_from_version_id: Option<String>,
    pub created_by: Option<String>,
    pub created_at: String,
}

/// 文案列表查询条件。
#[derive(Debug, Clone, Default)]
pub struct ScriptListQuery {
    pub project_id: Option<String>,
}

// ---------------------------------------------------------------------------
// 仓储端口
// ---------------------------------------------------------------------------

/// 文案聚合根 + 不可变版本仓储端口。
#[allow(async_fn_in_trait)]
pub trait ScriptRepository: Send + Sync {
    /// 写入聚合根。
    async fn create(&self, script: &Script) -> Result<(), AppError>;

    /// 按 id 读取聚合根。
    async fn find_by_id(&self, id: &str) -> Result<Option<Script>, AppError>;

    /// 分页查询文案聚合根。
    async fn list(
        &self,
        query: &ScriptListQuery,
        page: &ValidatedPage,
    ) -> Result<PageResult<Script>, AppError>;

    /// 按乐观锁更新聚合根；返回受影响行数（0 表示版本不符）。
    async fn update_script(&self, script: &Script, expected_revision: i64)
        -> Result<u64, AppError>;

    /// 追加一条不可变版本。
    async fn add_version(&self, version: &ScriptVersion) -> Result<(), AppError>;

    /// 按版本 id 读取版本。
    async fn find_version(&self, version_id: &str) -> Result<Option<ScriptVersion>, AppError>;

    /// 按聚合根列出全部历史版本（版本号升序）。
    async fn list_versions(&self, script_id: &str) -> Result<Vec<ScriptVersion>, AppError>;

    /// 取下一个版本号（当前最大版本号 + 1）。
    async fn next_version_number(&self, script_id: &str) -> Result<i64, AppError>;
}

/// 文案域审计写入端口（与研究域一致，另建异步端口，不改动既有同步端口）。
#[allow(async_fn_in_trait)]
pub trait ScriptAuditPort {
    /// 追加一条审计记录。
    async fn record(&self, entry: AuditEntry) -> Result<(), AppError>;
}
