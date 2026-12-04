<script setup lang="ts">
import { computed, reactive, ref } from "vue";
import { api, errMsg, type FileEntry, type Progress } from "../api";
import { fmtSize, uid } from "../utils";
import FilePane from "./FilePane.vue";
import EditorDialog from "./EditorDialog.vue";

const props = defineProps<{ connId: string; mobile: boolean }>();
const emit = defineEmits<{ (e: "cd-terminal", path: string): void }>();

const localPane = ref<InstanceType<typeof FilePane>>();
const remotePane = ref<InstanceType<typeof FilePane>>();
const mobileSide = ref<"remote" | "local">("remote");
const editing = ref<string | null>(null);
const showQueue = ref(true);

interface Transfer {
  id: string;
  dir: "up" | "down";
  name: string;
  src: string;
  dst: string;
  status: "queued" | "running" | "done" | "error" | "canceled";
  transferred: number;
  total: number;
  files: string;
  speed: number;
  error?: string;
  _t?: number;
  _b?: number;
}
const transfers = reactive<Transfer[]>([]);
const MAX_PARALLEL = 2;

const active = computed(() => transfers.filter((t) => t.status === "running" || t.status === "queued").length);

function enqueue(dir: "up" | "down", entries: FileEntry[]) {
  const dst = dir === "down" ? localPane.value?.path : remotePane.value?.path;
  if (dst === undefined || dst === "") return;
  for (const e of entries) {
    transfers.unshift({ id: uid(), dir, name: e.name, src: e.path, dst, status: "queued", transferred: 0, total: e.size, files: "", speed: 0 });
  }
  showQueue.value = true;
  pump();
}

function pump() {
  let running = transfers.filter((t) => t.status === "running").length;
  for (const t of [...transfers].reverse()) {
    if (running >= MAX_PARALLEL) break;
    if (t.status === "queued") {
      running++;
      start(t);
    }
  }
}

function start(t: Transfer) {
  t.status = "running";
  t._t = performance.now();
  t._b = 0;
  const onP = (p: Progress) => {
    const now = performance.now();
    const dt = (now - (t._t ?? now)) / 1000;
    if (dt > 0.5) {
      t.speed = (p.transferred - (t._b ?? 0)) / dt;
      t._t = now;
      t._b = p.transferred;
    }
    t.transferred = p.transferred;
    t.total = p.total;
    t.files = p.filesTotal > 1 ? `${p.filesDone}/${p.filesTotal}` : "";
  };
  const job =
    t.dir === "down"
      ? api.download(props.connId, t.id, t.src, t.dst, onP)
      : api.upload(props.connId, t.id, t.src, t.dst, onP);
  job
    .then(() => {
      t.status = "done";
      t.transferred = t.total;
    })
    .catch((e) => {
      const m = errMsg(e);
      if (m.includes("取消")) t.status = "canceled";
      else {
        t.status = "error";
        t.error = m;
      }
    })
    .finally(() => {
      (t.dir === "down" ? localPane : remotePane).value?.refresh();
      pump();
    });
}

function cancel(t: Transfer) {
  if (t.status === "queued") t.status = "canceled";
  else if (t.status === "running") api.cancelTransfer(t.id);
}
function retry(t: Transfer) {
  t.status = "queued";
  t.error = undefined;
  t.transferred = 0;
  pump();
}
function clearDone() {
  for (let i = transfers.length - 1; i >= 0; i--) {
    if (["done", "canceled", "error"].includes(transfers[i].status)) transfers.splice(i, 1);
  }
}
const pct = (t: Transfer) => (t.total ? Math.min(100, (t.transferred / t.total) * 100) : t.status === "done" ? 100 : 0);
const statusText: Record<Transfer["status"], string> = { queued: "等待", running: "传输中", done: "完成", error: "失败", canceled: "已取消" };
</script>

<template>
  <div class="sftp">
    <div v-if="mobile" class="mobile-switch">
      <button :class="{ primary: mobileSide === 'remote' }" @click="mobileSide = 'remote'">远程</button>
      <button :class="{ primary: mobileSide === 'local' }" @click="mobileSide = 'local'">本地</button>
    </div>
    <div class="panes">
      <FilePane
        v-show="!mobile || mobileSide === 'local'"
        ref="localPane"
        kind="local"
        :conn-id="connId"
        :mobile="mobile"
        @transfer="enqueue('up', $event)"
        @dropped="enqueue('down', $event)"
      />
      <div v-if="!mobile" class="divider" />
      <FilePane
        v-show="!mobile || mobileSide === 'remote'"
        ref="remotePane"
        kind="remote"
        :conn-id="connId"
        :mobile="mobile"
        @transfer="enqueue('down', $event)"
        @dropped="enqueue('up', $event)"
        @edit="editing = $event.path"
        @cd-terminal="emit('cd-terminal', $event)"
      />
    </div>
    <div class="queue">
      <div class="q-head" @click="showQueue = !showQueue">
        <span>{{ showQueue ? "▾" : "▸" }} 传输队列</span>
        <span class="muted" v-if="active">（{{ active }} 个进行中）</span>
        <span style="flex: 1" />
        <button class="icon" @click.stop="clearDone">清除已完成</button>
      </div>
      <div v-if="showQueue" class="q-list">
        <div v-if="!transfers.length" class="muted" style="padding: 8px 12px">拖拽文件到另一侧，或双击文件即可传输</div>
        <div v-for="t in transfers" :key="t.id" class="q-row">
          <span class="dir" :class="t.dir">{{ t.dir === "up" ? "⬆" : "⬇" }}</span>
          <span class="q-name" :title="t.src + ' → ' + t.dst">{{ t.name }} <span class="muted">→ {{ t.dst }}</span></span>
          <div class="bar"><div :style="{ width: pct(t) + '%' }" :class="t.status" /></div>
          <span class="q-info muted">
            <template v-if="t.status === 'running'">{{ fmtSize(t.transferred) }}/{{ fmtSize(t.total) }} · {{ fmtSize(t.speed) }}/s {{ t.files }}</template>
            <template v-else-if="t.status === 'error'"><span style="color: #fca5a5" :title="t.error">{{ t.error }}</span></template>
            <template v-else>{{ statusText[t.status] }} {{ t.total ? fmtSize(t.total) : "" }}</template>
          </span>
          <button v-if="t.status === 'running' || t.status === 'queued'" class="icon" title="取消" @click="cancel(t)">✕</button>
          <button v-else-if="t.status === 'error' || t.status === 'canceled'" class="icon" title="重试" @click="retry(t)">↻</button>
          <span v-else style="width: 30px" />
        </div>
      </div>
    </div>
    <EditorDialog v-if="editing" :conn-id="connId" :path="editing" @close="editing = null; remotePane?.refresh()" />
  </div>
</template>

<style scoped>
.sftp { display: flex; flex-direction: column; height: 100%; min-height: 0; }
.mobile-switch { display: flex; gap: 6px; padding: 6px; background: var(--bg2); border-bottom: 1px solid var(--border); }
.mobile-switch button { flex: 1; }
.panes { flex: 1; display: flex; min-height: 0; }
.panes > :deep(.pane) { flex: 1; }
.divider { width: 1px; background: var(--border); }
.queue { border-top: 1px solid var(--border); background: var(--bg2); flex-shrink: 0; }
.q-head { display: flex; align-items: center; gap: 6px; padding: 4px 10px; cursor: pointer; font-size: 12px; }
.q-list { max-height: 150px; overflow: auto; }
.q-row { display: flex; align-items: center; gap: 8px; padding: 3px 10px; font-size: 12px; }
.q-row:hover { background: var(--bg3); }
.dir.up { color: #86efac; }
.dir.down { color: #93c5fd; }
.q-name { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.bar { width: 120px; height: 6px; background: var(--bg4); border-radius: 3px; overflow: hidden; flex-shrink: 0; }
.bar div { height: 100%; background: var(--accent); transition: width .2s; }
.bar div.done { background: var(--ok); }
.bar div.error { background: var(--err); }
.bar div.canceled { background: #555; }
.q-info { width: 220px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; flex-shrink: 0; }
@media (max-width: 767px) {
  .bar { width: 60px; }
  .q-info { width: 110px; }
}
</style>
