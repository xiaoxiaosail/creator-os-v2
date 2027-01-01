//! Static dependency-boundary check for the MCP STDIO surface (docs/06 §3.2,
//! docs/07 §1.3; card W3-05 §6: "静态检查无 sqlite 依赖").
//!
//! Scans the `[dependencies]` / `[dev-dependencies]` / `[build-dependencies]`
//! blocks of the mcp-server crate and the mcp-stdio sidecar binary. Neither may
//! pull a database, business domain, infrastructure or GUI runtime.

use std::fs;
use std::path::{Path, PathBuf};

const FORBIDDEN: &[&str] = &[
    "sqlx",
    "infra-sqlite",
    "infra-storage",
    "infra-ai",
    "infra-security",
    "application",
    "domain",
    "worker",
    "tauri",
    "keyring",
    "reqwest",
    "rmcp",
];

fn manifest_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn extract_dependency_keys(manifest_text: &str) -> Vec<String> {
    let mut keys = Vec::new();
    let mut in_dependency_block = false;
    for line in manifest_text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            in_dependency_block = trimmed == "[dependencies]"
                || trimmed == "[dev-dependencies]"
                || trimmed == "[build-dependencies]";
            continue;
        }
        if in_dependency_block {
            if let Some(eq) = trimmed.find('=') {
                let key = trimmed[..eq].trim().trim_matches('"');
                if !key.is_empty() {
                    keys.push(key.to_string());
                }
            }
        }
    }
    keys
}

fn assert_no_forbidden(manifest_path: &Path) {
    let text = fs::read_to_string(manifest_path)
        .unwrap_or_else(|_| panic!("read manifest {}", manifest_path.display()));
    let keys = extract_dependency_keys(&text);
    for forbidden in FORBIDDEN {
        assert!(
            !keys.iter().any(|key| key == forbidden),
            "{} must not depend on forbidden crate '{}'",
            manifest_path.display(),
            forbidden
        );
    }
}

#[test]
fn mcp_server_and_sidecar_have_no_database_or_business_dependencies() {
    let dir = manifest_dir();
    let server_manifest = dir.join("Cargo.toml");
    let sidecar_manifest = dir.join("../../apps/mcp-stdio/Cargo.toml");
    assert_no_forbidden(&server_manifest);
    assert_no_forbidden(&sidecar_manifest);
}
