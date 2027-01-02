//! Application layer for Creator OS: use-case services, transaction orchestration and DTO
//! mapping. SQL belongs to infra-* crates, never here (docs/06 §5.3).

pub mod acceptance_engine;
pub mod account_service;
pub mod ai_review_service;
pub mod ai_task_service;
pub mod approval_service;
pub mod asset_service;
pub mod audit_service;
pub mod backup_restore_service;
pub mod experiment_service;
pub mod import_service;
pub mod job_service;
pub mod mcp_service;
pub mod ops_service;
pub mod outbox_service;
pub mod platform_service;
pub mod prediction_service;
pub mod production_service;
pub mod project_service;
pub mod provider_service;
pub mod research_service;
pub mod rich_text;
pub mod scoring_service;
pub mod script_service;
pub mod script_writeback;
pub mod skill_service;
pub mod storyboard_service;
pub mod system_service;
pub mod topic_service;
pub mod workflow_service;

pub use acceptance_engine::AcceptanceRuleEngine;
pub use account_service::{
    ArchiveAccountInput, CreateAccountInput, CreatorAccountService, UpdateAccountInput,
};
pub use ai_review_service::{AiReviewService, ReviewDecisionInput, ReviewDecisionOutcome};
pub use ai_task_service::{
    AiTaskService, ClaimOutcome, ClaimTaskInput, CreateAiTaskInput, SubmissionOutcome,
    SubmitArtifactInput, SubmitResultInput,
};
pub use approval_service::{
    ApprovalDecision, ApprovalService, ExecutionApprovalRequest, ProposeApprovalInput,
};
pub use asset_service::{
    parse_media_type, parse_storage_status, parse_storage_type, AssetService, ProjectAssetInput,
    RemoveProjectAssetInput,
};
pub use audit_service::AuditService;
pub use backup_restore_service::BackupRestoreService;
pub use experiment_service::{
    AddMetricInput, AddProjectInput, CreateExperimentRequest, CreateResultInput,
    CreateVariantInput, ExperimentService, UpdateExperimentInput,
};
pub use import_service::ImportService;
pub use job_service::{JobService, SubmitJobInput};
pub use mcp_service::{McpApprovalService, McpAuditService, McpToolCallAudit};
pub use ops_service::{
    CreateObservationInput, CreatePublishRecordInput, CreateReportInput, CreateSnapshotInput,
    ObservationPreview, OpsService, PreviewObservationRow, PreviewRowError, ReportDetail,
    ResolvedObservationRow, UpdatePublishRecordInput,
};
pub use outbox_service::OutboxService;
pub use platform_service::PlatformService;
pub use prediction_service::{
    CreateCalibrationInput, CreatePredictionModelInput, CreatePredictionRunInput,
    CreatePredictionVersionInput, ExecutePredictionInput, ExecuteResultInput,
    PredictionModelDetail, PredictionRunDetail, PredictionService, RecalculateErrorInput,
    SnapshotInput,
};
pub use production_service::{
    CreateProductionInput, NewProductionVersionInput, ProductionService,
    UpdateProductionRecordInput,
};
pub use project_service::{
    AdvanceStageInput, ArchiveProjectInput, CreateNoteInput, CreateProjectInput, CreateTaskInput,
    ProjectService, UpdateProjectInput, UpdateTaskInput,
};
pub use provider_service::{
    CreateModelInput, CreateProviderInput, ProviderService, SetCredentialInput, UpdateModelInput,
    UpdateProviderInput,
};
pub use research_service::{
    ClaimEvidenceLinkService, CreateClaimEvidenceLinkInput, CreateResearchClaimInput,
    CreateResearchEvidenceInput, CreateResearchReportInput, CreateResearchSourceInput,
    CreateResearchTaskInput, ResearchClaimService, ResearchEvidenceService, ResearchLinkService,
    ResearchReportService, ResearchSourceService, ResearchTaskService, RestoreReportVersionInput,
    ReviewResearchReportInput, TopicResearchLinkInput, UnlinkClaimEvidenceInput,
    UpdateResearchSourceInput, UpdateResearchTaskInput,
};
pub use scoring_service::{
    CreateExperimentInput, CreateModelVersionInput, CreateScoringModelInput, CreateScoringRunInput,
    ExecuteItemInput, ExecuteScoringRunInput, ScoringRunDetail, ScoringService,
    ScoringVersionDetail, VersionDimensionInput,
};
pub use script_service::{
    AddScriptVersionInput, CreateScriptInput, RestoreScriptVersionInput, ScriptService,
};
pub use script_writeback::ScriptWritebackAdapter;
pub use skill_service::SkillService;
pub use storyboard_service::{
    AddShotInput, CreateStoryboardInput, DeleteShotInput, LinkAssetInput,
    NewStoryboardVersionInput, ReorderShotsInput, ShotAssetInput, ShotDraft, StoryboardService,
    UpdateShotInput,
};
pub use system_service::SystemService;
pub use topic_service::{
    ArchiveInspirationInput, ArchiveTopicInput, ConvertInspirationInput,
    ConvertTopicToProjectInput, CreateInspirationInput, CreateTopicInput, InspirationService,
    LinkTopicProjectInput, TopicService, UnlinkTopicProjectInput, UpdateInspirationInput,
    UpdateTopicInput,
};
pub use workflow_service::{StartRunInput, WorkflowService};
