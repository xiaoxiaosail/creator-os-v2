//! Trace correlation ID propagated through the command call chain (docs/17 §3.2).

use serde::{Deserialize, Serialize};
use specta::Type;
use uuid::Uuid;

/// Opaque correlation ID (UUID v4) attached to every `AppError` and audit record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(transparent)]
pub struct TraceId(String);

impl TraceId {
    /// Generates a fresh UUID v4 trace ID.
    pub fn generate() -> Self {
        Self(Uuid::new_v4().to_string())
    }

    /// Wraps an existing ID string. Returns `None` when the input is empty or
    /// whitespace-only (W10-PR16-05: trace ID must be non-empty).
    pub fn try_new(id: String) -> Option<Self> {
        (!id.trim().is_empty()).then_some(Self(id))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Consumes the ID into its inner string.
    pub fn into_string(self) -> String {
        self.0
    }
}

impl Default for TraceId {
    fn default() -> Self {
        Self::generate()
    }
}

impl std::fmt::Display for TraceId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl From<TraceId> for String {
    fn from(value: TraceId) -> Self {
        value.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generate_is_non_empty_and_unique() {
        let a = TraceId::generate();
        let b = TraceId::generate();
        assert!(!a.as_str().is_empty());
        assert_ne!(a, b);
    }

    #[test]
    fn serializes_as_plain_string() {
        let id = TraceId::try_new("01JTRACE0000000000000000000".to_string())
            .expect("non-empty trace id");
        let value = serde_json::to_value(&id).expect("serialize");
        assert_eq!(
            value,
            serde_json::Value::from("01JTRACE0000000000000000000")
        );
        let restored: TraceId = serde_json::from_value(value).expect("deserialize");
        assert_eq!(restored, id);
    }

    #[test]
    fn rejects_empty_or_whitespace_only_id() {
        assert!(TraceId::try_new(String::new()).is_none());
        assert!(TraceId::try_new("   ".to_string()).is_none());
    }
}
