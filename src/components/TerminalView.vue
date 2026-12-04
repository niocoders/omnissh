<script setup lang="ts">
import { nextTick, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { Terminal } from "@xterm/xterm";
import { FitAddon } from "@xterm/addon-fit";
import { WebLinksAddon } from "@xterm/addon-web-links";
import { readText, writeText } from "@tauri-apps/plugin-clipboard-manager";
import { api, errMsg, type ShellEvent } from "../api";

const props = defineProps<{ connId: string; active: boolean; mobile: boolean; fontSize: number }>();
const emit = defineEmits<{ (e: "closed"): void; (e: "reconnect"): void }>();

const el = ref<HTMLDivElement>();
const ctrl = ref(false);
const alt = ref(false);
let term: Terminal;
let fit: FitAddon;
let ro: ResizeObserver | undefined;
let shellId: string | null = null;
let closed = false;

function b64ToBytes(s: string) {
  const bin = atob(s);
  const out = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) out[i] = bin.charCodeAt(i);
  return out;
}

function onEvent(e: ShellEvent) {
  if (e.type === "data") term.write(b64ToBytes(e.data));
  else if (e.type === "exit") term.write(`\r\n\x1b[90m[进程退出，代码 ${e.code}]\x1b[0m`);
  else if (e.type === "closed") {
    closed = true;
    shellId = null;
    term.write("\r\n\x1b[33m[连接已断开，按 Enter 重新连接]\x1b[0m\r\n");
    emit("closed");
  }
}

function send(data: string) {
  if (closed) {
    if (data === "\r") emit("reconnect");
    return;
  }
  if (!shellId) return;
  // 移动端虚拟 Ctrl / Alt 键
  if (ctrl.value && data.length === 1) {
    const c = data.toUpperCase().charCodeAt(0);
    if (c >= 64 && c <= 95) data = String.fromCharCode(c - 64);
    ctrl.value = false;
  }
  if (alt.value) {
    data = "\x1b" + data;
    alt.value = false;
  }
  api.shellWrite(shellId, data).catch(() => {});
}

async function paste() {
  try {
    const t = await readText();
    if (t) term.paste(t);
  } catch {}
  term.focus();
}

function doFit() {
  if (!el.value || el.value.clientWidth < 20 || el.value.clientHeight < 20) return;
  try {
    fit.fit();
  } catch {}
}

onMounted(async () => {
  term = new Terminal({
    fontFamily: '"Cascadia Mono", "JetBrains Mono", Menlo, Consolas, "DejaVu Sans Mono", "Noto Sans Mono CJK SC", monospace',
    fontSize: props.fontSize,
    cursorBlink: true,
    scrollback: 10000,
    allowProposedApi: true,
    macOptionIsMeta: true,
    theme: {
      background: "#0b0d12",
      foreground: "#d6dae3",
      cursor: "#60a5fa",
      selectionBackground: "#3b82f655",
      black: "#1e2230", red: "#f87171", green: "#4ade80", yellow: "#facc15",
      blue: "#60a5fa", magenta: "#c084fc", cyan: "#22d3ee", white: "#d6dae3",
      brightBlack: "#5b6478", brightRed: "#fca5a5", brightGreen: "#86efac", brightYellow: "#fde68a",
      brightBlue: "#93c5fd", brightMagenta: "#d8b4fe", brightCyan: "#67e8f9", brightWhite: "#ffffff",
    },
  });
  fit = new FitAddon();
  term.loadAddon(fit);
  term.loadAddon(new WebLinksAddon());
  term.open(el.value!);
  doFit();

  term.onData(send);
  term.onResize(({ cols, rows }) => {
    if (shellId) api.shellResize(shellId, cols, rows).catch(() => {});
  });
  // Xshell 风格：选中即复制
  term.onSelectionChange(() => {
    const s = term.getSelection();
    if (s) writeText(s).catch(() => {});
  });
  term.attachCustomKeyEventHandler((e) => {
    if (e.type !== "keydown") return true;
    const mod = e.ctrlKey || e.metaKey;
    if (mod && e.shiftKey && e.code === "KeyC") {
      const s = term.getSelection();
      if (s) writeText(s).catch(() => {});
      return false;
    }
    if (mod && e.shiftKey && e.code === "KeyV") {
      paste();
      return false;
    }
    if (e.metaKey && !e.ctrlKey && e.code === "KeyV") {
      paste();
      return false;
    }
    return true;
  });
  el.value!.addEventListener("contextmenu", (ev) => {
    ev.preventDefault();
    paste();
  });

  ro = new ResizeObserver(() => doFit());
  ro.observe(el.value!);

  try {
    term.write("\x1b[90m正在打开终端...\x1b[0m\r\n");
    shellId = await api.shellOpen(props.connId, term.cols, term.rows, onEvent);
  } catch (e) {
    term.write(`\r\n\x1b[31m打开终端失败: ${errMsg(e)}\x1b[0m\r\n`);
  }
  if (props.active) term.focus();
});

watch(
  () => props.active,
  async (a) => {
    if (a) {
      await nextTick();
      doFit();
      term?.focus();
    }
  },
);
watch(
  () => props.fontSize,
  (s) => {
    term.options.fontSize = s;
    doFit();
  },
);

onBeforeUnmount(() => {
  if (shellId) api.shellClose(shellId).catch(() => {});
  ro?.disconnect();
  term?.dispose();
});

const keys: [string, string][] = [
  ["Esc", "\x1b"], ["Tab", "\t"], ["↑", "\x1b[A"], ["↓", "\x1b[B"], ["←", "\x1b[D"], ["→", "\x1b[C"],
  ["Home", "\x1b[H"], ["End", "\x1b[F"], ["PgUp", "\x1b[5~"], ["PgDn", "\x1b[6~"],
  ["|", "|"], ["/", "/"], ["-", "-"], ["~", "~"], ["^C", "\x03"], ["^D", "\x04"], ["^Z", "\x1a"],
];
function keyBtn(seq: string) {
  send(seq);
  term.focus();
}

defineExpose({
  sendText: (t: string) => send(t),
  focus: () => term?.focus(),
});
</script>

<template>
  <div class="term-wrap">
    <div ref="el" class="term" />
    <div v-if="mobile" class="keybar" @mousedown.prevent>
      <button :class="{ on: ctrl }" @click="ctrl = !ctrl; term.focus()">Ctrl</button>
      <button :class="{ on: alt }" @click="alt = !alt; term.focus()">Alt</button>
      <button v-for="k in keys" :key="k[0]" @click="keyBtn(k[1])">{{ k[0] }}</button>
      <button @click="paste">粘贴</button>
    </div>
  </div>
</template>

<style scoped>
.term-wrap { display: flex; flex-direction: column; height: 100%; min-height: 0; background: #0b0d12; }
.term { flex: 1; min-height: 0; padding: 4px 0 0 6px; }
.keybar {
  display: flex; gap: 4px; overflow-x: auto; padding: 6px; background: var(--bg2);
  border-top: 1px solid var(--border); flex-shrink: 0;
  padding-bottom: calc(6px + env(safe-area-inset-bottom));
}
.keybar button { padding: 6px 10px; flex-shrink: 0; font-size: 12px; }
.keybar button.on { background: var(--accent2); color: #fff; }
</style>
