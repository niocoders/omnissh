use std::collections::HashMap;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use russh::client::Handle;
use russh_sftp::client::SftpSession;
use tokio::sync::mpsc::UnboundedSender;

use crate::ssh::Client;

pub type R<T> = Result<T, String>;

/// 把任意错误转换成 String，方便返回给前端
pub trait ErrStr<T> {
    fn e(self) -> R<T>;
}
impl<T, E: std::fmt::Display> ErrStr<T> for Result<T, E> {
    fn e(self) -> R<T> {
        self.map_err(|e| e.to_string())
    }
}

pub enum ShellCmd {
    Data(Vec<u8>),
    Resize(u32, u32),
    Close,
}

pub struct Conn {
    pub handle: Handle<Client>,
    pub sftp: tokio::sync::Mutex<Option<Arc<SftpSession>>>,
}

#[derive(Default)]
pub struct AppState {
    pub conns: Mutex<HashMap<String, Arc<Conn>>>,
    pub shells: Mutex<HashMap<String, UnboundedSender<ShellCmd>>>,
    pub cancels: Mutex<HashMap<String, Arc<AtomicBool>>>,
}

impl AppState {
    pub fn conn(&self, id: &str) -> R<Arc<Conn>> {
        self.conns
            .lock()
            .unwrap()
            .get(id)
            .cloned()
            .ok_or_else(|| "连接不存在或已断开".to_string())
    }
}
