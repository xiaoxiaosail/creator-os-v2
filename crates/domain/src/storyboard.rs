//! 分镜版本与镜头领域模型（docs/04 §5.6 V1.2.5、docs/02 CREA-004）。
//!
//! 聚合：
//! - [`StoryboardVersion`]：一个项目下的分镜版本快照，绑定真实文案版本
//!   `script_version_id`；版本号在项目内唯一。
//! - [`StoryboardShot`]：属于某一分镜版本的镜头；镜头编号在版本内唯一。
//! - [`ShotAsset`]：镜头与素材的关联（shot_assets）。
//!
//! 不可变口径（docs/05 §7.6）：历史版本行不被覆盖；基于某版本修订时生成新版本，
//! 记录 `restored_from_version_id`，源版本与镜头保持原样。

use serde::{Deserialize, Serialize};

use shared::audit::AuditEntry;
use shared::error::AppError;

/// 分镜版本状态（`storyboard_status`）。
///
/// P0 落地草稿 / 已通过两态；审核流转由后续卡片在状态机内补齐。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StoryboardStatus {
    Draft,
    Approved,
}

impl StoryboardStatus {
    /// 持久化值。
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Draft => "draft",
            Self::Approved => "approved",
        }
    }

    /// 由持久化值还原；未知值回退为 [`Self::Draft`]。
    pub fn from_code(value: &str) -> Self {
        match value {
            "approved" => Self::Approved,
            _ => Self::Draft,
        }
    }
}

/// 分镜版本（`storyboard_versions`）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoryboardVersion {
    pub id: String,
    pub project_id: String,
    pub script_version_id: String,
    pub version_number: i64,
    /// OCC 计数器（W0 裁决 W0-2027-01-02-04 §四，方案 A 版本级）；
    /// 与不可变身份标识 `version_number` 分离，新建 / 恢复版本为 0，镜头写操作成功后 +1。
    pub revision: i64,
    pub total_duration_ms: Option<i64>,
    pub storyboard_status: StoryboardStatus,
    pub restored_from_version_id: Option<String>,
    pub created_by: Option<String>,
    pub created_at: String,
}

/// 镜头（`storyboard_shots`）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoryboardShot {
    pub id: String,
    pub storyboard_version_id: String,
    pub shot_number: i64,
    pub duration_ms: Option<i64>,
    pub shot_size: Option<String>,
    pub camera_movement: Option<String>,
    pub visual_description: String,
    pub voiceover: Option<String>,
    pub subtitle: Option<String>,
    pub audio_notes: Option<String>,
    pub location: Option<String>,
    pub production_notes: Option<String>,
}

/// 镜头-素材关联（`shot_assets`）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShotAsset {
    pub id: String,
    pub shot_id: String,
    pub asset_id: String,
    pub usage_type: String,
    pub created_at: String,
}

/// 分镜版本列表过滤条件。
#[derive(Debug, Clone, Default)]
pub struct StoryboardVersionListQuery {
    pub project_id: Option<String>,
}

/// 分镜版本仓储端口（端口在领域层，适配器在 infra-sqlite）。
#[allow(async_fn_in_trait)]
pub trait StoryboardRepository: Send + Sync {
    /// 插入一条分镜版本。
    async fn create_version(&self, version: &StoryboardVersion) -> Result<(), AppError>;

    /// 按 ID 查询版本；不存在返回 `Ok(None)`。
    async fn find_version(&self, id: &str) -> Result<Option<StoryboardVersion>, AppError>;

    /// 按项目过滤列出版本，版本号倒序（最新在前）。
    async fn list_versions(
        &self,
        query: &StoryboardVersionListQuery,
    ) -> Result<Vec<StoryboardVersion>, AppError>;

    /// 返回某项目下下一版本号（从 1 起）。
    async fn next_version_number(&self, project_id: &str) -> Result<i64, AppError>;

    /// 插入一条镜头。
    async fn add_shot(&self, shot: &StoryboardShot) -> Result<(), AppError>;

    /// 按 ID 查询镜头；不存在返回 `Ok(None)`。
    async fn find_shot(&self, id: &str) -> Result<Option<StoryboardShot>, AppError>;

    /// 列出某版本下全部镜头，按镜头编号升序。
    async fn list_shots(&self, version_id: &str) -> Result<Vec<StoryboardShot>, AppError>;

    /// 更新镜头可变字段；返回受影响行数。
    async fn update_shot(&self, shot: &StoryboardShot) -> Result<u64, AppError>;

    /// 删除镜头；返回受影响行数。
    async fn delete_shot(&self, id: &str) -> Result<u64, AppError>;

    /// 按给定顺序重排某版本镜头编号（单次原子更新）；返回受影响行数。
    async fn reorder_shots(
        &self,
        version_id: &str,
        ordered_shot_ids: &[String],
    ) -> Result<u64, AppError>;

    /// 乐观锁递增版本 `revision`：仅当当前 `revision = expected_revision` 时 +1；
    /// 返回受影响行数（0 表示版本不存在或版本已被并发修改）。
    async fn bump_revision(
        &self,
        version_id: &str,
        expected_revision: i64,
    ) -> Result<u64, AppError>;

    /// 插入一条镜头-素材关联。
    async fn add_asset(&self, link: &ShotAsset) -> Result<(), AppError>;

    /// 列出某镜头关联的素材。
    async fn list_shot_assets(&self, shot_id: &str) -> Result<Vec<ShotAsset>, AppError>;

    /// 删除镜头-素材关联；返回受影响行数。
    async fn remove_asset(&self, id: &str) -> Result<u64, AppError>;
}

/// 分镜域审计写端口。
#[allow(async_fn_in_trait)]
pub trait StoryboardAuditPort: Send + Sync {
    /// 记录一条追加式审计。
    async fn record(&self, entry: AuditEntry) -> Result<(), AppError>;
}
