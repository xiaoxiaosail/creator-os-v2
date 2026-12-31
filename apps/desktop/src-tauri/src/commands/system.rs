//! System commands.

/// Temporary scaffold example command proving the Rust -> tauri-specta -> frontend path.
///
/// Non-frozen: later cards replace or remove `app_ping` and regenerate the bindings.
#[tauri::command]
pub fn app_ping() -> Result<String, String> {
    Ok("pong".to_string())
}

#[cfg(test)]
mod tests {
    use super::app_ping;

    #[test]
    fn app_ping_returns_pong() {
        assert_eq!(app_ping(), Ok("pong".to_string()));
    }
}
