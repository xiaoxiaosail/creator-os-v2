//! 素材导入任务域模型与端口（docs/04 §5.4 `file_import_jobs`；docs/05 §9.1；
//! docs/10 §6.2；docs/17 §5.3 / §7；W2-05）。
//!
//! 本模块只承载领域实体、稳定枚举、状态机规则、文件预检信息与仓储 / 文件操作端口；
//! 不出现 SQL、tokio、tauri 或文件系统 IO（docs/06 §5.1）。

use std::path::Path;

use serde::Serialize;

use crate::asset::{AssetMediaType, StorageRoot};
use shared::error::{AppError, ErrorCode};
use shared::pagination::{PageResult, ValidatedPage};
use shared::trace::TraceId;

/// 导入任务状态（docs/04 §5.4 `import_status`；docs/05 §9.1 状态链路）。
///
/// 合法链路：`pending → copying → verifying → completed`；任一中段态可转 `failed` /
/// `cancelled`；`failed` 仅允许经显式重试回到 `pending`；`completed` / `cancelled`
/// 为终态。非法迁移由 [`ImportStatus::transition`] 拒绝。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum ImportStatus {
    Pending,
    Copying,
    Verifying,
    Completed,
    Failed,
    Cancelled,
}

impl ImportStatus {
    pub const ALL: &'static [Self] = &[
        Self::Pending,
        Self::Copying,
        Self::Verifying,
        Self::Completed,
        Self::Failed,
        Self::Cancelled,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Copying => "copying",
            Self::Verifying => "verifying",
            Self::Completed => "completed",
            Self::Failed => "failed",
            Self::Cancelled => "cancelled",
        }
    }

    pub fn from_code(value: &str) -> Option<Self> {
        match value {
            "pending" => Some(Self::Pending),
            "copying" => Some(Self::Copying),
            "verifying" => Some(Self::Verifying),
            "completed" => Some(Self::Completed),
            "failed" => Some(Self::Failed),
            "cancelled" => Some(Self::Cancelled),
            _ => None,
        }
    }

    /// 是否为合法状态迁移。
    pub fn can_transition(&self, next: Self) -> bool {
        matches!(
            (self, next),
            (Self::Pending, Self::Copying)
                | (Self::Pending, Self::Cancelled)
                | (Self::Pending, Self::Failed)
                | (Self::Copying, Self::Verifying)
                | (Self::Copying, Self::Failed)
                | (Self::Copying, Self::Cancelled)
                | (Self::Verifying, Self::Completed)
                | (Self::Verifying, Self::Failed)
                | (Self::Verifying, Self::Cancelled)
                | // 显式重试：失败任务回到排队态
                (Self::Failed, Self::Pending)
        )
    }

    /// 校验状态迁移；非法迁移返回 `WORKFLOW_STATE_INVALID`。
    pub fn transition(&self, next: Self, trace: &TraceId) -> Result<(), AppError> {
        if self.can_transition(next) {
            Ok(())
        } else {
            Err(AppError::from_code(
                ErrorCode::WORKFLOW_STATE_INVALID,
                trace.clone(),
            ))
        }
    }

    /// 终态：完成 / 已取消。
    pub fn is_terminal(self) -> bool {
        matches!(self, Self::Completed | Self::Cancelled)
    }

    /// 进行中态：排队 / 复制 / 校验；重启恢复只回收这些状态。
    pub fn is_active(self) -> bool {
        matches!(self, Self::Pending | Self::Copying | Self::Verifying)
    }
}

/// 从文件名提取小写扩展名（不含点）；无扩展名返回 `None`。
pub fn extension_of(file_name: &str) -> Option<String> {
    Path::new(file_name)
        .extension()
        .and_then(|ext| ext.to_str())
        .map(str::to_lowercase)
}

/// 按扩展名推导媒体类型（未知类型归 `other`，不在预检阶段拒绝）。
pub fn media_type_for_extension(extension: Option<&str>) -> AssetMediaType {
    let ext = extension.unwrap_or("").to_lowercase();
    match ext.as_str() {
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "svg" => AssetMediaType::Image,
        "mp4" | "mov" | "avi" | "mkv" | "webm" | "m4v" | "flv" => AssetMediaType::Video,
        "mp3" | "wav" | "aac" | "flac" | "ogg" | "m4a" => AssetMediaType::Audio,
        "pdf" => AssetMediaType::Pdf,
        "doc" | "docx" => AssetMediaType::Word,
        "xls" | "xlsx" | "csv" => AssetMediaType::Excel,
        "txt" | "md" => AssetMediaType::Text,
        "html" | "htm" => AssetMediaType::Webpage,
        _ => AssetMediaType::Other,
    }
}

/// 按扩展名推断 MIME 类型；无法推断返回 `None`。
pub fn mime_for_extension(extension: Option<&str>) -> Option<String> {
    let ext = extension.unwrap_or("").to_lowercase();
    let mime = match ext.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "bmp" => "image/bmp",
        "svg" => "image/svg+xml",
        "mp4" => "video/mp4",
        "mov" => "video/quicktime",
        "avi" => "video/x-msvideo",
        "mkv" => "video/x-matroska",
        "webm" => "video/webm",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "aac" => "audio/aac",
        "flac" => "audio/flac",
        "ogg" => "audio/ogg",
        "m4a" => "audio/mp4",
        "pdf" => "application/pdf",
        "doc" => "application/msword",
        "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "xls" => "application/vnd.ms-excel",
        "xlsx" => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        "csv" => "text/csv",
        "txt" => "text/plain",
        "md" => "text/markdown",
        "html" | "htm" => "text/html",
        _ => return None,
    };
    Some(mime.to_owned())
}

/// 预检阶段读取到的源文件元信息（事务外由存储适配器产生）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceFileInfo {
    pub file_name: String,
    pub file_size: i64,
    pub extension: Option<String>,
    pub mime_type: Option<String>,
    pub media_type: AssetMediaType,
}

/// 导入任务查询条件（docs/17 §5.3）。
#[derive(Debug, Clone, Default)]
pub struct ImportListQuery {
    pub status: Option<ImportStatus>,
}

/// 文件导入任务记录（docs/04 §5.4 `file_import_jobs`）。
///
/// `source_path` 仅作为导入来源留痕，不作为素材定位；素材位置以
/// `assets / asset_locations` 的相对路径为准。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ImportJob {
    pub id: String,
    pub source_path: String,
    pub target_storage_id: String,
    pub asset_id: Option<String>,
    pub status: ImportStatus,
    pub progress: i32,
    pub original_file_name: String,
    pub file_name: Option<String>,
    pub file_extension: Option<String>,
    pub mime_type: Option<String>,
    pub file_size: Option<i64>,
    pub sha256: Option<String>,
    pub media_type: Option<AssetMediaType>,
    /// 缩略图在存储根下的相对路径；未生成时为 `None`。
    pub thumbnail_relative_path: Option<String>,
    /// `generated` / `unavailable`（FFmpeg 缺失或失败降级）/ `skipped`。
    pub thumbnail_status: Option<String>,
    pub error_message: Option<String>,
    pub error_code: Option<String>,
    pub attempt_count: i32,
    pub created_at: String,
    pub completed_at: Option<String>,
    pub updated_at: String,
}

/// 导入文件操作端口（在事务外调用；docs/06 §7.1、§7.3、§12.4）。
///
/// 实现方在边界完成路径安全收口、存在性 / 大小校验、哈希计算、文件复制与可选缩略图；
/// 对外错误只携带冻结错误码，不暴露路径或内部细节。
pub trait ImportStoragePort {
    /// 预检源文件：存在性、是否普通文件、大小、扩展名 / 媒体类型 / MIME。
    fn inspect_source(
        &self,
        source_path: &str,
    ) -> impl std::future::Future<Output = Result<SourceFileInfo, AppError>> + Send;

    /// 计算源文件 SHA-256（事务外只读）。
    fn hash_source(
        &self,
        source_path: &str,
    ) -> impl std::future::Future<Output = Result<String, AppError>> + Send;

    /// 计算已落库副本（根下相对路径）的 SHA-256，用于复制后校验比对。
    fn hash_location(
        &self,
        root: &StorageRoot,
        relative_path: &str,
    ) -> impl std::future::Future<Output = Result<String, AppError>> + Send;

    /// 把源文件复制到目标存储根下的相对路径；父目录由实现方确保存在。
    fn copy_into(
        &self,
        root: &StorageRoot,
        relative_path: &str,
        source_path: &str,
    ) -> impl std::future::Future<Output = Result<(), AppError>> + Send;

    /// 可选缩略图生成；FFmpeg 缺失或生成失败时返回 `Ok(None)` 降级，不使导入失败。
    /// 成功时返回缩略图在存储根下的相对路径。
    fn generate_thumbnail(
        &self,
        root: &StorageRoot,
        source_relative_path: &str,
    ) -> impl std::future::Future<Output = Result<Option<String>, AppError>> + Send;
}

/// 导入任务仓储端口。
pub trait ImportJobRepository {
    /// 插入一条导入任务记录。
    fn create(
        &self,
        job: &ImportJob,
    ) -> impl std::future::Future<Output = Result<(), AppError>> + Send;

    /// 按 ID 查询；不存在返回 `Ok(None)`。
    fn find_by_id(
        &self,
        id: &str,
    ) -> impl std::future::Future<Output = Result<Option<ImportJob>, AppError>> + Send;

    /// 分页查询导入任务，最新创建在前。
    fn list(
        &self,
        query: &ImportListQuery,
        page: &ValidatedPage,
    ) -> impl std::future::Future<Output = Result<PageResult<ImportJob>, AppError>> + Send;

    /// 全量更新任务记录（状态 / 进度 / 错误 / 资产 / 缩略图等；调用方须先过状态机校验）。
    fn update(
        &self,
        job: &ImportJob,
    ) -> impl std::future::Future<Output = Result<(), AppError>> + Send;

    /// 重启恢复：把残留进行中态（`copying` / `verifying`）任务重置回 `pending`；
    /// 返回被回收的任务 ID 列表（docs/10 §6.2）。
    fn recover_interrupted(
        &self,
        now: &str,
    ) -> impl std::future::Future<Output = Result<Vec<String>, AppError>> + Send;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_enums_roundtrip() {
        for s in ImportStatus::ALL {
            assert_eq!(ImportStatus::from_code(s.as_str()), Some(*s));
        }
        assert_eq!(ImportStatus::from_code("unknown"), None);
    }

    #[test]
    fn transitions_follow_import_pipeline() {
        assert!(ImportStatus::Pending.can_transition(ImportStatus::Copying));
        assert!(ImportStatus::Copying.can_transition(ImportStatus::Verifying));
        assert!(ImportStatus::Verifying.can_transition(ImportStatus::Completed));
        assert!(ImportStatus::Pending.can_transition(ImportStatus::Cancelled));
        assert!(ImportStatus::Copying.can_transition(ImportStatus::Failed));
        assert!(ImportStatus::Failed.can_transition(ImportStatus::Pending));
        // 终态不可回退，不可跳过阶段
        assert!(!ImportStatus::Completed.can_transition(ImportStatus::Pending));
        assert!(!ImportStatus::Cancelled.can_transition(ImportStatus::Pending));
        assert!(!ImportStatus::Pending.can_transition(ImportStatus::Verifying));
        assert!(!ImportStatus::Verifying.can_transition(ImportStatus::Copying));
        assert!(!ImportStatus::Completed.can_transition(ImportStatus::Failed));
    }

    #[test]
    fn extension_and_media_type_detection() {
        assert_eq!(extension_of("素材 01.mp4"), Some("mp4".to_owned()));
        assert_eq!(extension_of("noext"), None);
        assert_eq!(media_type_for_extension(Some("MP4")), AssetMediaType::Video);
        assert_eq!(media_type_for_extension(Some("zip")), AssetMediaType::Other);
        assert_eq!(
            mime_for_extension(Some("pdf")),
            Some("application/pdf".to_owned())
        );
        assert_eq!(mime_for_extension(Some("zip")), None);
    }
}
