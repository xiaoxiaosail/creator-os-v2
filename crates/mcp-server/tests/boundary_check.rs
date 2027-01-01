//! Static dependency-boundary check for the MCP adapter surface (docs/06 §3.2,
//! docs/07 §1.3; cards W3-05/W3-06).
//!
//! Scans the mcp-server crate manifest and source tree plus the mcp-stdio
//! sidecar manifest. Neither may pull a database, business domain,
//! infrastructure, GUI runtime or the rejected `rmcp` framework.

use std::fs;
use std::path::{Path, PathBuf};

const FORBIDDEN_CRATES: &[&str] = &[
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

/// Source-level tokens that must never appear in the adapter crate.
const FORBIDDEN_SOURCE: &[&str] = &[
    "sqlx::",
    "reqwest::",
    "rmcp::",
    "keyring::",
    "tauri::",
    "infra_",
    "domain::",
    "application::",
    "worker::",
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

fn assert_no_forbidden_crates(manifest_path: &Path) {
    let text = fs::read_to_string(manifest_path)
        .unwrap_or_else(|_| panic!("read manifest {}", manifest_path.display()));
    let keys = extract_dependency_keys(&text);
    for forbidden in FORBIDDEN_CRATES {
        assert!(
            !keys.iter().any(|key| key == forbidden),
            "{} must not depend on forbidden crate '{}'",
            manifest_path.display(),
            forbidden
        );
    }
}

fn scan_source_files(dir: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    let Ok(entries) = fs::read_dir(dir) else {
        return files;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            files.extend(scan_source_files(&path));
        } else if path.extension().and_then(|ext| ext.to_str()) == Some("rs") {
            files.push(path);
        }
    }
    files
}

#[test]
fn mcp_server_and_sidecar_have_no_database_or_business_dependencies() {
    let dir = manifest_dir();
    let server_manifest = dir.join("Cargo.toml");
    let sidecar_manifest = dir.join("../../apps/mcp-stdio/Cargo.toml");
    assert_no_forbidden_crates(&server_manifest);
    assert_no_forbidden_crates(&sidecar_manifest);
}

#[test]
fn mcp_server_source_uses_no_forbidden_runtime_tokens() {
    let src_dir = manifest_dir().join("src");
    for file in scan_source_files(&src_dir) {
        let text =
            fs::read_to_string(&file).unwrap_or_else(|_| panic!("read source {}", file.display()));
        for token in FORBIDDEN_SOURCE {
            assert!(
                !text.contains(token),
                "{} contains forbidden runtime token '{}'",
                file.display(),
                token
            );
        }
    }
}
