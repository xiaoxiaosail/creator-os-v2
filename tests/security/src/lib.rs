//! W8-05 独立安全验收测试套件（docs/16 安全规范 §12.1 清单）。
//!
//! 本包是 W8 测试与质量工程师的独立验收用例：只调用既有 crate 的公开 API，
//! 不修改生产实现、不引入真实凭据；所有敏感样例均为合成/脱敏数据（`test_fixture`）。
//! 用例按 §12.1 清单分组，与 `team/W8-测试与质量工程师/reviews/P0-安全测试报告.md`
//! 的追溯表一一对应。
//!
//! 执行：`cargo test -p creator-os-security-tests`（CI 由 `cargo test --workspace` 覆盖）。

mod credential_mask;
mod import_gate;
mod mcp_access;
mod path_safety;
mod redaction;
mod rich_text_xss;
