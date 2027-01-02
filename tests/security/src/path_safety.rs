//! §12.1 第 5 项：路径穿越、符号链接越界、非法文件名被拒绝；越界路径不交给
//! `open()` / `metadata()`（docs/06 §12.4；docs/16 §5.1；W0 裁决 W0-2027-01-01-12）。

use std::fs;
use std::path::PathBuf;

use domain::asset::is_safe_relative_path;
use infra_storage::LocalFsAdapter;
use shared::error::ErrorCode;
use shared::trace::TraceId;

#[test]
fn lexical_traversal_and_absolute_paths_are_rejected() {
    let unsafe_paths = [
        "../escape",
        "../../etc/passwd",
        "notes/../../escape",
        "/absolute/path",
        "\\\\unc\\share",
        "C:\\windows\\system32",
        "a:b",
        "",
        "a/./b",
        "a\\0b",
        "dir/..",
    ];
    for path in unsafe_paths {
        assert!(!is_safe_relative_path(path), "应拒绝: {path}");
    }
}

#[test]
fn safe_relative_paths_are_accepted() {
    let safe = [
        "notes/intro.txt",
        "sub/dir/file.png",
        "README.md",
        "assets/2027/photo.jpg",
    ];
    for path in safe {
        assert!(is_safe_relative_path(path), "应接受: {path}");
    }
}

#[test]
fn resolve_within_root_keeps_result_inside_root() {
    let trace = TraceId::generate();
    let root = std::env::temp_dir().join(format!("creator-os-w805-root-{}", trace.as_str()));
    fs::create_dir_all(&root).expect("create temp root");
    let resolved = LocalFsAdapter::resolve_within_root(
        root.to_str().expect("root str"),
        "assets/photo.png",
        &trace,
    )
    .expect("relative path should resolve inside root");
    let root_canon = root.canonicalize().expect("root canonical");
    assert!(resolved.starts_with(root_canon), "越出根目录: {resolved:?}");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn resolve_rejects_traversal_before_touching_filesystem() {
    let trace = TraceId::generate();
    let root = std::env::temp_dir().join("creator-os-w805-nope");
    let err =
        LocalFsAdapter::resolve_within_root(root.to_str().unwrap_or_default(), "../x", &trace)
            .expect_err("traversal must be rejected");
    assert_eq!(err.code, ErrorCode::VALIDATION_FAILED.code);
}

#[cfg(unix)]
#[test]
fn resolve_rejects_symlink_escape_to_outside_root() {
    use std::os::unix::fs::symlink;

    let trace = TraceId::generate();
    let base = std::env::temp_dir().join(format!("creator-os-w805-link-{}", trace.as_str()));
    let inside = base.join("root");
    let outside = base.join("outside");
    fs::create_dir_all(&inside).expect("inside root");
    fs::create_dir_all(&outside).expect("outside dir");
    symlink(&outside, inside.join("escape")).expect("symlink inside root");

    let err = LocalFsAdapter::resolve_within_root(
        inside.to_str().expect("inside str"),
        "escape/evil.txt",
        &trace,
    )
    .expect_err("symlink escape must be rejected");
    assert_eq!(err.code, ErrorCode::VALIDATION_FAILED.code);

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn missing_root_reports_storage_offline_not_path_leak() {
    let trace = TraceId::generate();
    let missing: PathBuf =
        std::env::temp_dir().join(format!("creator-os-w805-missing-{}", trace.as_str()));
    let err = LocalFsAdapter::resolve_within_root(
        missing.to_str().expect("missing str"),
        "file.txt",
        &trace,
    )
    .expect_err("missing root should be offline");
    assert_eq!(err.code, ErrorCode::STORAGE_OFFLINE.code);
}
