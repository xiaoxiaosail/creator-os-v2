//! System commands (composition root side).

use serde::Serialize;
use shared::error::AppError;
use shared::trace::TraceId;
use specta::Type;

/// Payload returned by the scaffold `app_ping` command.
#[derive(Debug, Clone, Serialize, Type)]
pub struct PongPayload {
    pub message: String,
    pub trace_id: String,
}

/// Temporary scaffold command proving the Rust → tauri-specta → frontend path.
///
/// Errors already travel through the unified [`AppError`] envelope; later system-domain
/// commands replace this placeholder (M0-N-09: no business commands in this card).
#[tauri::command]
pub fn app_ping() -> Result<PongPayload, AppError> {
    let trace_id = TraceId::generate();
    Ok(PongPayload {
        message: "pong".to_string(),
        trace_id: trace_id.into_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_ping_returns_pong_with_trace_id() {
        let result = app_ping().expect("ping should succeed");
        assert_eq!(result.message, "pong");
        assert!(!result.trace_id.is_empty());
    }
}
