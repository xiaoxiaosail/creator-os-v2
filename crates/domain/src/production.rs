//! 制作记录与版本领域模型（docs/04 §5.6、docs/02 CREA-005）。
//!
//! 聚合：
//! - [`ProductionRecord`]：一个项目下的制作记录（拍摄计划 / 剪辑记录），承载拍摄日期、
//!   场景、补拍标记、制作耗时与制作成本；成本以最小货币单位整数 `cost_minor` 保存。
//! - [`ProductionVersion`]：剪辑版本 / 成片文件版本；版本号在记录内唯一，历史版本不被覆盖，
//!   基于某版本恢复时生成新版本并记录 `restored_from_version_id`（docs/05 §7.6）。
//!
//! 本模块只承载实体、枚举、列表查询条件与仓储 / 审计端口；不出现 SQL、运行时或 IPC 类型。

use serde::{Deserialize, Serialize};

use shared::audit::AuditEntry;
use shared::error::AppError;

/// 制作记录类型（`production_type`）。
///
/// P0 落地：拍摄记录 / 剪辑记录；成片版本由 `ProductionVersionType` 区分。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProductionType {
    /// 拍摄记录（拍摄计划、日期、场景、实拍素材、补拍标记）。
    Shooting,
    /// 剪辑记录（剪辑版本、成片文件、耗时与成本）。
    Editing,
}

impl ProductionType {
    /// 持久化值。
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Shooting => "shooting",
            Self::Editing => "editing",
        }
    }

    /// 由持久化值还原；未知值返回 `None`。
    pub fn from_code(value: &str) -> Option<Self> {
        match value {
            "shooting" => Some(Self::Shooting),
            "editing" => Some(Self::Editing),
            _ => None,
        }
    }
}

/// 制作记录状态（`production_status`）。
///
/// 状态机（服务层校验，docs/04 V1.2.2 状态代码）：
/// `planned → in_progress → completed`；`planned / in_progress / needs_retake` 可标记补拍
/// `needs_retake`；`needs_retake → in_progress`；`completed` 为终态。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProductionStatus {
    /// 已计划，尚未开工。
    Planned,
    /// 进行中。
    InProgress,
    /// 已完成。
    Completed,
    /// 待补拍。
    NeedsRetake,
}

impl ProductionStatus {
    /// 持久化值。
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Planned => "planned",
            Self::InProgress => "in_progress",
            Self::Completed => "completed",
            Self::NeedsRetake => "needs_retake",
        }
    }

    /// 由持久化值还原；未知值返回 `None`。
    pub fn from_code(value: &str) -> Option<Self> {
        match value {
            "planned" => Some(Self::Planned),
            "in_progress" => Some(Self::InProgress),
            "completed" => Some(Self::Completed),
            "needs_retake" => Some(Self::NeedsRetake),
            _ => None,
        }
    }

    /// 当前状态允许转移到的目标状态。
    fn allowed_targets(&self) -> &'static [Self] {
        match self {
            Self::Planned => &[Self::InProgress, Self::NeedsRetake],
            Self::InProgress => &[Self::Completed, Self::NeedsRetake],
            Self::NeedsRetake => &[Self::InProgress],
            Self::Completed => &[],
        }
    }

    /// 是否允许 `self -> next` 转移。
    pub fn can_transition(&self, next: Self) -> bool {
        self.allowed_targets().contains(&next)
    }
}

/// 制作版本类型（`version_type`）：剪辑版本 / 成片文件。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProductionVersionType {
    /// 剪辑工程版本。
    Edit,
    /// 最终成片文件。
    Final,
}

impl ProductionVersionType {
    /// 持久化值。
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Edit => "edit",
            Self::Final => "final",
        }
    }

    /// 由持久化值还原；未知值返回 `None`。
    pub fn from_code(value: &str) -> Option<Self> {
        match value {
            "edit" => Some(Self::Edit),
            "final" => Some(Self::Final),
            _ => None,
        }
    }
}

/// 制作记录（`production_records`）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProductionRecord {
    pub id: String,
    pub project_id: String,
    pub production_type: ProductionType,
    pub production_status: ProductionStatus,
    /// 拍摄日期（`YYYY-MM-DD`，纯日期字段；docs/04 V1.2.2）。
    pub shooting_date: Option<String>,
    /// 拍摄场景。
    pub location: Option<String>,
    /// 是否标记补拍任务。
    pub needs_retake: bool,
    /// 制作耗时（毫秒）；未知为 `NULL`，不写 0。
    pub duration_ms: Option<i64>,
    /// 制作成本（最小货币单位整数）；未知为 `NULL`，不使用浮点保存。
    pub cost_minor: Option<i64>,
    /// 币种代码（成本存在时必填）。
    pub currency_code: Option<String>,
    pub notes: Option<String>,
    pub started_at: Option<String>,
    pub completed_at: Option<String>,
    pub created_by: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

/// 制作版本（`production_versions`）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProductionVersion {
    pub id: String,
    pub production_record_id: String,
    /// 关联成片 / 工程素材（必须引用 `assets`；docs/04 附录 E）。
    pub asset_id: String,
    pub version_number: i64,
    pub version_type: ProductionVersionType,
    pub change_summary: Option<String>,
    pub restored_from_version_id: Option<String>,
    pub created_by: Option<String>,
    pub created_at: String,
}

/// 制作记录列表过滤条件。
#[derive(Debug, Clone, Default)]
pub struct ProductionRecordListQuery {
    pub project_id: Option<String>,
}

/// 制作记录 / 版本仓储端口（端口在领域层，适配器在 infra-sqlite）。
#[allow(async_fn_in_trait)]
pub trait ProductionRepository: Send + Sync {
    /// 插入一条制作记录。
    async fn create_record(&self, record: &ProductionRecord) -> Result<(), AppError>;

    /// 按 ID 查询记录；不存在返回 `Ok(None)`。
    async fn find_record(&self, id: &str) -> Result<Option<ProductionRecord>, AppError>;

    /// 按项目过滤列出记录；更新时间倒序（最新在前）。
    async fn list_records(
        &self,
        query: &ProductionRecordListQuery,
    ) -> Result<Vec<ProductionRecord>, AppError>;

    /// 更新记录可变字段；返回受影响行数。
    async fn update_record(&self, record: &ProductionRecord) -> Result<u64, AppError>;

    /// 返回某记录下一版本号（从 1 起）。
    async fn next_version_number(&self, record_id: &str) -> Result<i64, AppError>;

    /// 插入一条制作版本。
    async fn add_version(&self, version: &ProductionVersion) -> Result<(), AppError>;

    /// 按 ID 查询版本；不存在返回 `Ok(None)`。
    async fn find_version(&self, id: &str) -> Result<Option<ProductionVersion>, AppError>;

    /// 列出某记录下全部版本，版本号升序。
    async fn list_versions(&self, record_id: &str) -> Result<Vec<ProductionVersion>, AppError>;
}

/// 制作域审计写端口。
#[allow(async_fn_in_trait)]
pub trait ProductionAuditPort: Send + Sync {
    /// 记录一条追加式审计。
    async fn record(&self, entry: AuditEntry) -> Result<(), AppError>;
}
