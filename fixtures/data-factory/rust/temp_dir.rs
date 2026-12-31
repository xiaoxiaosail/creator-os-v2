//! 临时文件目录工厂（骨架，M0 不参与编译）。
//!
//! 接线点：M1 集成测试落地时，将本模块接入对应 crate 的测试辅助层（dev-dependency
//! 或共享测试辅助模块），与 `tests/` 集成用例配合使用。

use std::path::PathBuf;

/// 临时目录句柄：句柄存活期间目录有效，析构时自动删除。
pub struct TempDir {
    path: PathBuf,
}

impl TempDir {
    /// 在系统临时目录下创建唯一子目录。
    ///
    /// `prefix` 仅用于目录名前缀，便于日志排查；不映射任何真实业务路径。
    pub fn new(prefix: &str) -> std::io::Result<Self> {
        // TODO(M1): 使用 std::env::temp_dir() 拼接唯一后缀创建目录；
        // 失败时返回 io::Error，不泄露真实用户目录结构。
        let _ = prefix;
        todo!("M0 骨架：待 W1-02 后随集成测试接线")
    }

    /// 返回临时目录路径（跨平台规范化路径）。
    pub fn path(&self) -> &std::path::Path {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        // TODO(M1): 递归删除临时目录；删除失败仅记录，不 panic。
    }
}
