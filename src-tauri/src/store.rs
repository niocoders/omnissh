use std::collections::HashMap;
use std::path::PathBuf;

use serde_json::Value;
use tauri::{AppHandle, Manager};

use crate::state::{ErrStr, R};

fn config_dir(app: &AppHandle) -> R<PathBuf> {
    let dir = app.path().app_config_dir().e()?;
    std::fs::create_dir_all(&dir).e()?;
    Ok(dir)
}

pub fn known_hosts_path(app: &AppHandle) -> R<PathBuf> {
    Ok(config_dir(app)?.join("known_hosts.json"))
}

pub fn load_known(path: &PathBuf) -> HashMap<String, String> {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save_known(path: &PathBuf, map: &HashMap<String, String>) {
    if let Ok(s) = serde_json::to_string_pretty(map) {
        let _ = std::fs::write(path, s);
    }
}

/// 读取已保存的会话列表（数据结构由前端定义）
#[tauri::command]
pub fn sessions_load(app: AppHandle) -> R<Value> {
    let p = config_dir(&app)?.join("sessions.json");
    match std::fs::read_to_string(&p) {
        Ok(s) => serde_json::from_str(&s).e(),
        Err(_) => Ok(Value::Array(vec![])),
    }
}

#[tauri::command]
pub fn sessions_save(app: AppHandle, data: Value) -> R<()> {
    let p = config_dir(&app)?.join("sessions.json");
    std::fs::write(p, serde_json::to_string_pretty(&data).e()?).e()
}

/// 当服务器主机密钥变化时，用户确认后删除旧记录
#[tauri::command]
pub fn forget_host_key(app: AppHandle, host: String, port: u16) -> R<()> {
    let p = known_hosts_path(&app)?;
    let mut map = load_known(&p);
    map.remove(&format!("{host}:{port}"));
    save_known(&p, &map);
    Ok(())
}
