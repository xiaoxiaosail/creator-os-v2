//! docs/16 §6 安全加固（CSP）与 §12.1 第 8 项（打包侧配置）：桌面端 CSP 生效、
//! 生产 devtools 显式关闭、Tauri capabilities 最小化（W8 报告 SEC-01 / SEC-02，W1-09）。
//!
//! 本套件只读取并断言打包侧 JSON 配置，不启动 Tauri 运行时、不访问文件系统业务目录。

use serde_json::Value;
use std::fs;

fn repo_root() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
}

fn read_json(rel: &str) -> Value {
    let path = repo_root().join(rel);
    let text = fs::read_to_string(&path).expect("配置文件应存在且可读");
    serde_json::from_str(&text).expect("配置文件应为合法 JSON")
}

fn tauri_conf() -> Value {
    read_json("apps/desktop/src-tauri/tauri.conf.json")
}

fn capabilities() -> Value {
    read_json("apps/desktop/src-tauri/capabilities/default.json")
}

#[test]
fn devtools_is_explicitly_disabled_in_production_config() {
    let conf = tauri_conf();
    let windows = conf["app"]["windows"].as_array().expect("windows 应为数组");
    let devtools = windows[0]["devtools"].as_bool();
    assert_eq!(
        devtools,
        Some(false),
        "生产配置必须显式关闭 devtools/调试工具（docs/16 §6，W8 SEC-02；Tauri v2 口径：窗口级 devtools 开关）"
    );
}

#[test]
fn csp_is_configured_and_script_directives_are_strict() {
    let conf = tauri_conf();
    let csp = &conf["app"]["security"]["csp"];
    assert!(
        csp.is_object(),
        "CSP 必须显式配置，不得为 null（W8 SEC-01）"
    );

    let directive =
        |name: &str| -> String { csp[name].as_str().unwrap_or_default().to_ascii_lowercase() };

    assert!(
        directive("default-src").contains("'self'"),
        "default-src 必须限定为 'self'"
    );

    let script_src = directive("script-src");
    assert!(
        !script_src.contains("unsafe-eval"),
        "script-src 不得放宽 unsafe-eval"
    );
    assert!(
        !script_src.contains("unsafe-inline"),
        "script-src 不得放宽 unsafe-inline"
    );

    assert_eq!(
        directive("object-src"),
        "'none'",
        "object-src 必须为 'none'"
    );
    assert_eq!(directive("frame-src"), "'none'", "frame-src 必须为 'none'");
    assert!(
        directive("connect-src").contains("ipc:"),
        "connect-src 必须保留 Tauri IPC 通道"
    );
}

#[test]
fn capabilities_are_minimal_and_scoped_to_main_window() {
    let cap = capabilities();

    let windows = cap["windows"].as_array().expect("windows 应为数组");
    assert_eq!(windows.len(), 1, "仅主窗口需要 capability");
    assert_eq!(windows[0].as_str(), Some("main"));

    let permissions = cap["permissions"].as_array().expect("permissions 应为数组");
    let granted: Vec<&str> = permissions
        .iter()
        .map(|p| p.as_str().expect("权限标识符应为字符串"))
        .collect();

    assert!(
        !granted.contains(&"core:default"),
        "不得使用 core:default 宽默认权限集（W8 SEC-02）"
    );

    const ALLOWED: [&str; 2] = ["core:event:allow-listen", "core:event:allow-unlisten"];
    for id in &granted {
        assert!(
            ALLOWED.contains(id),
            "未在白名单内的权限 `{id}` 不得授予 webview"
        );
    }

    for id in granted {
        assert!(
            !id.contains("allow-emit") && !id.contains("allow-emit-to"),
            "webview 不需要事件 emit/emit-to 权限：{id}"
        );
    }
}
