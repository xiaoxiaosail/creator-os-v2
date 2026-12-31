//! Application layer for Creator OS: use-case services, transaction orchestration and DTO
//! mapping. SQL belongs to infra-* crates, never here (docs/06 §5.3).

pub mod audit_service;

pub use audit_service::AuditService;
