//! Local / NAS 文件存储适配器（docs/06 §7.1、§7.2、§12.4；W0 裁决 W0-2027-01-01-W2-04）。
//!
//! 只做事务外路径校验、存储根可达性探测与文件 sha256 计算；不引入新依赖，
//! 数据库不保存绝对路径作为素材定位，唯一约束由 root + relative_path 保证。

use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

use domain::asset::{is_safe_relative_path, StorageProbePort, StorageProbeResult, StorageRoot};
use domain::asset_import::{
    extension_of, media_type_for_extension, mime_for_extension, ImportStoragePort, SourceFileInfo,
};
use shared::error::{AppError, ErrorCode};
use shared::id::new_uuid;
use shared::trace::TraceId;

/// 本地磁盘 / NAS(SMB/UNC) 存储探测适配器。
#[derive(Debug, Clone, Default)]
pub struct LocalFsAdapter;

impl LocalFsAdapter {
    pub fn new() -> Self {
        Self
    }

    /// 将相对路径解析到 root 规范化范围内；拒绝绝对路径、盘符、UNC 与 `..` 穿越，
    /// 并拒绝经 root 内符号链接 / 目录联接逃逸到 root 之外的路径（docs/06 §12.4、
    /// W0 裁决 W0-2027-01-01-12 §二；real-path 收口模式参照 W1-05 `join_checked`）。
    ///
    /// 词法成分由 [`is_safe_relative_path`] 拦截；符号链接逃逸在适配器边界收口：
    /// 对最近存在的祖先做 `canonicalize`，其 real-path 必须落在规范化后的 root 之内，
    /// 越界路径不会再交给 `metadata()` / `File::open()` 跟随打开。
    pub fn resolve_within_root(
        root_path: &str,
        relative_path: &str,
        trace: &TraceId,
    ) -> Result<PathBuf, AppError> {
        if !is_safe_relative_path(relative_path) {
            return Err(AppError::from_code(
                ErrorCode::VALIDATION_FAILED,
                trace.clone(),
            ));
        }
        let root = Path::new(root_path);
        let root_canon = root
            .canonicalize()
            .map_err(|_| AppError::from_code(ErrorCode::STORAGE_OFFLINE, trace.clone()))?;
        if !root_canon.is_dir() {
            return Err(AppError::from_code(
                ErrorCode::STORAGE_OFFLINE,
                trace.clone(),
            ));
        }
        let joined = root_canon.join(relative_path);

        // 向上找到最近存在的祖先做 real-path 规范化：任一组件是指向 root 外的
        // 符号链接 / 联接，规范化结果都会落到 root_canon 之外，在此拒绝。
        let mut probe = joined.clone();
        loop {
            if probe.exists() {
                let canonical_probe = probe.canonicalize().map_err(|_| {
                    AppError::from_code(ErrorCode::VALIDATION_FAILED, trace.clone())
                })?;
                if !canonical_probe.starts_with(&root_canon) {
                    return Err(AppError::from_code(
                        ErrorCode::VALIDATION_FAILED,
                        trace.clone(),
                    ));
                }
                break;
            }
            match probe.parent() {
                Some(parent) => probe = parent.to_path_buf(),
                None => {
                    return Err(AppError::from_code(
                        ErrorCode::VALIDATION_FAILED,
                        trace.clone(),
                    ))
                }
            }
        }
        Ok(joined)
    }
}

impl StorageProbePort for LocalFsAdapter {
    async fn test_root(&self, root: &StorageRoot) -> Result<(), AppError> {
        let trace = TraceId::generate();
        let path = Path::new(&root.root_path);
        let meta = path
            .metadata()
            .map_err(|_| AppError::from_code(ErrorCode::STORAGE_OFFLINE, trace.clone()))?;
        if !meta.is_dir() {
            return Err(AppError::from_code(ErrorCode::STORAGE_OFFLINE, trace));
        }
        Ok(())
    }

    async fn probe_location(
        &self,
        root: &StorageRoot,
        relative_path: &str,
    ) -> Result<StorageProbeResult, AppError> {
        let trace = TraceId::generate();
        let resolved = match Self::resolve_within_root(&root.root_path, relative_path, &trace) {
            Ok(path) => path,
            Err(_) => {
                return Ok(StorageProbeResult {
                    exists: false,
                    sha256: None,
                    error: Some("VALIDATION_FAILED".to_owned()),
                })
            }
        };
        let meta = match resolved.metadata() {
            Ok(meta) if meta.is_file() => meta,
            _ => {
                return Ok(StorageProbeResult {
                    exists: false,
                    sha256: None,
                    error: Some("STORAGE_OFFLINE".to_owned()),
                })
            }
        };
        if meta.len() == 0 {
            return Ok(StorageProbeResult {
                exists: true,
                sha256: Some(sha256_empty()),
                error: None,
            });
        }
        let mut file = match File::open(&resolved) {
            Ok(file) => file,
            Err(_) => {
                return Ok(StorageProbeResult {
                    exists: false,
                    sha256: None,
                    error: Some("STORAGE_OFFLINE".to_owned()),
                })
            }
        };
        match sha256_reader(&mut file) {
            Ok(digest) => Ok(StorageProbeResult {
                exists: true,
                sha256: Some(digest),
                error: None,
            }),
            Err(_) => Ok(StorageProbeResult {
                exists: false,
                sha256: None,
                error: Some("STORAGE_OFFLINE".to_owned()),
            }),
        }
    }
}

impl ImportStoragePort for LocalFsAdapter {
    async fn inspect_source(&self, source_path: &str) -> Result<SourceFileInfo, AppError> {
        let trace = TraceId::generate();
        let path = Path::new(source_path);
        let meta = path
            .metadata()
            .map_err(|_| AppError::from_code(ErrorCode::FILE_NOT_FOUND, trace.clone()))?;
        if !meta.is_file() {
            return Err(AppError::from_code(ErrorCode::VALIDATION_FAILED, trace));
        }
        if meta.len() == 0 {
            return Err(AppError::from_code(ErrorCode::VALIDATION_FAILED, trace));
        }
        let file_name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or(source_path)
            .to_owned();
        let extension = extension_of(&file_name);
        let media_type = media_type_for_extension(extension.as_deref());
        let mime_type = mime_for_extension(extension.as_deref());
        Ok(SourceFileInfo {
            file_name,
            file_size: i64::try_from(meta.len()).unwrap_or(0),
            extension,
            mime_type,
            media_type,
        })
    }

    async fn hash_source(&self, source_path: &str) -> Result<String, AppError> {
        let trace = TraceId::generate();
        let mut file = File::open(Path::new(source_path))
            .map_err(|_| AppError::from_code(ErrorCode::FILE_NOT_FOUND, trace.clone()))?;
        sha256_reader(&mut file).map_err(|_| AppError::from_code(ErrorCode::STORAGE_OFFLINE, trace))
    }

    async fn hash_location(
        &self,
        root: &StorageRoot,
        relative_path: &str,
    ) -> Result<String, AppError> {
        let trace = TraceId::generate();
        let resolved = Self::resolve_within_root(&root.root_path, relative_path, &trace)?;
        let mut file = File::open(&resolved)
            .map_err(|_| AppError::from_code(ErrorCode::STORAGE_OFFLINE, trace.clone()))?;
        sha256_reader(&mut file).map_err(|_| AppError::from_code(ErrorCode::STORAGE_OFFLINE, trace))
    }

    async fn copy_into(
        &self,
        root: &StorageRoot,
        relative_path: &str,
        source_path: &str,
    ) -> Result<(), AppError> {
        let trace = TraceId::generate();
        let resolved = Self::resolve_within_root(&root.root_path, relative_path, &trace)?;
        if let Some(parent) = resolved.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|_| AppError::from_code(ErrorCode::STORAGE_OFFLINE, trace.clone()))?;
        }
        std::fs::copy(source_path, &resolved)
            .map_err(|_| AppError::from_code(ErrorCode::STORAGE_OFFLINE, trace))?;
        Ok(())
    }

    async fn generate_thumbnail(
        &self,
        root: &StorageRoot,
        source_relative_path: &str,
    ) -> Result<Option<String>, AppError> {
        let trace = TraceId::generate();
        let source = Self::resolve_within_root(&root.root_path, source_relative_path, &trace)?;
        let ext = extension_of(source_relative_path).unwrap_or_default();
        // 图片可直接作为缩略图；音频无画面帧；仅视频走 FFmpeg 抽帧。
        let is_image = matches!(
            ext.as_str(),
            "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "svg"
        );
        let is_video = matches!(
            ext.as_str(),
            "mp4" | "mov" | "avi" | "mkv" | "webm" | "m4v" | "flv"
        );
        if is_image || !is_video {
            return Ok(None);
        }

        // 探测 FFmpeg：不可用（或执行失败）一律降级，不使导入失败。
        let probe = std::process::Command::new("ffmpeg")
            .arg("-version")
            .output();
        let available = matches!(probe, Ok(out) if out.status.success());
        if !available {
            return Ok(None);
        }

        let thumb_rel = format!("thumbnails/{}.jpg", new_uuid());
        let thumb_path = Self::resolve_within_root(&root.root_path, &thumb_rel, &trace)?;
        if let Some(parent) = thumb_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let rendered = std::process::Command::new("ffmpeg")
            .arg("-y")
            .arg("-i")
            .arg(&source)
            .arg("-ss")
            .arg("00:00:01")
            .arg("-frames:v")
            .arg("1")
            .arg(&thumb_path)
            .output();
        match rendered {
            Ok(out) if out.status.success() => Ok(Some(thumb_rel)),
            _ => Ok(None),
        }
    }
}

const K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

fn sha256_compress(state: &mut [u32; 8], block: &[u8]) {
    let mut w = [0u32; 64];
    for (i, chunk) in w[..16].iter_mut().enumerate() {
        let offset = i * 4;
        *chunk = u32::from_be_bytes([
            block[offset],
            block[offset + 1],
            block[offset + 2],
            block[offset + 3],
        ]);
    }
    for i in 16..64 {
        let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
        let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
        w[i] = w[i - 16]
            .wrapping_add(s0)
            .wrapping_add(w[i - 7])
            .wrapping_add(s1);
    }
    let mut a = state[0];
    let mut b = state[1];
    let mut c = state[2];
    let mut d = state[3];
    let mut e = state[4];
    let mut f = state[5];
    let mut g = state[6];
    let mut h = state[7];
    for i in 0..64 {
        let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
        let ch = (e & f) ^ ((!e) & g);
        let t1 = h
            .wrapping_add(s1)
            .wrapping_add(ch)
            .wrapping_add(K[i])
            .wrapping_add(w[i]);
        let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
        let maj = (a & b) ^ (a & c) ^ (b & c);
        let t2 = s0.wrapping_add(maj);
        h = g;
        g = f;
        f = e;
        e = d.wrapping_add(t1);
        d = c;
        c = b;
        b = a;
        a = t1.wrapping_add(t2);
    }
    state[0] = state[0].wrapping_add(a);
    state[1] = state[1].wrapping_add(b);
    state[2] = state[2].wrapping_add(c);
    state[3] = state[3].wrapping_add(d);
    state[4] = state[4].wrapping_add(e);
    state[5] = state[5].wrapping_add(f);
    state[6] = state[6].wrapping_add(g);
    state[7] = state[7].wrapping_add(h);
}

fn sha256_reader<R: Read>(reader: &mut R) -> Result<String, std::io::Error> {
    let mut state = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let mut buffer = [0u8; 64 * 1024];
    let mut tail = [0u8; 64];
    let mut tail_len = 0usize;
    let mut total_len: u64 = 0;
    loop {
        let read = reader.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        total_len = total_len.wrapping_add(read as u64);
        let mut data = &buffer[..read];
        if tail_len > 0 {
            let take = (64 - tail_len).min(data.len());
            tail[tail_len..tail_len + take].copy_from_slice(&data[..take]);
            tail_len += take;
            data = &data[take..];
            if tail_len == 64 {
                sha256_compress(&mut state, &tail);
                tail_len = 0;
            }
        }
        while data.len() >= 64 {
            sha256_compress(&mut state, &data[..64]);
            data = &data[64..];
        }
        if !data.is_empty() {
            tail[..data.len()].copy_from_slice(data);
            tail_len = data.len();
        }
    }
    tail[tail_len] = 0x80;
    tail_len += 1;
    if tail_len > 56 {
        for byte in &mut tail[tail_len..64] {
            *byte = 0;
        }
        sha256_compress(&mut state, &tail);
        tail_len = 0;
    }
    for byte in &mut tail[tail_len..56] {
        *byte = 0;
    }
    let bit_len = total_len.wrapping_mul(8);
    tail[56..64].copy_from_slice(&bit_len.to_be_bytes());
    sha256_compress(&mut state, &tail);
    let mut out = String::with_capacity(64);
    for word in state {
        for byte in word.to_be_bytes() {
            out.push_str(&format!("{byte:02x}"));
        }
    }
    Ok(out)
}

fn sha256_empty() -> String {
    // SHA-256("") 固定摘要（FIPS 180-4）。
    "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855".to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_matches_fips_vector() {
        let mut data: &[u8] = b"abc";
        assert_eq!(
            sha256_reader(&mut data).expect("hash"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    fn unique_temp(label: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        std::env::temp_dir().join(format!(
            "creator-os-w2-04-{}-{}-{}",
            label,
            std::process::id(),
            nanos
        ))
    }

    #[test]
    fn rejects_unsafe_relative_paths() {
        let trace = TraceId::generate();
        let root = unique_temp("lexical-root");
        std::fs::create_dir_all(&root).expect("create temp root");
        let root_str = root.to_string_lossy().into_owned();
        for bad in [
            "../etc/passwd",
            "/etc/passwd",
            "..\\windows\\system32",
            "C:\\Windows",
            "//etc/passwd",
        ] {
            let err = LocalFsAdapter::resolve_within_root(&root_str, bad, &trace)
                .expect_err("lexical traversal rejected");
            assert_eq!(err.code, "VALIDATION_FAILED", "should reject: {bad}");
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn allows_valid_relative_path_inside_root() {
        let trace = TraceId::generate();
        let root = unique_temp("happy-root");
        let sub = root.join("notes");
        std::fs::create_dir_all(&sub).expect("create subdir");
        let file = sub.join("intro.txt");
        std::fs::write(&file, b"hello").expect("write fixture");

        let resolved =
            LocalFsAdapter::resolve_within_root(&root.to_string_lossy(), "notes/intro.txt", &trace)
                .expect("valid relative path resolved");
        let root_canon = root.canonicalize().expect("canonical root");
        assert!(resolved.starts_with(&root_canon));

        let _ = std::fs::remove_dir_all(&root);
    }

    #[cfg(unix)]
    #[test]
    fn rejects_symlink_escape_to_external_file() {
        let trace = TraceId::generate();
        let root = unique_temp("symlink-file-root");
        let outside = unique_temp("symlink-file-outside");
        std::fs::create_dir_all(&root).expect("create root");
        std::fs::create_dir_all(&outside).expect("create outside dir");
        let secret = outside.join("secret.txt");
        std::fs::write(&secret, b"top-secret").expect("write outside secret");

        let link = root.join("secret-link");
        std::os::unix::fs::symlink(&secret, &link).expect("create escaping symlink");

        let err =
            LocalFsAdapter::resolve_within_root(&root.to_string_lossy(), "secret-link", &trace)
                .expect_err("symlink to external file rejected");
        assert_eq!(err.code, "VALIDATION_FAILED");
        // 越界路径未被跟随：根外密文仍在，根内未产生副本或逃逸产物。
        assert!(secret.exists());
        assert!(!root.join("secret-copy").exists());

        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&outside);
    }

    #[cfg(unix)]
    #[test]
    fn rejects_symlink_escape_to_external_dir() {
        let trace = TraceId::generate();
        let root = unique_temp("symlink-dir-root");
        let outside = unique_temp("symlink-dir-outside");
        std::fs::create_dir_all(&root).expect("create root");
        std::fs::create_dir_all(&outside).expect("create outside dir");
        let nested = outside.join("nested.txt");
        std::fs::write(&nested, b"outside").expect("write outside file");

        let link_dir = root.join("evil-dir");
        std::os::unix::fs::symlink(&outside, &link_dir).expect("create escaping dir symlink");

        let err = LocalFsAdapter::resolve_within_root(
            &root.to_string_lossy(),
            "evil-dir/nested.txt",
            &trace,
        )
        .expect_err("symlink dir escape rejected");
        assert_eq!(err.code, "VALIDATION_FAILED");
        assert!(nested.exists());

        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&outside);
    }
}
