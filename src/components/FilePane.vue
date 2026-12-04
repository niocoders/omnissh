<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { writeText } from "@tauri-apps/plugin-clipboard-manager";
import { api, errMsg, type FileEntry } from "../api";
import { fmtSize, fmtTime, localJoin, localParent, remoteJoin, remoteParent } from "../utils";
import { alertBox, confirmBox, promptText } from "../dialogs";

const props = defineProps<{ kind: "local" | "remote"; connId: string; mobile: boolean }>();
const emit = defineEmits<{
  (e: "transfer", entries: FileEntry[]): void;
  (e: "edit", entry: FileEntry): void;
  (e: "cd-terminal", path: string): void;
  (e: "dropped", entries: FileEntry[]): void;
}>();

const DRAG_MIME = "application/x-omnissh";
const path = ref("");
const pathInput = ref("");
const entries = ref<FileEntry[]>([]);
const loading = ref(false);
const error = ref("");
const selected = ref<Set<string>>(new Set());
const lastClicked = ref<string | null>(null);
const sortKey = ref<"name" | "size" | "mtime">("name");
const sortAsc = ref(true);
const showHidden = ref(false);
const filter = ref("");
const dragOver = ref(false);
const menu = ref<{ x: number; y: number; entry: FileEntry | null } | null>(null);
const history: string[] = [];

const isRemote = props.kind === "remote";
const join = (d: string, n: string) => (isRemote ? remoteJoin(d, n) : localJoin(d, n));
const parent = (p: string) => (isRemote ? remoteParent(p) : localParent(p));

const view = computed(() => {
  const kw = filter.value.trim().toLowerCase();
  let list = entries.value.filter(
    (e) => (showHidden.value || !e.name.startsWith(".")) && (!kw || e.name.toLowerCase().includes(kw)),
  );
  const k = sortKey.value;
  const dir = sortAsc.value ? 1 : -1;
  list = [...list].sort((a, b) => {
    if (a.isDir !== b.isDir) return a.isDir ? -1 : 1;
    if (k === "name") return a.name.localeCompare(b.name, undefined, { numeric: true }) * dir;
    return (((a[k] ?? 0) as number) - ((b[k] ?? 0) as number)) * dir;
  });
  return list;
});

async function load(p: string, pushHistory = true) {
  loading.value = true;
  error.value = "";
  try {
    const list = isRemote ? await api.sftpList(props.connId, p) : await api.localList(p);
    if (pushHistory && path.value && path.value !== p) history.push(path.value);
    entries.value = list;
    path.value = p;
    pathInput.value = p;
    selected.value = new Set();
  } catch (e) {
    error.value = errMsg(e);
    pathInput.value = path.value;
  } finally {
    loading.value = false;
  }
}

const refresh = () => load(path.value, false);
const up = () => load(parent(path.value));
const back = () => {
  const p = history.pop();
  if (p !== undefined) load(p, false);
};
async function home() {
  try {
    const h = isRemote ? await api.sftpRealpath(props.connId, ".") : await api.localHome();
    await load(h);
  } catch (e) {
    error.value = errMsg(e);
  }
}

onMounted(home);

function sortBy(k: typeof sortKey.value) {
  if (sortKey.value === k) sortAsc.value = !sortAsc.value;
  else {
    sortKey.value = k;
    sortAsc.value = true;
  }
}

function clickRow(ev: MouseEvent, e: FileEntry) {
  const s = new Set(selected.value);
  if (ev.shiftKey && lastClicked.value) {
    const names = view.value.map((x) => x.path);
    const a = names.indexOf(lastClicked.value);
    const b = names.indexOf(e.path);
    if (a >= 0 && b >= 0) {
      const [lo, hi] = a < b ? [a, b] : [b, a];
      for (let i = lo; i <= hi; i++) s.add(names[i]);
    }
  } else if (ev.ctrlKey || ev.metaKey) {
    s.has(e.path) ? s.delete(e.path) : s.add(e.path);
  } else {
    s.clear();
    s.add(e.path);
  }
  selected.value = s;
  lastClicked.value = e.path;
  if (props.mobile && e.isDir && !ev.ctrlKey) load(e.path);
}

function openEntry(e: FileEntry) {
  if (e.isDir) load(e.path);
  else emit("transfer", [e]);
}

const selectedEntries = () => entries.value.filter((e) => selected.value.has(e.path));

function showMenu(ev: MouseEvent, e: FileEntry | null) {
  if (e && !selected.value.has(e.path)) selected.value = new Set([e.path]);
  if (!e) selected.value = new Set();
  menu.value = { x: Math.min(ev.clientX, window.innerWidth - 190), y: Math.min(ev.clientY, window.innerHeight - 320), entry: e };
  const close = () => {
    menu.value = null;
    window.removeEventListener("click", close);
  };
  setTimeout(() => window.addEventListener("click", close));
}

async function act(fn: () => Promise<unknown>) {
  try {
    await fn();
  } catch (e) {
    await alertBox("操作失败", errMsg(e));
  }
  await refresh();
}

async function mkdir() {
  const n = await promptText("新建文件夹", "新建文件夹");
  if (!n) return;
  const p = join(path.value, n);
  act(() => (isRemote ? api.sftpMkdir(props.connId, p) : api.localMkdir(p)));
}
async function newFile() {
  const n = await promptText("新建文件", "new.txt");
  if (!n) return;
  act(() => api.sftpCreateFile(props.connId, join(path.value, n)));
}
async function rename(e: FileEntry) {
  const n = await promptText("重命名", e.name);
  if (!n || n === e.name) return;
  const to = join(parent(e.path), n);
  act(() => (isRemote ? api.sftpRename(props.connId, e.path, to) : api.localRename(e.path, to)));
}
async function remove() {
  const list = selectedEntries();
  if (!list.length) return;
  const ok = await confirmBox("确认删除", `将永久删除 ${list.length} 项：\n${list.slice(0, 8).map((e) => e.name).join("\n")}${list.length > 8 ? "\n..." : ""}`);
  if (!ok) return;
  act(async () => {
    for (const e of list) await (isRemote ? api.sftpRemove(props.connId, e.path) : api.localRemove(e.path));
  });
}
async function chmod(e: FileEntry) {
  const cur = e.perm ? permToOctal(e.perm) : "644";
  const v = await promptText("修改权限 (八进制)", cur, e.path);
  if (!v || !/^[0-7]{3,4}$/.test(v)) return;
  act(() => api.sftpChmod(props.connId, e.path, parseInt(v, 8)));
}
function permToOctal(p: string) {
  let out = "";
  for (let i = 1; i < 10; i += 3) {
    let n = 0;
    if (p[i] === "r") n += 4;
    if (p[i + 1] === "w") n += 2;
    if (p[i + 2] === "x") n += 1;
    out += n;
  }
  return out;
}

// ---- 拖拽：在两个面板之间拖动以上传/下载
function onDragStart(ev: DragEvent, e: FileEntry) {
  if (!selected.value.has(e.path)) selected.value = new Set([e.path]);
  ev.dataTransfer?.setData(DRAG_MIME, JSON.stringify({ kind: props.kind, entries: selectedEntries() }));
  ev.dataTransfer!.effectAllowed = "copy";
}
function onDragOver(ev: DragEvent) {
  if (ev.dataTransfer?.types.includes(DRAG_MIME)) {
    ev.preventDefault();
    dragOver.value = true;
  }
}
function onDrop(ev: DragEvent) {
  dragOver.value = false;
  const raw = ev.dataTransfer?.getData(DRAG_MIME);
  if (!raw) return;
  ev.preventDefault();
  const data = JSON.parse(raw);
  if (data.kind !== props.kind) emit("dropped", data.entries);
}

function onKey(ev: KeyboardEvent) {
  if ((ev.target as HTMLElement).tagName === "INPUT") return;
  if (ev.key === "Delete") remove();
  else if (ev.key === "F5") {
    ev.preventDefault();
    refresh();
  } else if (ev.key === "Backspace") up();
  else if (ev.key === "F2") {
    const s = selectedEntries();
    if (s.length === 1) rename(s[0]);
  } else if ((ev.ctrlKey || ev.metaKey) && ev.key === "a") {
    ev.preventDefault();
    selected.value = new Set(view.value.map((e) => e.path));
  }
}

defineExpose({ path, refresh, selectedEntries });
</script>

<template>
  <div class="pane" :class="{ dragover: dragOver }" tabindex="0" @keydown="onKey"
       @dragover="onDragOver" @dragleave="dragOver = false" @drop="onDrop">
    <div class="pane-bar">
      <span class="badge" :class="kind">{{ isRemote ? "远程" : "本地" }}</span>
      <button class="icon" title="后退" @click="back">←</button>
      <button class="icon" title="上级目录" @click="up">↑</button>
      <button class="icon" title="主目录" @click="home">⌂</button>
      <button class="icon" title="刷新 (F5)" @click="refresh">⟳</button>
      <input class="path" v-model="pathInput" @keydown.enter="load(pathInput)" spellcheck="false" />
    </div>
    <div class="pane-bar sub">
      <input class="filter" v-model="filter" placeholder="过滤..." />
      <label class="inline muted"><input type="checkbox" v-model="showHidden" style="width: auto" />隐藏文件</label>
      <button class="icon" title="新建文件夹" @click="mkdir">📁＋</button>
      <button class="icon" :title="isRemote ? '下载选中项' : '上传选中项'" :disabled="!selected.size" @click="emit('transfer', selectedEntries())">
        {{ isRemote ? "⬇ 下载" : "⬆ 上传" }}
      </button>
    </div>
    <div class="list" @contextmenu.prevent.self="showMenu($event, null)" @click.self="selected = new Set()">
      <div class="row head">
        <span class="c-name" @click="sortBy('name')">名称 {{ sortKey === "name" ? (sortAsc ? "▲" : "▼") : "" }}</span>
        <span class="c-size" @click="sortBy('size')">大小 {{ sortKey === "size" ? (sortAsc ? "▲" : "▼") : "" }}</span>
        <span v-if="!mobile" class="c-time" @click="sortBy('mtime')">修改时间 {{ sortKey === "mtime" ? (sortAsc ? "▲" : "▼") : "" }}</span>
        <span v-if="!mobile && isRemote" class="c-perm">权限</span>
      </div>
      <div v-if="loading" class="hint muted">加载中...</div>
      <div v-else-if="error" class="hint err">{{ error }}</div>
      <div v-else-if="!view.length" class="hint muted">空目录</div>
      <div
        v-for="e in view"
        :key="e.path"
        class="row"
        :class="{ sel: selected.has(e.path) }"
        draggable="true"
        @dragstart="onDragStart($event, e)"
        @click="clickRow($event, e)"
        @dblclick="openEntry(e)"
        @contextmenu.prevent="showMenu($event, e)"
      >
        <span class="c-name" :title="e.name">
          <span class="ico">{{ e.isDir ? "📁" : e.isLink ? "🔗" : "📄" }}</span>{{ e.name }}
        </span>
        <span class="c-size">{{ e.isDir ? "" : fmtSize(e.size) }}</span>
        <span v-if="!mobile" class="c-time">{{ fmtTime(e.mtime) }}</span>
        <span v-if="!mobile && isRemote" class="c-perm">{{ e.perm }}</span>
      </div>
    </div>
    <div class="pane-foot muted">{{ view.length }} 项<template v-if="selected.size">，已选 {{ selected.size }}</template></div>

    <div v-if="menu" class="ctx-menu" :style="{ left: menu.x + 'px', top: menu.y + 'px' }">
      <template v-if="menu.entry">
        <div v-if="menu.entry.isDir" @click="load(menu.entry.path)">打开</div>
        <div @click="emit('transfer', selectedEntries())">{{ isRemote ? "下载" : "上传" }}</div>
        <div v-if="isRemote && !menu.entry.isDir" @click="emit('edit', menu.entry)">编辑</div>
        <div v-if="isRemote && menu.entry.isDir" @click="emit('cd-terminal', menu.entry.path)">在终端中打开</div>
        <hr />
        <div @click="rename(menu.entry)">重命名 (F2)</div>
        <div v-if="isRemote" @click="chmod(menu.entry)">修改权限</div>
        <div @click="writeText(menu.entry.path)">复制路径</div>
        <div @click="remove" style="color: #fca5a5">删除 (Del)</div>
        <hr />
      </template>
      <div @click="mkdir">新建文件夹</div>
      <div v-if="isRemote" @click="newFile">新建文件</div>
      <div @click="refresh">刷新 (F5)</div>
    </div>
  </div>
</template>

<style scoped>
.pane { display: flex; flex-direction: column; height: 100%; min-width: 0; min-height: 0; background: var(--bg2); outline: none; }
.pane.dragover { box-shadow: inset 0 0 0 2px var(--accent); }
.pane-bar { display: flex; gap: 4px; align-items: center; padding: 6px; border-bottom: 1px solid var(--border); }
.pane-bar.sub { padding: 4px 6px; }
.pane-bar .path { flex: 1; font-family: monospace; padding: 4px 8px; }
.pane-bar .filter { width: 140px; padding: 3px 8px; }
.pane-bar .inline { margin-right: auto; font-size: 12px; gap: 4px; }
.badge { font-size: 11px; padding: 2px 6px; border-radius: 4px; }
.badge.local { background: #14532d; color: #86efac; }
.badge.remote { background: #1e3a8a; color: #93c5fd; }
.list { flex: 1; overflow: auto; min-height: 0; }
.row { display: flex; align-items: center; padding: 3px 8px; gap: 8px; cursor: default; white-space: nowrap; }
.row:not(.head):hover { background: var(--bg3); }
.row.sel { background: #1e3a8a88 !important; }
.row.head { position: sticky; top: 0; background: var(--bg3); color: var(--text2); font-size: 12px; z-index: 1; cursor: pointer; }
.c-name { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; }
.c-size { width: 80px; text-align: right; color: var(--text2); }
.c-time { width: 130px; color: var(--text2); }
.c-perm { width: 90px; font-family: monospace; color: var(--text2); font-size: 12px; }
.ico { margin-right: 6px; }
.hint { padding: 20px; text-align: center; }
.err { color: #fca5a5; word-break: break-all; }
.pane-foot { padding: 3px 8px; font-size: 11px; border-top: 1px solid var(--border); }
</style>
