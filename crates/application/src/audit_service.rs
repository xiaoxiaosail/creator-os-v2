//! Application-level audit writer.
//!
//! Persistence goes through the domain [`AuditPort`](domain::port::AuditPort); the
//! concrete SQLite adapter is injected by the composition root (M0-N-08). This service
//! only assembles the [`AuditEntry`] and delegates the append-only write.

use domain::port::AuditPort;
use shared::audit::AuditEntry;
use shared::error::AppError;

/// Delegates audit recording to the injected audit port.
pub struct AuditService<P> {
    port: P,
}

impl<P: AuditPort> AuditService<P> {
    pub fn new(port: P) -> Self {
        Self { port }
    }

    /// Records one audit entry via the port.
    pub fn record(&self, entry: AuditEntry) -> Result<(), AppError> {
        self.port.record(entry)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use shared::audit::{ActorType, OperationStatus};
    use shared::error::ErrorCode;

    struct FakeAuditPort {
        fail: bool,
    }

    impl AuditPort for FakeAuditPort {
        fn record(&self, _entry: AuditEntry) -> Result<(), AppError> {
            if self.fail {
                Err(AppError::from_code(
                    ErrorCode::INTERNAL_ERROR,
                    shared::trace::TraceId::generate(),
                ))
            } else {
                Ok(())
            }
        }
    }

    #[test]
    fn delegates_entry_to_port() {
        let port = FakeAuditPort { fail: false };
        let service = AuditService::new(port);
        let entry = AuditEntry::new(
            ActorType::User,
            "project.archive",
            "content_project",
            OperationStatus::Success,
            None,
            None,
        );
        service.record(entry).expect("audit write succeeds");
    }

    #[test]
    fn propagates_port_failure() {
        let port = FakeAuditPort { fail: true };
        let service = AuditService::new(port);
        let entry = AuditEntry::new(
            ActorType::System,
            "backup.run",
            "backup_record",
            OperationStatus::Failure,
            None,
            None,
        );
        let err = service.record(entry).expect_err("must propagate");
        assert_eq!(err.code, "INTERNAL_ERROR");
    }
}
