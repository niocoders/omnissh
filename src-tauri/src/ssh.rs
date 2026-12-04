use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use base64::Engine;
use russh::client;
use russh::keys::{self, HashAlg, PrivateKeyWithHashAlg};
use russh::ChannelMsg;
use serde::{Deserialize, Serialize};
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, State};
use tokio::sync::mpsc;

use crate::state::{AppState, Conn, ErrStr, ShellCmd, R};
use crate::store;

/// russh 客户端回调：实现 TOFU（首次信任）主机密钥校验
pub struct Client {
    host_id: String,
    known_path: PathBuf,
    mismatch: Arc<Mutex<Option<String>>>,
}

impl client::Handler for Client {
    type Error = russh::Error;

    async fn check_server_key(
        &mut self,
        server_public_key: &russh::keys::PublicKeyOrCertificate,
    ) -> Result<bool, Self::Error> {
        let fp = server_public_key
            .public_key()
            .fingerprint(HashAlg::Sha256)
            .to_string();
        let mut map = store::load_known(&self.known_path);
        match map.get(&self.host_id) {
            Some(old) if *old != fp => {
                *self.mismatch.lock().unwrap() = Some(fp);
                Ok(false)
            }
            Some(_) => Ok(true),
            None => {
                map.insert(self.host_id.clone(), fp);
                store::save_known(&self.known_path, &map);
                Ok(true)
            }
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectParams {
    pub host: String,
    pub port: u16,
    pub username: String,
    /// "password" | "key"
    pub auth_type: String,
    pub password: Option<String>,
    pub key_path: Option<String>,
    pub key_data: Option<String>,
    pub passphrase: Option<String>,
}

#[tauri::command]
pub async fn ssh_connect(
    app: AppHandle,
    state: State<'_, AppState>,
    params: ConnectParams,
) -> R<String> {
    let config = client::Config {
        inactivity_timeout: None,
        keepalive_interval: Some(Duration::from_secs(30)),
        keepalive_max: 4,
        ..Default::default()
    };
    let config = Arc::new(config);

    let mismatch = Arc::new(Mutex::new(None));
    let handler = Client {
        host_id: format!("{}:{}", params.host, params.port),
        known_path: store::known_hosts_path(&app)?,
        mismatch: mismatch.clone(),
    };

    let fut = client::connect(config, (params.host.as_str(), params.port), handler);
    let mut handle = match tokio::time::timeout(Duration::from_secs(20), fut).await {
        Err(_) => return Err("连接超时".into()),
        Ok(Err(e)) => {
            if let Some(fp) = mismatch.lock().unwrap().clone() {
                return Err(format!("HOST_KEY_CHANGED:{fp}"));
            }
            return Err(format!("连接失败: {e}"));
        }
        Ok(Ok(h)) => h,
    };

    let user = params.username.clone();
    let ok = if params.auth_type == "key" {
        let text = match params.key_data.as_deref().filter(|s| !s.trim().is_empty()) {
            Some(d) => d.to_string(),
            None => {
                let p = params.key_path.clone().unwrap_or_default();
                if p.is_empty() {
                    return Err("请提供私钥文件或私钥内容".into());
                }
                std::fs::read_to_string(&p).map_err(|e| format!("读取私钥失败: {e}"))?
            }
        };
        let pass = params.passphrase.as_deref().filter(|s| !s.is_empty());
        let key = keys::decode_secret_key(&text, pass).map_err(|e| format!("私钥解析失败: {e}"))?;
        let hash = handle.best_supported_rsa_hash().await.e()?.flatten();
        handle
            .authenticate_publickey(&user, PrivateKeyWithHashAlg::new(Arc::new(key), hash))
            .await
            .e()?
            .success()
    } else {
        let pw = params.password.clone().unwrap_or_default();
        let r = handle.authenticate_password(&user, &pw).await.e()?;
        if r.success() {
            true
        } else {
            // 部分服务器只开启 keyboard-interactive，用同一密码回答
            keyboard_interactive(&mut handle, &user, &pw).await.unwrap_or(false)
        }
    };

    if !ok {
        let _ = handle
            .disconnect(russh::Disconnect::ByApplication, "", "en")
            .await;
        return Err("认证失败：用户名、密码或密钥错误".into());
    }

    let id = uuid::Uuid::new_v4().to_string();
    state.conns.lock().unwrap().insert(
        id.clone(),
        Arc::new(Conn {
            handle,
            sftp: Default::default(),
        }),
    );
    Ok(id)
}

async fn keyboard_interactive(
    handle: &mut client::Handle<Client>,
    user: &str,
    pw: &str,
) -> R<bool> {
    use russh::client::KeyboardInteractiveAuthResponse as K;
    let mut resp = handle
        .authenticate_keyboard_interactive_start(user, None::<String>)
        .await
        .e()?;
    for _ in 0..5 {
        match resp {
            K::Success => return Ok(true),
            K::Failure { .. } => return Ok(false),
            K::InfoRequest { prompts, .. } => {
                let answers = prompts.iter().map(|_| pw.to_string()).collect();
                resp = handle
                    .authenticate_keyboard_interactive_respond(answers)
                    .await
                    .e()?;
            }
        }
    }
    Ok(false)
}

#[tauri::command]
pub async fn ssh_disconnect(state: State<'_, AppState>, conn_id: String) -> R<()> {
    let conn = state.conns.lock().unwrap().remove(&conn_id);
    if let Some(conn) = conn {
        let _ = conn
            .handle
            .disconnect(russh::Disconnect::ByApplication, "", "en")
            .await;
    }
    Ok(())
}

#[derive(Serialize, Clone)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum ShellEvent {
    /// base64 编码的原始字节，前端解码后交给 xterm（由 xterm 处理 UTF-8 拼接）
    Data { data: String },
    Exit { code: u32 },
    Closed,
}

#[tauri::command]
pub async fn shell_open(
    app: AppHandle,
    state: State<'_, AppState>,
    conn_id: String,
    cols: u32,
    rows: u32,
    on_event: Channel<ShellEvent>,
) -> R<String> {
    let conn = state.conn(&conn_id)?;
    let mut ch = conn.handle.channel_open_session().await.e()?;
    ch.request_pty(true, "xterm-256color", cols, rows, 0, 0, &[])
        .await
        .e()?;
    ch.request_shell(true).await.e()?;

    let (tx, mut rx) = mpsc::unbounded_channel::<ShellCmd>();
    let id = uuid::Uuid::new_v4().to_string();
    state.shells.lock().unwrap().insert(id.clone(), tx);

    let shell_id = id.clone();
    tauri::async_runtime::spawn(async move {
        let b64 = base64::engine::general_purpose::STANDARD;
        loop {
            tokio::select! {
                msg = ch.wait() => match msg {
                    Some(ChannelMsg::Data { data }) => {
                        let _ = on_event.send(ShellEvent::Data { data: b64.encode(&data[..]) });
                    }
                    Some(ChannelMsg::ExtendedData { data, .. }) => {
                        let _ = on_event.send(ShellEvent::Data { data: b64.encode(&data[..]) });
                    }
                    Some(ChannelMsg::ExitStatus { exit_status }) => {
                        let _ = on_event.send(ShellEvent::Exit { code: exit_status });
                    }
                    Some(ChannelMsg::Close) | None => break,
                    _ => {}
                },
                cmd = rx.recv() => match cmd {
                    Some(ShellCmd::Data(d)) => {
                        if ch.data(&d[..]).await.is_err() { break; }
                    }
                    Some(ShellCmd::Resize(c, r)) => {
                        let _ = ch.window_change(c, r, 0, 0).await;
                    }
                    Some(ShellCmd::Close) | None => {
                        let _ = ch.close().await;
                        break;
                    }
                }
            }
        }
        let _ = on_event.send(ShellEvent::Closed);
        app.state::<AppState>()
            .shells
            .lock()
            .unwrap()
            .remove(&shell_id);
    });

    Ok(id)
}

fn shell_tx(state: &AppState, id: &str) -> R<mpsc::UnboundedSender<ShellCmd>> {
    state
        .shells
        .lock()
        .unwrap()
        .get(id)
        .cloned()
        .ok_or_else(|| "终端已关闭".to_string())
}

#[tauri::command]
pub fn shell_write(state: State<'_, AppState>, shell_id: String, data: String) -> R<()> {
    shell_tx(&state, &shell_id)?
        .send(ShellCmd::Data(data.into_bytes()))
        .e()
}

#[tauri::command]
pub fn shell_resize(state: State<'_, AppState>, shell_id: String, cols: u32, rows: u32) -> R<()> {
    shell_tx(&state, &shell_id)?
        .send(ShellCmd::Resize(cols, rows))
        .e()
}

#[tauri::command]
pub fn shell_close(state: State<'_, AppState>, shell_id: String) -> R<()> {
    if let Ok(tx) = shell_tx(&state, &shell_id) {
        let _ = tx.send(ShellCmd::Close);
    }
    Ok(())
}
