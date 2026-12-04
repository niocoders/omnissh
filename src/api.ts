import { invoke, Channel } from "@tauri-apps/api/core";

export interface FileEntry {
  name: string;
  path: string;
  isDir: boolean;
  isLink: boolean;
  size: number;
  mtime?: number | null;
  perm?: string | null;
  owner?: string | null;
}

export interface SavedSession {
  id: string;
  name: string;
  group?: string;
  host: string;
  port: number;
  username: string;
  authType: "password" | "key";
  password?: string;
  rememberPassword?: boolean;
  keyPath?: string;
  keyData?: string;
  passphrase?: string;
  lastUsed?: number;
}

export type ShellEvent =
  | { type: "data"; data: string }
  | { type: "exit"; code: number }
  | { type: "closed" };

export interface Progress {
  transferred: number;
  total: number;
  current: string;
  filesDone: number;
  filesTotal: number;
}

export const api = {
  connect: (s: SavedSession) =>
    invoke<string>("ssh_connect", {
      params: {
        host: s.host.trim(),
        port: Number(s.port) || 22,
        username: s.username.trim(),
        authType: s.authType,
        password: s.password ?? null,
        keyPath: s.keyPath ?? null,
        keyData: s.keyData ?? null,
        passphrase: s.passphrase ?? null,
      },
    }),
  disconnect: (connId: string) => invoke<void>("ssh_disconnect", { connId }),
  forgetHostKey: (host: string, port: number) => invoke<void>("forget_host_key", { host, port }),

  shellOpen(connId: string, cols: number, rows: number, onEvent: (e: ShellEvent) => void) {
    const ch = new Channel<ShellEvent>();
    ch.onmessage = onEvent;
    return invoke<string>("shell_open", { connId, cols, rows, onEvent: ch });
  },
  shellWrite: (shellId: string, data: string) => invoke<void>("shell_write", { shellId, data }),
  shellResize: (shellId: string, cols: number, rows: number) =>
    invoke<void>("shell_resize", { shellId, cols, rows }),
  shellClose: (shellId: string) => invoke<void>("shell_close", { shellId }),

  sftpRealpath: (connId: string, path: string) => invoke<string>("sftp_realpath", { connId, path }),
  sftpList: (connId: string, path: string) => invoke<FileEntry[]>("sftp_list", { connId, path }),
  sftpMkdir: (connId: string, path: string) => invoke<void>("sftp_mkdir", { connId, path }),
  sftpCreateFile: (connId: string, path: string) => invoke<void>("sftp_create_file", { connId, path }),
  sftpRename: (connId: string, from: string, to: string) => invoke<void>("sftp_rename", { connId, from, to }),
  sftpChmod: (connId: string, path: string, mode: number) => invoke<void>("sftp_chmod", { connId, path, mode }),
  sftpRemove: (connId: string, path: string) => invoke<void>("sftp_remove", { connId, path }),
  sftpReadText: (connId: string, path: string) => invoke<string>("sftp_read_text", { connId, path }),
  sftpWriteText: (connId: string, path: string, content: string) =>
    invoke<void>("sftp_write_text", { connId, path, content }),

  download(connId: string, transferId: string, remote: string, localDir: string, onProgress: (p: Progress) => void) {
    const ch = new Channel<Progress>();
    ch.onmessage = onProgress;
    return invoke<void>("sftp_download", { connId, transferId, remote, localDir, onProgress: ch });
  },
  upload(connId: string, transferId: string, local: string, remoteDir: string, onProgress: (p: Progress) => void) {
    const ch = new Channel<Progress>();
    ch.onmessage = onProgress;
    return invoke<void>("sftp_upload", { connId, transferId, local, remoteDir, onProgress: ch });
  },
  cancelTransfer: (transferId: string) => invoke<void>("transfer_cancel", { transferId }),

  localHome: () => invoke<string>("local_home"),
  localList: (path: string) => invoke<FileEntry[]>("local_list", { path }),
  localMkdir: (path: string) => invoke<void>("local_mkdir", { path }),
  localRemove: (path: string) => invoke<void>("local_remove", { path }),
  localRename: (from: string, to: string) => invoke<void>("local_rename", { from, to }),

  sessionsLoad: () => invoke<SavedSession[]>("sessions_load"),
  sessionsSave: (data: SavedSession[]) => invoke<void>("sessions_save", { data }),
};

export function errMsg(e: unknown): string {
  if (typeof e === "string") return e;
  if (e instanceof Error) return e.message;
  return JSON.stringify(e);
}
