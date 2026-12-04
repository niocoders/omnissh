<script setup lang="ts">
import { onMounted, ref } from "vue";
import { api, errMsg } from "../api";
import { confirmBox } from "../dialogs";

const props = defineProps<{ connId: string; path: string }>();
const emit = defineEmits<{ (e: "close"): void }>();

const text = ref("");
const original = ref("");
const loading = ref(true);
const saving = ref(false);
const error = ref("");
const msg = ref("");

onMounted(async () => {
  try {
    text.value = await api.sftpReadText(props.connId, props.path);
    original.value = text.value;
  } catch (e) {
    error.value = errMsg(e);
  } finally {
    loading.value = false;
  }
});

async function save() {
  saving.value = true;
  try {
    await api.sftpWriteText(props.connId, props.path, text.value);
    original.value = text.value;
    msg.value = "已保存 " + new Date().toLocaleTimeString();
  } catch (e) {
    msg.value = "保存失败: " + errMsg(e);
  } finally {
    saving.value = false;
  }
}

async function close() {
  if (text.value !== original.value && !(await confirmBox("放弃修改？", "文件有未保存的修改"))) return;
  emit("close");
}

function onKey(e: KeyboardEvent) {
  if ((e.ctrlKey || e.metaKey) && e.key === "s") {
    e.preventDefault();
    save();
  } else if (e.key === "Tab") {
    e.preventDefault();
    const t = e.target as HTMLTextAreaElement;
    const s = t.selectionStart;
    text.value = text.value.slice(0, s) + "    " + text.value.slice(t.selectionEnd);
    requestAnimationFrame(() => (t.selectionStart = t.selectionEnd = s + 4));
  }
}
</script>

<template>
  <div class="modal-mask">
    <div class="modal editor">
      <header class="inline">
        <span style="flex: 1; overflow: hidden; text-overflow: ellipsis">✎ {{ path }}{{ text !== original ? " *" : "" }}</span>
      </header>
      <div class="body">
        <div v-if="loading" class="muted" style="padding: 20px">加载中...</div>
        <div v-else-if="error" style="padding: 20px; color: #fca5a5">{{ error }}</div>
        <textarea v-else v-model="text" spellcheck="false" @keydown="onKey" />
      </div>
      <footer>
        <span class="muted" style="margin-right: auto">{{ msg }}</span>
        <button @click="close">关闭</button>
        <button class="primary" :disabled="saving || !!error || loading" @click="save">保存 (Ctrl+S)</button>
      </footer>
    </div>
  </div>
</template>

<style scoped>
.editor { width: min(1000px, calc(100vw - 24px)); height: calc(100vh - 60px); }
.body { flex: 1; min-height: 0; display: flex; }
textarea {
  flex: 1; resize: none; border: none; border-radius: 0; background: #0b0d12;
  font-family: "Cascadia Mono", Menlo, Consolas, monospace; font-size: 13px; line-height: 1.5;
  padding: 10px 14px; white-space: pre; tab-size: 4;
}
</style>
