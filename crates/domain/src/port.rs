//! Port traits owned by the domain layer (docs/06 §5.1, M0-N-08).
//!
//! The application layer orchestrates through these traits; `infra-*` crates provide the
//! adapters that implement them. Ports must not leak infrastructure types into the
//! domain or application layers.

use shared::audit::AuditEntry;
use shared::error::AppError;

/// System clock port; all timestamps are produced as UTC ISO-8601 strings.
pub trait Clock {
    /// Current time as an RFC 3339 UTC string.
    fn now_iso(&self) -> String;
}

/// Identifier generator port (UUID v4).
pub trait IdGenerator {
    /// Generates a new identifier string.
    fn new_id(&self) -> String;
}

/// Audit write port: persists one append-only audit record.
pub trait AuditPort {
    /// Records an audit entry; implementations redact snapshots before persistence.
    fn record(&self, entry: AuditEntry) -> Result<(), AppError>;
}

/// Transaction boundary port (docs/06 §5.4, docs/04 V1.2.13).
///
/// The SQLite adapter implements this over a SQLx transaction; application services
/// drive the boundary through [`in_transaction`]. No AI calls, network requests, file
/// IO, hashing or backups may run inside the transaction.
pub trait UnitOfWork {
    /// Error type returned by transaction operations.
    type Error;

    /// Opens a new transaction.
    fn begin(&mut self) -> Result<(), Self::Error>;
    /// Commits the transaction; called only when the use-case closure returned `Ok`.
    fn commit(&mut self) -> Result<(), Self::Error>;
    /// Rolls the transaction back; called on closure failure or commit failure.
    fn rollback(&mut self) -> Result<(), Self::Error>;
}

/// Runs `f` inside a transaction: begin → `f` → commit on `Ok`, rollback on `Err`.
///
/// If the closure fails, the transaction is rolled back. A commit failure also triggers
/// a best-effort rollback before the error is propagated.
pub fn in_transaction<U, E, F, T>(uow: &mut U, f: F) -> Result<T, E>
where
    U: UnitOfWork<Error = E>,
    F: FnOnce() -> Result<T, E>,
{
    uow.begin()?;
    match f() {
        Ok(value) => {
            if let Err(err) = uow.commit() {
                let _ = uow.rollback();
                return Err(err);
            }
            Ok(value)
        }
        Err(err) => {
            let _ = uow.rollback();
            Err(err)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use shared::error::{AppError, ErrorCode};
    use shared::trace::TraceId;

    struct FakeUow {
        began: usize,
        commits: usize,
        rollbacks: usize,
        should_fail_commit: bool,
    }

    impl FakeUow {
        fn new(should_fail_commit: bool) -> Self {
            Self {
                began: 0,
                commits: 0,
                rollbacks: 0,
                should_fail_commit,
            }
        }
    }

    impl UnitOfWork for FakeUow {
        type Error = AppError;

        fn begin(&mut self) -> Result<(), Self::Error> {
            self.began += 1;
            Ok(())
        }

        fn commit(&mut self) -> Result<(), Self::Error> {
            self.commits += 1;
            if self.should_fail_commit {
                Err(AppError::from_code(
                    ErrorCode::INTERNAL_ERROR,
                    TraceId::generate(),
                ))
            } else {
                Ok(())
            }
        }

        fn rollback(&mut self) -> Result<(), Self::Error> {
            self.rollbacks += 1;
            Ok(())
        }
    }

    #[test]
    fn commits_when_closure_succeeds() {
        let mut uow = FakeUow::new(false);
        let result = in_transaction(&mut uow, || Ok::<u32, AppError>(42));
        assert_eq!(result, Ok(42));
        assert_eq!(uow.began, 1);
        assert_eq!(uow.commits, 1);
        assert_eq!(uow.rollbacks, 0);
    }

    #[test]
    fn rolls_back_when_closure_fails() {
        let mut uow = FakeUow::new(false);
        let err = AppError::from_code(ErrorCode::CONFLICT, TraceId::generate());
        let result: Result<(), AppError> = in_transaction(&mut uow, || Err(err));
        assert!(result.is_err());
        assert_eq!(uow.began, 1);
        assert_eq!(uow.commits, 0);
        assert_eq!(uow.rollbacks, 1);
    }

    #[test]
    fn rolls_back_when_commit_fails() {
        let mut uow = FakeUow::new(true);
        let result = in_transaction(&mut uow, || Ok::<u32, AppError>(1));
        assert!(result.is_err());
        assert_eq!(uow.commits, 1);
        assert_eq!(uow.rollbacks, 1);
    }
}
