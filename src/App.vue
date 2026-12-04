<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, reactive, ref } from "vue";
import { api, errMsg, type SavedSession } from "./api";
import { loadSessions, removeSession, sessions, touchSession, upsertSession } from "./sessions";
import { confirmBox } from "./dialogs";
import { uid } from "./utils";
import SessionSidebar from "./components/SessionSidebar.vue";
import SessionDialog from "./components/SessionDialog.vue";
import TerminalView from "./components/TerminalView.vue";
import SftpView from "./components/SftpView.vue";
import DialogHost from "./components/DialogHost.vue";

type View = "term" | "sftp" | "split";
interface Tab {
  id: string;
  title: string;
  session: SavedSession;
  connId?: string;
  status: "connecting" | "connected" | "error" | "closed";
  error?: string;
  view: View;
  sftpMounted: boolean;
  split: number; // 终端占比 %
}

const tabs = reactive<Tab[]>([]);
const activeId = ref<string | null>(null);
const mobile = ref(window.innerWidth < 768);
const sidebarOpen = ref(!mobile.value);
const editing = ref<{ session: SavedSession | null } | null>(null);
const fontSize = ref(Number(localStorage.getItem("fontSize")) || 14);
const termRefs = reactive<Record<string, InstanceType<typeof TerminalView> | null>>({});

function onResize() {
  const m = window.innerWidth < 768;
  if (m !== mobile.value) {
    mobile.value = m;
    sidebarOpen.value = !m;
    // 手机端不支持分屏
    if (m) tabs.forEach((t) => t.view === "split" && (t.view = "term"));
  }
}
onMounted(() => {
  loadSessions();
  window.addEventListener("resize", onResize);
});
onBeforeUnmount(() => window.removeEventListener("resize", onResize));

async function connectTab(tab: Tab) {
  tab.status = "connecting";
  tab.error = undefined;
  try {
    tab.connId = await api.connect(tab.session);
    tab.status = "connected";
  } catch (e) {
    const m = errMsg(e);
    if (m.startsWith("HOST_KEY_CHANGED:")) {
      const ok = await confirmBox(
        "⚠ 主机密钥已变化",
        `${tab.session.host}:${tab.session.port} 的主机密钥与上次不同，可能存在中间人攻击！\n新指纹：${m.slice(17)}\n\n确定信任新密钥并继续连接吗？`,
      );
      if (ok) {
        await api.forgetHostKey(tab.session.host.trim(), Number(tab.session.port));
        return connectTab(tab);
      }
    }
    tab.status = "error";
    tab.error = m;
  }
}

function openSession(s: SavedSession) {
  const tab = reactive<Tab>({
    id: uid(),
    title: s.name || `${s.username}@${s.host}`,
    session: { ...s },
    status: "connecting",
    view: "term",
    sftpMounted: false,
    split: 60,
  }) as Tab;
  tabs.push(tab);
  activeId.value = tab.id;
  if (mobile.value) sidebarOpen.value = false;
  touchSession(s.id);
  connectTab(tab);
}

async function reconnect(tab: Tab) {
  if (tab.connId) api.disconnect(tab.connId).catch(() => {});
  tab.connId = undefined;
  await connectTab(tab);
}

function closeTab(tab: Tab) {
  if (tab.connId) api.disconnect(tab.connId).catch(() => {});
  const i = tabs.indexOf(tab);
  tabs.splice(i, 1);
  if (activeId.value === tab.id) activeId.value = tabs[Math.min(i, tabs.length - 1)]?.id ?? null;
}

function setView(tab: Tab, v: View) {
  tab.view = v;
  if (v !== "term") tab.sftpMounted = true;
}

function zoom(d: number) {
  fontSize.value = Math.max(9, Math.min(28, fontSize.value + d));
  localStorage.setItem("fontSize", String(fontSize.value));
}

function cdInTerminal(tab: Tab, path: string) {
  if (tab.view === "sftp") tab.view = mobile.value ? "term" : "split";
  termRefs[tab.id]?.sendText(`cd '${path.replace(/'/g, "'\\''")}'\r`);
}

// 分屏拖动
function startSplitDrag(tab: Tab, ev: MouseEvent) {
  const box = (ev.target as HTMLElement).parentElement!;
  const rect = box.getBoundingClientRect();
  const move = (e: MouseEvent) => {
    tab.split = Math.max(15, Math.min(85, ((e.clientY - rect.top) / rect.height) * 100));
  };
  const up = () => {
    window.removeEventListener("mousemove", move);
    window.removeEventListener("mouseup", up);
  };
  window.addEventListener("mousemove", move);
  window.addEventListener("mouseup", up);
}

// 会话管理
async function onSave(s: SavedSession) {
  await upsertSession(s);
  editing.value = null;
}
async function onConnect(s: SavedSession, save: boolean) {
  if (save) await upsertSession(s);
  editing.value = null;
  openSession(s);
}
async function onRemove(s: SavedSession) {
  if (await confirmBox("删除会话", `确定删除「${s.name}」吗？`)) removeSession(s.id);
}
function onDuplicate(s: SavedSession) {
  editing.value = { session: { ...s, id: uid(), name: s.name + " (副本)" } };
}

const recent = computed(() =>
  [...sessions.value].sort((a, b) => (b.lastUsed ?? 0) - (a.lastUsed ?? 0)).slice(0, 6),
);
</script>

<template>
  <div class="app" :class="{ mobile }">
    <header class="topbar">
      <button class="icon" title="会话管理" @click="sidebarOpen = !sidebarOpen">☰</button>
      <div class="logo" v-if="!mobile">OmniSSH</div>
      <div class="tabs">
        <div
          v-for="t in tabs"
          :key="t.id"
          class="tab"
          :class="{ active: t.id === activeId }"
          @click="activeId = t.id"
          @mousedown.middle.prevent="closeTab(t)"
        >
          <span class="dot" :class="t.status" />
          <span class="tab-title">{{ t.title }}</span>
          <span class="x" @click.stop="closeTab(t)">×</span>
        </div>
      </div>
      <button class="icon" title="新建会话" @click="editing = { session: null }">＋</button>
    </header>

    <div class="body">
      <aside v-show="sidebarOpen" class="sidebar">
        <SessionSidebar
          :mobile="mobile"
          @open="openSession"
          @new="editing = { session: null }"
          @edit="editing = { session: $event }"
          @duplicate="onDuplicate"
          @remove="onRemove"
        />
      </aside>
      <div v-if="mobile && sidebarOpen" class="backdrop" @click="sidebarOpen = false" />

      <main class="main">
        <div v-if="!tabs.length" class="welcome">
          <h1>OmniSSH</h1>
          <p class="muted">SSH 终端 + SFTP 文件管理，一个就够了</p>
          <button class="primary big" @click="editing = { session: null }">＋ 新建连接</button>
          <div v-if="recent.length" class="recent">
            <div class="muted" style="margin-bottom: 8px">最近使用</div>
            <div v-for="s in recent" :key="s.id" class="recent-item" @click="openSession(s)">
              🖥 {{ s.name }} <span class="muted">{{ s.username }}@{{ s.host }}</span>
            </div>
          </div>
        </div>

        <div v-for="t in tabs" v-show="t.id === activeId" :key="t.id" class="tab-page">
          <div class="toolbar">
            <span class="dot" :class="t.status" />
            <span class="host muted">{{ t.session.username }}@{{ t.session.host }}:{{ t.session.port }}</span>
            <span style="flex: 1" />
            <div class="seg">
              <button :class="{ on: t.view === 'term' }" @click="setView(t, 'term')">终端</button>
              <button :class="{ on: t.view === 'sftp' }" @click="setView(t, 'sftp')">文件</button>
              <button v-if="!mobile" :class="{ on: t.view === 'split' }" @click="setView(t, 'split')">分屏</button>
            </div>
            <button class="icon" title="缩小字体" @click="zoom(-1)">A-</button>
            <button class="icon" title="放大字体" @click="zoom(1)">A+</button>
            <button class="icon" title="重新连接" @click="reconnect(t)">↻</button>
          </div>

          <div class="tab-content">
            <div v-if="t.status === 'connecting'" class="overlay">
              <div class="spinner" />
              正在连接 {{ t.session.host }}...
            </div>
            <div v-else-if="t.status === 'error'" class="overlay">
              <div style="color: #fca5a5; max-width: 600px; text-align: center; word-break: break-all">{{ t.error }}</div>
              <div class="inline">
                <button class="primary" @click="connectTab(t)">重试</button>
                <button @click="editing = { session: t.session }">编辑会话</button>
              </div>
            </div>
            <div v-else-if="t.connId" class="split-box" :class="t.view">
              <div
                v-show="t.view !== 'sftp'"
                class="part-term"
                :style="t.view === 'split' ? { height: t.split + '%' } : {}"
              >
                <TerminalView
                  :key="t.connId"
                  :ref="(el: any) => (termRefs[t.id] = el)"
                  :conn-id="t.connId"
                  :active="t.id === activeId && t.view !== 'sftp'"
                  :mobile="mobile"
                  :font-size="fontSize"
                  @reconnect="reconnect(t)"
                />
              </div>
              <div v-if="t.view === 'split'" class="splitter" @mousedown.prevent="startSplitDrag(t, $event)" />
              <div v-if="t.sftpMounted" v-show="t.view !== 'term'" class="part-sftp">
                <SftpView :key="t.connId" :conn-id="t.connId" :mobile="mobile" @cd-terminal="cdInTerminal(t, $event)" />
              </div>
            </div>
          </div>
        </div>
      </main>
    </div>

    <SessionDialog
      v-if="editing"
      :session="editing.session"
      :mobile="mobile"
      @close="editing = null"
      @save="onSave"
      @connect="onConnect"
    />
    <DialogHost />
  </div>
</template>

<style scoped>
.app { display: flex; flex-direction: column; height: 100%; padding-top: env(safe-area-inset-top); }
.topbar {
  display: flex; align-items: center; gap: 6px; height: 40px; padding: 0 8px;
  background: var(--bg2); border-bottom: 1px solid var(--border); flex-shrink: 0;
}
.logo { font-weight: 700; letter-spacing: .5px; background: linear-gradient(90deg, #60a5fa, #a78bfa); -webkit-background-clip: text; background-clip: text; color: transparent; margin-right: 8px; }
.tabs { flex: 1; display: flex; gap: 2px; overflow-x: auto; height: 100%; align-items: flex-end; scrollbar-width: none; }
.tabs::-webkit-scrollbar { display: none; }
.tab {
  display: flex; align-items: center; gap: 6px; padding: 0 10px; height: 32px; max-width: 220px;
  border-radius: 6px 6px 0 0; cursor: pointer; color: var(--text2); flex-shrink: 0;
}
.tab:hover { background: var(--bg3); }
.tab.active { background: var(--bg); color: var(--text); }
.tab-title { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.tab .x { opacity: .5; padding: 0 2px; border-radius: 3px; }
.tab .x:hover { opacity: 1; background: var(--bg4); }
.dot { width: 8px; height: 8px; border-radius: 50%; background: #666; flex-shrink: 0; }
.dot.connected { background: var(--ok); }
.dot.connecting { background: var(--warn); }
.dot.error { background: var(--err); }

.body { flex: 1; display: flex; min-height: 0; position: relative; }
.sidebar { width: 250px; background: var(--bg2); border-right: 1px solid var(--border); flex-shrink: 0; }
.mobile .sidebar { position: absolute; z-index: 50; top: 0; bottom: 0; left: 0; width: 82vw; max-width: 320px; box-shadow: 10px 0 30px rgba(0,0,0,.5); }
.backdrop { position: absolute; inset: 0; background: rgba(0,0,0,.4); z-index: 40; }
.main { flex: 1; min-width: 0; display: flex; flex-direction: column; }

.welcome { margin: auto; text-align: center; padding: 20px; }
.welcome h1 { font-size: 40px; margin: 0 0 6px; background: linear-gradient(90deg, #60a5fa, #a78bfa); -webkit-background-clip: text; background-clip: text; color: transparent; }
.big { padding: 10px 26px; font-size: 15px; margin: 20px 0; }
.recent { text-align: left; min-width: 280px; }
.recent-item { padding: 8px 12px; border-radius: 6px; cursor: pointer; }
.recent-item:hover { background: var(--bg3); }

.tab-page { flex: 1; display: flex; flex-direction: column; min-height: 0; }
.toolbar { display: flex; align-items: center; gap: 6px; padding: 4px 8px; background: var(--bg2); border-bottom: 1px solid var(--border); }
.toolbar .host { font-size: 12px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.seg { display: flex; border: 1px solid var(--border); border-radius: 6px; overflow: hidden; }
.seg button { border: none; border-radius: 0; padding: 3px 12px; background: transparent; }
.seg button.on { background: var(--accent2); color: #fff; }
.tab-content { flex: 1; min-height: 0; position: relative; }
.overlay { position: absolute; inset: 0; display: flex; flex-direction: column; gap: 14px; align-items: center; justify-content: center; padding: 20px; }
.spinner { width: 28px; height: 28px; border: 3px solid var(--bg4); border-top-color: var(--accent); border-radius: 50%; animation: spin 1s linear infinite; }
@keyframes spin { to { transform: rotate(360deg); } }

.split-box { height: 100%; display: flex; flex-direction: column; }
.split-box.term .part-term, .split-box.sftp .part-sftp { flex: 1; min-height: 0; }
.split-box.split .part-term { flex-shrink: 0; min-height: 0; }
.split-box.split .part-sftp { flex: 1; min-height: 0; }
.splitter { height: 5px; cursor: row-resize; background: var(--border); flex-shrink: 0; }
.splitter:hover { background: var(--accent); }
</style>
