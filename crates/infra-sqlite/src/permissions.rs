//! 落地文件与目录的最小权限收紧（SEC-03，docs/16 §3.1、§5.2、§10；docs/15 §9.1/9.2）。
//!
//! - Unix：数据库文件、备份文件（含恢复前自动备份、恢复暂存文件）显式 0600；
//!   应用创建的父目录显式 0700，不再依赖进程 umask。
//! - Windows：POSIX 权限位不适用；文件落在当前用户配置目录内，由用户目录 ACL 继承
//!   保护。本模块在 Windows 上为显式 no-op，未在 Windows 上校验 0600（W2-12 §5.2）。

#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

/// Unix 下文件目标权限：仅属主可读写（0600）。
#[cfg(unix)]
const FILE_MODE: u32 = 0o600;

/// Unix 下目录目标权限：仅属主可进入/读写（0700）。
#[cfg(unix)]
const DIR_MODE: u32 = 0o700;

/// 将已落地文件权限收紧为 0600（Unix）；Windows 为 no-op。
pub(crate) fn lock_down_file(path: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(FILE_MODE))
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        Ok(())
    }
}

/// 将已创建目录权限收紧为 0700（Unix）；Windows 为 no-op。
pub(crate) fn lock_down_dir(path: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(DIR_MODE))
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        Ok(())
    }
}

/// 确保目录存在；仅当目录由本次调用创建时，Unix 下显式 0700。已存在的目录（如系统临时目录、
/// 既有用户配置目录）不改动其权限，避免在受限挂载/非属主目录上 chmod 失败（W2-12 §5.1）。
pub(crate) fn prepare_dir(path: &Path) -> std::io::Result<()> {
    if !path.exists() {
        std::fs::create_dir_all(path)?;
        lock_down_dir(path)?;
    }
    Ok(())
}

/// 确保父目录存在；Unix 下应用所属父目录显式 0700。
pub(crate) fn ensure_parent_locked(path: &Path) -> std::io::Result<()> {
    let Some(parent) = path.parent() else {
        return Ok(());
    };
    if parent.as_os_str().is_empty() {
        return Ok(());
    }
    prepare_dir(parent)
}

/// 收紧主数据库文件及其 WAL/SHM 伴生文件权限（Unix）；伴生文件尚未创建时跳过。
///
/// SQLite 在首次写入时才创建 `-wal` / `-shm`；连接建立阶段它们可能不存在，
/// 因此这里只对已存在的伴生文件收紧，不存在的不报错。
pub(crate) fn lock_down_database_file(db_path: &Path) -> std::io::Result<()> {
    lock_down_file(db_path)?;
    #[cfg(unix)]
    {
        if let Some(stem) = db_path.file_stem() {
            for suffix in ["-wal", "-shm"] {
                let mut companion = db_path.to_path_buf();
                companion.set_file_name(format!("{}{}", stem.to_string_lossy(), suffix));
                if companion.exists() {
                    lock_down_file(&companion)?;
                }
            }
        }
    }
    Ok(())
}
