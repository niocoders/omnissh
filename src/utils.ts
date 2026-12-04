// 路径工具：远程统一使用 POSIX 路径；本地需要兼容 Windows

export const remoteJoin = (dir: string, name: string) =>
  dir.endsWith("/") ? dir + name : dir + "/" + name;

export function remoteParent(p: string): string {
  if (!p || p === "/") return "/";
  const t = p.replace(/\/+$/, "");
  const i = t.lastIndexOf("/");
  return i <= 0 ? "/" : t.slice(0, i);
}

export const isWinPath = (p: string) => /^[A-Za-z]:/.test(p) || p.includes("\\");

export function localJoin(dir: string, name: string) {
  const sep = isWinPath(dir) ? "\\" : "/";
  return dir.endsWith(sep) ? dir + name : dir + sep + name;
}

/** 返回 "" 表示 Windows 盘符列表 */
export function localParent(p: string): string {
  if (p === "") return "";
  if (isWinPath(p)) {
    const t = p.replace(/\\+$/, "");
    if (/^[A-Za-z]:$/.test(t)) return "";
    const i = t.lastIndexOf("\\");
    if (i < 0) return "";
    const parent = t.slice(0, i);
    return /^[A-Za-z]:$/.test(parent) ? parent + "\\" : parent;
  }
  return remoteParent(p);
}

export function basename(p: string) {
  const t = p.replace(/[\\/]+$/, "");
  const i = Math.max(t.lastIndexOf("/"), t.lastIndexOf("\\"));
  return i >= 0 ? t.slice(i + 1) : t;
}

export function fmtSize(n: number): string {
  if (n < 1024) return n + " B";
  const u = ["KB", "MB", "GB", "TB"];
  let v = n;
  let i = -1;
  do {
    v /= 1024;
    i++;
  } while (v >= 1024 && i < u.length - 1);
  return v.toFixed(v < 10 ? 2 : 1) + " " + u[i];
}

export function fmtTime(sec?: number | null): string {
  if (!sec) return "";
  const d = new Date(sec * 1000);
  const z = (x: number) => String(x).padStart(2, "0");
  return `${d.getFullYear()}-${z(d.getMonth() + 1)}-${z(d.getDate())} ${z(d.getHours())}:${z(d.getMinutes())}`;
}

export function uid() {
  return Math.random().toString(36).slice(2) + Date.now().toString(36);
}
