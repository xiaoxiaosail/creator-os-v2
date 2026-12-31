//! 临时 SQLite 库工厂（骨架，M0 不参与编译）。
//!
//! 接线点：W1-02 迁移框架落地后，工厂按已冻结迁移链初始化临时库；
//! 每个集成用例独立库，用例结束自动清理，用例间互不污染。

use std::path::PathBuf;

/// 临时 SQLite 库句柄。
pub struct TempSqlite {
    path: PathBuf,
}

impl TempSqlite {
    /// 新建内存库（默认隔离形态，不落盘）。
    pub fn in_memory() -> Self {
        // TODO(M1): 初始化内存连接；迁移链接线点同下。
        todo!("M0 骨架：待 W1-02 迁移框架落地后接线")
    }

    /// 新建临时文件库（用于需要持久化/重启恢复场景的用例）。
    pub fn temp_file() -> std::io::Result<Self> {
        // TODO(M1): 在工厂生成的临时目录内创建 .db 文件；
        // 连接串开启 WAL、foreign_keys、FTS5（按 docs/04 与 docs/22 §2.2）。
        todo!("M0 骨架：待 W1-02 迁移框架落地后接线")
    }

    /// 返回临时库文件路径；内存库返回 `None`。
    pub fn path(&self) -> Option<&std::path::Path> {
        Some(&self.path)
    }
}
