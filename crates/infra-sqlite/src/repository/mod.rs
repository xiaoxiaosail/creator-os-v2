//! SQLite repository adapters implementing domain ports.

pub mod ai_approval;
pub mod ai_task;
pub mod audit_logs;
pub mod background_job;
pub mod backup;
pub mod idempotency;
pub mod migrations;
pub mod notifications;
pub mod outbox;
pub mod provider;
pub mod route;
pub mod settings;
pub mod skill;
pub mod system_logs;
pub mod workflow_definition;
pub mod workflow_run;

pub use ai_approval::SqliteAiApprovalRepository;
pub use ai_task::SqliteAiTaskRepository;
pub use audit_logs::SqliteAuditLogRepository;
pub use background_job::SqliteBackgroundJobRepository;
pub use backup::SqliteBackupRepository;
pub use idempotency::SqliteIdempotencyRepository;
pub use migrations::SqliteMigrationRepository;
pub use notifications::SqliteNotificationRepository;
pub use outbox::SqliteOutboxRepository;
pub use provider::SqliteProviderRepository;
pub use route::SqliteModelRouteRepository;
pub use settings::SqliteSettingsRepository;
pub use skill::SqliteSkillRepository;
pub use system_logs::SqliteSystemLogRepository;
pub use workflow_definition::SqliteWorkflowDefinitionRepository;
pub use workflow_run::SqliteWorkflowRunRepository;
