use std::time::UNIX_EPOCH;

use tauri::{AppHandle, Manager};

use crate::sftp::FileEntry;
use crate::state::{ErrStr, R};

#[tauri::command]
pub fn local_home(app: AppHandle) -> R<String> {
    #[cfg(mobile)]
    let p = app
        .path()
        .document_dir()
        .or_else(|_| app.path().app_data_dir())
        .e()?;
    #[cfg(not(mobile))]
    let p = app
        .path()
        .home_dir()
        .or_else(|_| app.path().document_dir())
        .or_else(|_| app.path().app_data_dir())
        .e()?;
    let _ = std::fs::create_dir_all(&p);
    Ok(p.to_string_lossy().to_string())
}

/// 列出本地目录。Windows 下传空字符串返回所有盘符。
#[tauri::command]
pub fn local_list(path: String) -> R<Vec<FileEntry>> {
    #[cfg(windows)]
    if path.is_empty() {
        let mut out = Vec::new();
        for c in b'A'..=b'Z' {
            let d = format!("{}:\\", c as char);
            if std::path::Path::new(&d).exists() {
                out.push(FileEntry {
                    name: format!("{}:", c as char),
                    path: d,
                    is_dir: true,
                    is_link: false,
                    size: 0,
                    mtime: None,
                    perm: None,
                    owner: None,
                });
            }
        }
        return Ok(out);
    }

    let mut out = Vec::new();
    for e in std::fs::read_dir(&path).e()? {
        let Ok(e) = e else { continue };
        let name = e.file_name().to_string_lossy().to_string();
        let lmeta = e.metadata().ok();
        let is_link = lmeta.as_ref().map(|m| m.file_type().is_symlink()).unwrap_or(false);
        let meta = std::fs::metadata(e.path()).ok().or(lmeta);
        let (is_dir, size, mtime) = match &meta {
            Some(m) => (
                m.is_dir(),
                m.len(),
                m.modified()
                    .ok()
                    .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                    .map(|d| d.as_secs()),
            ),
            None => (false, 0, None),
        };
        #[cfg(unix)]
        let perm = meta.as_ref().map(|m| {
            use std::os::unix::fs::PermissionsExt;
            crate::sftp::mode_str(m.permissions().mode(), is_dir, is_link)
        });
        #[cfg(not(unix))]
        let perm: Option<String> = None;
        out.push(FileEntry {
            name,
            path: e.path().to_string_lossy().to_string(),
            is_dir,
            is_link,
            size: if is_dir { 0 } else { size },
            mtime,
            perm,
            owner: None,
        });
    }
    Ok(out)
}

#[tauri::command]
pub fn local_mkdir(path: String) -> R<()> {
    std::fs::create_dir_all(path).e()
}

#[tauri::command]
pub fn local_remove(path: String) -> R<()> {
    let m = std::fs::symlink_metadata(&path).e()?;
    if m.is_dir() {
        std::fs::remove_dir_all(path).e()
    } else {
        std::fs::remove_file(path).e()
    }
}

#[tauri::command]
pub fn local_rename(from: String, to: String) -> R<()> {
    std::fs::rename(from, to).e()
}
