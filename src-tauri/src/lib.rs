mod local;
mod sftp;
mod ssh;
mod state;
mod store;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .manage(state::AppState::default())
        .invoke_handler(tauri::generate_handler![
            ssh::ssh_connect,
            ssh::ssh_disconnect,
            ssh::shell_open,
            ssh::shell_write,
            ssh::shell_resize,
            ssh::shell_close,
            sftp::sftp_realpath,
            sftp::sftp_list,
            sftp::sftp_mkdir,
            sftp::sftp_create_file,
            sftp::sftp_rename,
            sftp::sftp_chmod,
            sftp::sftp_remove,
            sftp::sftp_read_text,
            sftp::sftp_write_text,
            sftp::sftp_download,
            sftp::sftp_upload,
            sftp::transfer_cancel,
            local::local_home,
            local::local_list,
            local::local_mkdir,
            local::local_remove,
            local::local_rename,
            store::sessions_load,
            store::sessions_save,
            store::forget_host_key,
        ])
        .run(tauri::generate_context!())
        .expect("error while running OmniSSH");
}
