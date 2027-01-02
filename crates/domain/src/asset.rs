//! 存储根与素材域模型与端口（docs/04 §5.4、V1.2.4 F/V1.2.9–V1.2.11；
//! docs/02 ASSET-001–003；docs/06 第 7 章、§12.4；W0 裁决 W0-2027-01-01-W2-04）。
//!
//! 本模块只承载领域实体、稳定枚举、路径安全规则与仓储 / 探测端口；不出现 SQL、
//! tokio、tauri 或文件系统 IO（docs/06 §5.1）。

use serde::Serialize;
use shared::audit::AuditEntry;
use shared::error::AppError;
use shared::pagination::{PageResult, ValidatedPage};

/// 存储根类型（W0 裁决：local / nas）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum StorageType {
    Local,
    Nas,
}

impl StorageType {
    pub const ALL: &'static [Self] = &[Self::Local, Self::Nas];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Local => "local",
            Self::Nas => "nas",
        }
    }

    pub fn from_code(value: &str) -> Option<Self> {
        match value {
            "local" => Some(Self::Local),
            "nas" => Some(Self::Nas),
            _ => None,
        }
    }
}

/// 存储根在线状态（W0 裁决：online / offline；初始 offline）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum StorageRootStatus {
    Online,
    Offline,
}

impl StorageRootStatus {
    pub const ALL: &'static [Self] = &[Self::Online, Self::Offline];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Online => "online",
            Self::Offline => "offline",
        }
    }

    pub fn from_code(value: &str) -> Option<Self> {
        match value {
            "online" => Some(Self::Online),
            "offline" => Some(Self::Offline),
            _ => None,
        }
    }
}

/// 素材存储状态（docs/02 ASSET-001 五种文件状态；W0 裁决 snake_case）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum AssetStorageStatus {
    Online,
    Offline,
    PendingSync,
    PathInvalid,
    Migrating,
}

impl AssetStorageStatus {
    pub const ALL: &'static [Self] = &[
        Self::Online,
        Self::Offline,
        Self::PendingSync,
        Self::PathInvalid,
        Self::Migrating,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Online => "online",
            Self::Offline => "offline",
            Self::PendingSync => "pending_sync",
            Self::PathInvalid => "path_invalid",
            Self::Migrating => "migrating",
        }
    }

    pub fn from_code(value: &str) -> Option<Self> {
        match value {
            "online" => Some(Self::Online),
            "offline" => Some(Self::Offline),
            "pending_sync" => Some(Self::PendingSync),
            "path_invalid" => Some(Self::PathInvalid),
            "migrating" => Some(Self::Migrating),
            _ => None,
        }
    }

    /// 按 W0 裁决派生：至少一个 location 为 available → online；全部 unavailable → offline。
    pub fn derive(availabilities: &[LocationAvailability]) -> Self {
        if availabilities.contains(&LocationAvailability::Available) {
            Self::Online
        } else {
            Self::Offline
        }
    }
}

/// 物理副本可用状态（W0 裁决：available / unavailable）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum LocationAvailability {
    Available,
    Unavailable,
}

impl LocationAvailability {
    pub const ALL: &'static [Self] = &[Self::Available, Self::Unavailable];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Available => "available",
            Self::Unavailable => "unavailable",
        }
    }

    pub fn from_code(value: &str) -> Option<Self> {
        match value {
            "available" => Some(Self::Available),
            "unavailable" => Some(Self::Unavailable),
            _ => None,
        }
    }
}

/// 素材媒体类型（W0 裁决：九种取值）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum AssetMediaType {
    Image,
    Video,
    Audio,
    Pdf,
    Word,
    Excel,
    Text,
    Webpage,
    Other,
}

impl AssetMediaType {
    pub const ALL: &'static [Self] = &[
        Self::Image,
        Self::Video,
        Self::Audio,
        Self::Pdf,
        Self::Word,
        Self::Excel,
        Self::Text,
        Self::Webpage,
        Self::Other,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Image => "image",
            Self::Video => "video",
            Self::Audio => "audio",
            Self::Pdf => "pdf",
            Self::Word => "word",
            Self::Excel => "excel",
            Self::Text => "text",
            Self::Webpage => "webpage",
            Self::Other => "other",
        }
    }

    pub fn from_code(value: &str) -> Option<Self> {
        match value {
            "image" => Some(Self::Image),
            "video" => Some(Self::Video),
            "audio" => Some(Self::Audio),
            "pdf" => Some(Self::Pdf),
            "word" => Some(Self::Word),
            "excel" => Some(Self::Excel),
            "text" => Some(Self::Text),
            "webpage" => Some(Self::Webpage),
            "other" => Some(Self::Other),
            _ => None,
        }
    }
}

/// 标签状态（docs/04 V1.2.9）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum TagStatus {
    Active,
    Archived,
}

impl TagStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Archived => "archived",
        }
    }
}

/// 校验相对路径安全性（docs/06 §12.4、W0 裁决）：
/// 拒绝绝对路径、盘符路径、UNC 设备路径、`..` 穿越与 NUL 字节。
pub fn is_safe_relative_path(path: &str) -> bool {
    if path.is_empty() || path.contains('\0') {
        return false;
    }
    // 绝对 POSIX / UNC / Windows 盘符路径均不允许。
    if path.starts_with('/')
        || path.starts_with('\\')
        || path.starts_with("//")
        || path.starts_with("\\\\")
    {
        return false;
    }
    let bytes = path.as_bytes();
    if bytes.len() >= 2 && bytes[1] == b':' && bytes[0].is_ascii_alphabetic() {
        return false;
    }
    path.split(['/', '\\']).all(|segment| {
        !segment.is_empty() && segment != "." && segment != ".." && !segment.contains(':')
    })
}

/// 存储根配置（docs/04 §5.4、V1.2.4 F）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StorageRoot {
    pub id: String,
    pub storage_name: String,
    pub storage_type: StorageType,
    /// 根路径配置：允许本机绝对路径或 NAS/SMB UNC 路径；不对外暴露为素材定位。
    pub root_path: String,
    pub priority: i32,
    pub status: StorageRootStatus,
    pub last_checked_at: Option<String>,
    pub last_error: Option<String>,
    pub capabilities_json: Option<String>,
    pub is_default: bool,
    pub created_at: String,
    pub updated_at: String,
}

/// 逻辑素材身份（docs/04 §5.4、V1.2.4 F）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Asset {
    pub id: String,
    pub file_name: String,
    pub original_file_name: String,
    pub file_extension: Option<String>,
    pub mime_type: Option<String>,
    pub file_size: i64,
    pub sha256: Option<String>,
    pub media_type: AssetMediaType,
    pub duration_ms: Option<i64>,
    pub width: Option<i32>,
    pub height: Option<i32>,
    pub storage_status: AssetStorageStatus,
    pub archived_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

/// 素材物理位置（一个素材允许多个副本）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AssetLocation {
    pub id: String,
    pub asset_id: String,
    pub storage_root_id: String,
    pub relative_path: String,
    pub availability_status: LocationAvailability,
    pub last_checked_at: Option<String>,
    pub created_at: String,
}

/// 素材哈希记录（P0 仅 sha256）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AssetHash {
    pub id: String,
    pub asset_id: String,
    pub algorithm: String,
    pub digest: String,
    pub verified_at: Option<String>,
    pub created_at: String,
}

/// 项目 ↔ 素材关联（docs/04 §5.4 project_assets）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ProjectAssetLink {
    pub id: String,
    pub project_id: String,
    pub asset_id: String,
    pub usage_type: String,
    pub description: Option<String>,
    pub created_at: String,
}

/// 素材被引用计数（删除前引用检查；docs/02 ASSET-002、docs/06 §7.3、§16.3）。
/// P0 口径：统计本内容域已落地的关联表——项目关联 `project_assets`、镜头关联
/// `shot_assets`。研究资料 `document_asset_id` 为研究域软引用（无外键约束），
/// 不在本卡跨模块查表；其他域引用随对应卡落地后接入。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct AssetReferences {
    pub project_count: i64,
    pub shot_count: i64,
}

impl AssetReferences {
    /// 是否存在任一有效引用。
    pub fn has_reference(&self) -> bool {
        self.project_count > 0 || self.shot_count > 0
    }
}

/// 全局标签（docs/04 V1.2.9）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Tag {
    pub id: String,
    pub tag_code: String,
    pub tag_name: String,
    pub tag_category: Option<String>,
    pub description: Option<String>,
    pub status: TagStatus,
    pub created_at: String,
    pub updated_at: String,
}

/// 素材查询条件（docs/17 §5.3 + W0 裁决）。
#[derive(Debug, Clone, Default)]
pub struct AssetListQuery {
    pub keyword: Option<String>,
    pub media_type: Option<AssetMediaType>,
    pub storage_status: Option<AssetStorageStatus>,
    pub tag_id: Option<String>,
    pub project_id: Option<String>,
}

/// 文件探测结果（由 infra-storage 适配器在事务外产生）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StorageProbeResult {
    pub exists: bool,
    pub sha256: Option<String>,
    /// 仅用于写入 `storage_roots.last_error` 的安全错误摘要；不含内部路径/堆栈。
    pub error: Option<String>,
}

/// 存储探测端口（docs/06 §7.1、§12.4；在事务外调用）。
pub trait StorageProbePort {
    /// 测试存储根是否可达。
    fn test_root(
        &self,
        root: &StorageRoot,
    ) -> impl std::future::Future<Output = Result<(), AppError>> + Send;

    /// 校验相对路径并探测文件存在与 sha256。
    fn probe_location(
        &self,
        root: &StorageRoot,
        relative_path: &str,
    ) -> impl std::future::Future<Output = Result<StorageProbeResult, AppError>> + Send;
}

/// 存储根仓储端口。
pub trait StorageRootRepository {
    fn list(
        &self,
        page: &ValidatedPage,
    ) -> impl std::future::Future<Output = Result<PageResult<StorageRoot>, AppError>> + Send;
    fn find_by_id(
        &self,
        id: &str,
    ) -> impl std::future::Future<Output = Result<Option<StorageRoot>, AppError>> + Send;
    fn create(
        &self,
        root: &StorageRoot,
    ) -> impl std::future::Future<Output = Result<(), AppError>> + Send;
    fn update(
        &self,
        root: &StorageRoot,
    ) -> impl std::future::Future<Output = Result<(), AppError>> + Send;
    fn update_probe_status(
        &self,
        id: &str,
        status: StorageRootStatus,
        last_error: Option<&str>,
        checked_at: &str,
    ) -> impl std::future::Future<Output = Result<StorageRoot, AppError>> + Send;
}

/// 素材 / 位置 / 哈希 / 元数据 / 项目关联仓储端口。
pub trait AssetRepository {
    fn list(
        &self,
        query: &AssetListQuery,
        page: &ValidatedPage,
    ) -> impl std::future::Future<Output = Result<PageResult<Asset>, AppError>> + Send;
    fn find_by_id(
        &self,
        id: &str,
    ) -> impl std::future::Future<Output = Result<Option<Asset>, AppError>> + Send;
    fn find_by_sha256(
        &self,
        digest: &str,
    ) -> impl std::future::Future<Output = Result<Vec<Asset>, AppError>> + Send;
    fn create(
        &self,
        asset: &Asset,
    ) -> impl std::future::Future<Output = Result<(), AppError>> + Send;
    fn archive(
        &self,
        id: &str,
        archived_at: &str,
    ) -> impl std::future::Future<Output = Result<Asset, AppError>> + Send;
    fn save_sha256_hash(
        &self,
        asset_id: &str,
        digest: &str,
        verified_at: Option<&str>,
        created_at: &str,
    ) -> impl std::future::Future<Output = Result<(), AppError>> + Send;
    fn list_locations(
        &self,
        asset_id: &str,
    ) -> impl std::future::Future<Output = Result<Vec<AssetLocation>, AppError>> + Send;
    fn find_location_by_id(
        &self,
        id: &str,
    ) -> impl std::future::Future<Output = Result<Option<AssetLocation>, AppError>> + Send;
    fn create_location(
        &self,
        location: &AssetLocation,
    ) -> impl std::future::Future<Output = Result<(), AppError>> + Send;
    fn update_location_status(
        &self,
        id: &str,
        availability: LocationAvailability,
        checked_at: &str,
    ) -> impl std::future::Future<Output = Result<AssetLocation, AppError>> + Send;
    fn update_storage_status(
        &self,
        asset_id: &str,
        status: AssetStorageStatus,
    ) -> impl std::future::Future<Output = Result<Asset, AppError>> + Send;
    fn metadata_exists(
        &self,
        asset_id: &str,
    ) -> impl std::future::Future<Output = Result<bool, AppError>> + Send;
    fn project_asset_exists(
        &self,
        asset_id: &str,
    ) -> impl std::future::Future<Output = Result<bool, AppError>> + Send;
    /// 建立项目 ↔ 素材关联（W0 裁决 W0-2027-01-02-04 §二）。
    fn add_project_link(
        &self,
        link: &ProjectAssetLink,
    ) -> impl std::future::Future<Output = Result<(), AppError>> + Send;
    /// 移除项目 ↔ 素材关联；返回受影响行数（0 表示关联不存在）。
    fn remove_project_link(
        &self,
        project_id: &str,
        asset_id: &str,
    ) -> impl std::future::Future<Output = Result<u64, AppError>> + Send;
    /// 重新定位物理位置：更新存储根与相对路径，并写入本次探测可用性。
    fn relocate_location(
        &self,
        id: &str,
        storage_root_id: &str,
        relative_path: &str,
        availability: LocationAvailability,
        checked_at: &str,
    ) -> impl std::future::Future<Output = Result<AssetLocation, AppError>> + Send;
    /// 统计素材在本内容域各关联表中的引用数量。
    fn reference_summary(
        &self,
        asset_id: &str,
    ) -> impl std::future::Future<Output = Result<AssetReferences, AppError>> + Send;
    /// 删除素材记录及其自有关联（位置 / 标签 / 元数据 / 哈希）；调用方须先完成引用检查。
    fn delete_asset(
        &self,
        asset_id: &str,
    ) -> impl std::future::Future<Output = Result<(), AppError>> + Send;
}

/// 标签字典与素材标签关联仓储端口。
pub trait AssetTagRepository {
    fn find_tags_by_ids(
        &self,
        ids: &[String],
    ) -> impl std::future::Future<Output = Result<Vec<Tag>, AppError>> + Send;
    fn list_tags_for_asset(
        &self,
        asset_id: &str,
    ) -> impl std::future::Future<Output = Result<Vec<Tag>, AppError>> + Send;
    fn replace_tags(
        &self,
        asset_id: &str,
        tag_ids: &[String],
        created_at: &str,
    ) -> impl std::future::Future<Output = Result<(), AppError>> + Send;
    /// 列出全部标签字典（active / archived）。
    fn list_tags(&self) -> impl std::future::Future<Output = Result<Vec<Tag>, AppError>> + Send;
    fn find_tag_by_id(
        &self,
        id: &str,
    ) -> impl std::future::Future<Output = Result<Option<Tag>, AppError>> + Send;
    fn find_tag_by_code(
        &self,
        code: &str,
    ) -> impl std::future::Future<Output = Result<Option<Tag>, AppError>> + Send;
    fn create_tag(
        &self,
        tag: &Tag,
    ) -> impl std::future::Future<Output = Result<(), AppError>> + Send;
    fn update_tag(
        &self,
        tag: &Tag,
    ) -> impl std::future::Future<Output = Result<(), AppError>> + Send;
    fn archive_tag(
        &self,
        id: &str,
        archived_at: &str,
    ) -> impl std::future::Future<Output = Result<Tag, AppError>> + Send;
}

/// 素材域审计写入端口。
pub trait AssetAuditPort {
    fn record(
        &self,
        entry: AuditEntry,
    ) -> impl std::future::Future<Output = Result<(), AppError>> + Send;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enums_roundtrip() {
        for s in StorageType::ALL {
            assert_eq!(StorageType::from_code(s.as_str()), Some(*s));
        }
        for s in StorageRootStatus::ALL {
            assert_eq!(StorageRootStatus::from_code(s.as_str()), Some(*s));
        }
        for s in AssetStorageStatus::ALL {
            assert_eq!(AssetStorageStatus::from_code(s.as_str()), Some(*s));
        }
        for s in LocationAvailability::ALL {
            assert_eq!(LocationAvailability::from_code(s.as_str()), Some(*s));
        }
        for s in AssetMediaType::ALL {
            assert_eq!(AssetMediaType::from_code(s.as_str()), Some(*s));
        }
        assert_eq!(AssetMediaType::from_code("unknown"), None);
    }

    #[test]
    fn storage_status_derives_from_locations() {
        assert_eq!(
            AssetStorageStatus::derive(&[LocationAvailability::Unavailable]),
            AssetStorageStatus::Offline
        );
        assert_eq!(
            AssetStorageStatus::derive(&[
                LocationAvailability::Unavailable,
                LocationAvailability::Available,
            ]),
            AssetStorageStatus::Online
        );
    }

    #[test]
    fn relative_path_rejects_absolute_traversal_and_unc() {
        for bad in [
            "/etc/passwd",
            "\\server\\share\\file",
            "C:\\Users\\file.png",
            "a/../b.png",
            "../secret.txt",
            "a/b/..",
            "./a.png",
            "a//b.png",
            "a\0b.png",
            "",
        ] {
            assert!(!is_safe_relative_path(bad), "should reject: {bad}");
        }
        for good in ["clip.mp4", "2026/12/clip_01.mp4", "assets/图片.png"] {
            assert!(is_safe_relative_path(good), "should accept: {good}");
        }
    }
}
