//! Application layer for Creator OS: use-case services, transaction orchestration and DTO
//! mapping. SQL belongs to infra-* crates, never here (docs/06 §5.3).

pub mod account_service;
pub mod audit_service;
pub mod backup_restore_service;
pub mod platform_service;
pub mod project_service;
pub mod system_service;
pub mod topic_service;

pub use account_service::{
    ArchiveAccountInput, CreateAccountInput, CreatorAccountService, UpdateAccountInput,
};
pub use audit_service::AuditService;
pub use backup_restore_service::BackupRestoreService;
pub use platform_service::PlatformService;
pub use project_service::{
    AdvanceStageInput, ArchiveProjectInput, CreateNoteInput, CreateProjectInput, CreateTaskInput,
    ProjectService, UpdateProjectInput, UpdateTaskInput,
};
pub use system_service::SystemService;
pub use topic_service::{
    ArchiveInspirationInput, ArchiveTopicInput, ConvertInspirationInput,
    ConvertTopicToProjectInput, CreateInspirationInput, CreateTopicInput, InspirationService,
    TopicService, UpdateInspirationInput, UpdateTopicInput,
};
