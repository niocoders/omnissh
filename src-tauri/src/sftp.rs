use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use russh_sftp::client::SftpSession;
use serde::Serialize;
use tauri::ipc::Channel;
use tauri::State;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use crate::state::{AppState, Conn, ErrStr, R};

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct FileEntry {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub is_link: bool,
    pub size: u64,
    /// unix 秒
    pub mtime: Option<u64>,
    pub perm: Option<String>,
    pub owner: Option<String>,
}

pub fn mode_str(mode: u32, is_dir: bool, is_link: bool) -> String {
    let t = if is_link {
        'l'
    } else if is_dir {
        'd'
    } else {
        '-'
    };
    let mut s = String::with_capacity(10);
    s.push(t);
    for shift in [6u32, 3, 0] {
        let b = (mode >> shift) & 7;
        s.push(if b & 4 != 0 { 'r' } else { '-' });
        s.push(if b & 2 != 0 { 'w' } else { '-' });
        s.push(if b & 1 != 0 { 'x' } else { '-' });
    }
    s
}

pub fn join_remote(dir: &str, name: &str) -> String {
    if dir.ends_with('/') {
        format!("{dir}{name}")
    } else {
        format!("{dir}/{name}")
    }
}

fn basename_remote(p: &str) -> String {
    p.trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or("file")
        .to_string()
}

async fn sftp_of(conn: &Conn) -> R<Arc<SftpSession>> {
    let mut g = conn.sftp.lock().await;
    if let Some(s) = g.as_ref() {
        return Ok(s.clone());
    }
    let ch = conn.handle.channel_open_session().await.e()?;
    ch.request_subsystem(true, "sftp").await.e()?;
    let s = SftpSession::new(ch.into_stream())
        .await
        .map_err(|e| format!("SFTP 子系统启动失败: {e}"))?;
    s.set_timeout(60);
    let s = Arc::new(s);
    *g = Some(s.clone());
    Ok(s)
}

async fn sftp(state: &AppState, conn_id: &str) -> R<Arc<SftpSession>> {
    let conn = state.conn(conn_id)?;
    sftp_of(&conn).await
}

#[tauri::command]
pub async fn sftp_realpath(state: State<'_, AppState>, conn_id: String, path: String) -> R<String> {
    let s = sftp(&state, &conn_id).await?;
    let p = if path.is_empty() { ".".to_string() } else { path };
    Ok(s.canonicalize(p).await.e()?.to_string_lossy().to_string())
}

#[tauri::command]
pub async fn sftp_list(state: State<'_, AppState>, conn_id: String, path: String) -> R<Vec<FileEntry>> {
    let s = sftp(&state, &conn_id).await?;
    let mut out = Vec::new();
    for e in s.read_dir(path.clone()).await.e()? {
        let name = e.file_name().to_string_lossy().to_string();
        let full = join_remote(&path, &name);
        let m = e.metadata();
        let is_link = m.is_symlink();
        let mut is_dir = m.is_dir();
        if is_link {
            // 跟随软链接判断是否为目录
            if let Ok(t) = s.metadata(full.clone()).await {
                is_dir = t.is_dir();
            }
        }
        out.push(FileEntry {
            name,
            path: full,
            is_dir,
            is_link,
            size: m.size.unwrap_or(0),
            mtime: m.mtime.map(|t| t as u64),
            perm: m.permissions.map(|p| mode_str(p, is_dir, is_link)),
            owner: m.user.clone().or_else(|| m.uid.map(|u| u.to_string())),
        });
    }
    Ok(out)
}

#[tauri::command]
pub async fn sftp_mkdir(state: State<'_, AppState>, conn_id: String, path: String) -> R<()> {
    sftp(&state, &conn_id).await?.create_dir(path).await.e()
}

#[tauri::command]
pub async fn sftp_create_file(state: State<'_, AppState>, conn_id: String, path: String) -> R<()> {
    let mut f = sftp(&state, &conn_id).await?.create(path).await.e()?;
    f.shutdown().await.e()
}

#[tauri::command]
pub async fn sftp_rename(state: State<'_, AppState>, conn_id: String, from: String, to: String) -> R<()> {
    sftp(&state, &conn_id).await?.rename(from, to).await.e()
}

#[tauri::command]
pub async fn sftp_chmod(state: State<'_, AppState>, conn_id: String, path: String, mode: u32) -> R<()> {
    let s = sftp(&state, &conn_id).await?;
    let mut attrs = russh_sftp::protocol::FileAttributes::empty();
    attrs.permissions = Some(mode);
    s.set_metadata(path, attrs).await.e()
}

/// 递归删除远程文件/目录
#[tauri::command]
pub async fn sftp_remove(state: State<'_, AppState>, conn_id: String, path: String) -> R<()> {
    let s = sftp(&state, &conn_id).await?;
    let meta = s.symlink_metadata(path.clone()).await.e()?;
    if !meta.is_dir() {
        return s.remove_file(path).await.e();
    }
    let mut stack = vec![path.clone()];
    let mut dirs = Vec::new();
    while let Some(d) = stack.pop() {
        for e in s.read_dir(d.clone()).await.e()? {
            let p = join_remote(&d, &e.file_name().to_string_lossy());
            if e.metadata().is_dir() {
                stack.push(p);
            } else {
                s.remove_file(p).await.e()?;
            }
        }
        dirs.push(d);
    }
    for d in dirs.into_iter().rev() {
        s.remove_dir(d).await.e()?;
    }
    Ok(())
}

const MAX_EDIT: u64 = 8 * 1024 * 1024;

#[tauri::command]
pub async fn sftp_read_text(state: State<'_, AppState>, conn_id: String, path: String) -> R<String> {
    let s = sftp(&state, &conn_id).await?;
    let m = s.metadata(path.clone()).await.e()?;
    if m.size.unwrap_or(0) > MAX_EDIT {
        return Err("文件过大（>8MB），请下载后编辑".into());
    }
    let data = s.read(path).await.e()?;
    String::from_utf8(data).map_err(|_| "不是 UTF-8 文本文件".to_string())
}

#[tauri::command]
pub async fn sftp_write_text(state: State<'_, AppState>, conn_id: String, path: String, content: String) -> R<()> {
    let s = sftp(&state, &conn_id).await?;
    s.write(path, content.as_bytes()).await.e()
}

// ---------------------------------------------------------------- 传输

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub transferred: u64,
    pub total: u64,
    pub current: String,
    pub files_done: usize,
    pub files_total: usize,
}

struct Job {
    src: String,
    dst: String,
    size: u64,
}

struct Reporter<'a> {
    ch: &'a Channel<Progress>,
    cancel: Arc<AtomicBool>,
    total: u64,
    done: u64,
    files_total: usize,
    files_done: usize,
    current: String,
    last: Instant,
}

impl Reporter<'_> {
    fn add(&mut self, n: u64) -> R<()> {
        if self.cancel.load(Ordering::Relaxed) {
            return Err("传输已取消".into());
        }
        self.done += n;
        if self.last.elapsed() > Duration::from_millis(150) {
            self.emit();
        }
        Ok(())
    }
    fn emit(&mut self) {
        self.last = Instant::now();
        let _ = self.ch.send(Progress {
            transferred: self.done,
            total: self.total,
            current: self.current.clone(),
            files_done: self.files_done,
            files_total: self.files_total,
        });
    }
}

fn register_cancel(state: &AppState, id: &str) -> Arc<AtomicBool> {
    let flag = Arc::new(AtomicBool::new(false));
    state.cancels.lock().unwrap().insert(id.to_string(), flag.clone());
    flag
}

#[tauri::command]
pub fn transfer_cancel(state: State<'_, AppState>, transfer_id: String) {
    if let Some(f) = state.cancels.lock().unwrap().get(&transfer_id) {
        f.store(true, Ordering::Relaxed);
    }
}

const BUF: usize = 255 * 1024;

/// 下载远程文件/目录到本地目录 local_dir 中
#[tauri::command]
pub async fn sftp_download(
    state: State<'_, AppState>,
    conn_id: String,
    transfer_id: String,
    remote: String,
    local_dir: String,
    on_progress: Channel<Progress>,
) -> R<()> {
    let s = sftp(&state, &conn_id).await?;
    let cancel = register_cancel(&state, &transfer_id);
    let res = async {
        let target = Path::new(&local_dir).join(basename_remote(&remote));
        let meta = s.metadata(remote.clone()).await.e()?;
        let mut jobs = Vec::new();
        if meta.is_dir() {
            let mut stack: Vec<(String, PathBuf)> = vec![(remote.clone(), target)];
            while let Some((r, l)) = stack.pop() {
                tokio::fs::create_dir_all(&l).await.e()?;
                for e in s.read_dir(r.clone()).await.e()? {
                    let name = e.file_name().to_string_lossy().to_string();
                    let rp = join_remote(&r, &name);
                    let lp = l.join(&name);
                    let m = e.metadata();
                    if m.is_dir() {
                        stack.push((rp, lp));
                    } else if m.is_symlink() {
                        match s.metadata(rp.clone()).await {
                            Ok(t) if t.is_dir() => {} // 不跟随目录软链接，避免循环
                            Ok(t) => jobs.push(Job { src: rp, dst: lp.to_string_lossy().into(), size: t.size.unwrap_or(0) }),
                            Err(_) => {}
                        }
                    } else {
                        jobs.push(Job { src: rp, dst: lp.to_string_lossy().into(), size: m.size.unwrap_or(0) });
                    }
                }
            }
        } else {
            if let Some(p) = target.parent() {
                tokio::fs::create_dir_all(p).await.e()?;
            }
            jobs.push(Job { src: remote.clone(), dst: target.to_string_lossy().into(), size: meta.size.unwrap_or(0) });
        }

        let mut rep = Reporter {
            ch: &on_progress,
            cancel: cancel.clone(),
            total: jobs.iter().map(|j| j.size).sum(),
            done: 0,
            files_total: jobs.len(),
            files_done: 0,
            current: String::new(),
            last: Instant::now(),
        };
        rep.emit();
        let mut buf = vec![0u8; BUF];
        for job in &jobs {
            rep.current = job.src.clone();
            let mut rf = s.open(job.src.clone()).await.map_err(|e| format!("{}: {e}", job.src))?;
            let mut lf = tokio::fs::File::create(&job.dst).await.map_err(|e| format!("{}: {e}", job.dst))?;
            loop {
                let n = rf.read(&mut buf).await.e()?;
                if n == 0 {
                    break;
                }
                lf.write_all(&buf[..n]).await.e()?;
                rep.add(n as u64)?;
            }
            lf.flush().await.e()?;
            let _ = rf.shutdown().await;
            rep.files_done += 1;
        }
        rep.emit();
        Ok::<(), String>(())
    }
    .await;
    state.cancels.lock().unwrap().remove(&transfer_id);
    res
}

/// 上传本地文件/目录到远程目录 remote_dir 中
#[tauri::command]
pub async fn sftp_upload(
    state: State<'_, AppState>,
    conn_id: String,
    transfer_id: String,
    local: String,
    remote_dir: String,
    on_progress: Channel<Progress>,
) -> R<()> {
    let s = sftp(&state, &conn_id).await?;
    let cancel = register_cancel(&state, &transfer_id);
    let res = async {
        let lp = PathBuf::from(&local);
        let name = lp
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .ok_or("无效的本地路径")?;
        let target = join_remote(&remote_dir, &name);
        let meta = std::fs::metadata(&lp).e()?;
        let mut jobs = Vec::new();
        if meta.is_dir() {
            let mut stack = vec![(lp.clone(), target)];
            while let Some((l, r)) = stack.pop() {
                if s.try_exists(r.clone()).await.unwrap_or(false) == false {
                    s.create_dir(r.clone()).await.map_err(|e| format!("{r}: {e}"))?;
                }
                for e in std::fs::read_dir(&l).e()? {
                    let e = e.e()?;
                    let name = e.file_name().to_string_lossy().to_string();
                    let m = std::fs::metadata(e.path()).e()?;
                    let rp = join_remote(&r, &name);
                    if m.is_dir() {
                        stack.push((e.path(), rp));
                    } else {
                        jobs.push(Job { src: e.path().to_string_lossy().into(), dst: rp, size: m.len() });
                    }
                }
            }
        } else {
            jobs.push(Job { src: local.clone(), dst: target, size: meta.len() });
        }

        let mut rep = Reporter {
            ch: &on_progress,
            cancel: cancel.clone(),
            total: jobs.iter().map(|j| j.size).sum(),
            done: 0,
            files_total: jobs.len(),
            files_done: 0,
            current: String::new(),
            last: Instant::now(),
        };
        rep.emit();
        let mut buf = vec![0u8; BUF];
        for job in &jobs {
            rep.current = job.src.clone();
            let mut lf = tokio::fs::File::open(&job.src).await.map_err(|e| format!("{}: {e}", job.src))?;
            let mut rf = s.create(job.dst.clone()).await.map_err(|e| format!("{}: {e}", job.dst))?;
            loop {
                let n = lf.read(&mut buf).await.e()?;
                if n == 0 {
                    break;
                }
                rf.write_all(&buf[..n]).await.e()?;
                rep.add(n as u64)?;
            }
            rf.flush().await.e()?;
            rf.shutdown().await.e()?;
            rep.files_done += 1;
        }
        rep.emit();
        Ok::<(), String>(())
    }
    .await;
    state.cancels.lock().unwrap().remove(&transfer_id);
    res
}
