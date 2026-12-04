<script setup lang="ts">
import { computed, reactive } from "vue";
import { open } from "@tauri-apps/plugin-dialog";
import type { SavedSession } from "../api";
import { uid } from "../utils";

const props = defineProps<{ session?: SavedSession | null; mobile: boolean }>();
const emit = defineEmits<{
  (e: "save", s: SavedSession): void;
  (e: "connect", s: SavedSession, save: boolean): void;
  (e: "close"): void;
}>();

const isNew = !props.session;
const form = reactive<SavedSession>(
  props.session
    ? { ...props.session }
    : { id: uid(), name: "", group: "", host: "", port: 22, username: "root", authType: "password", rememberPassword: true },
);

const valid = computed(() => form.host.trim() && form.username.trim() && Number(form.port) > 0);

function normalized(): SavedSession {
  return { ...form, port: Number(form.port) || 22, name: form.name.trim() || `${form.username}@${form.host}` };
}

async function pickKey() {
  const f = await open({ multiple: false, directory: false, title: "选择私钥文件" });
  if (typeof f === "string") form.keyPath = f;
}
</script>

<template>
  <div class="modal-mask" @mousedown.self="emit('close')">
    <div class="modal">
      <header>{{ isNew ? "新建会话" : "编辑会话" }}</header>
      <div class="content">
        <div class="form-row">
          <label>名称</label>
          <input v-model="form.name" placeholder="可选，默认 user@host" />
        </div>
        <div class="form-row">
          <label>分组</label>
          <input v-model="form.group" placeholder="可选，例如：生产 / 测试" />
        </div>
        <div class="form-grid">
          <div class="form-row">
            <label>主机</label>
            <input v-model="form.host" placeholder="192.168.1.10 或 example.com" autocapitalize="off" />
          </div>
          <div class="form-row">
            <label>端口</label>
            <input v-model.number="form.port" type="number" min="1" max="65535" />
          </div>
        </div>
        <div class="form-row">
          <label>用户名</label>
          <input v-model="form.username" autocapitalize="off" />
        </div>
        <div class="form-row">
          <label>认证方式</label>
          <div class="inline">
            <label class="inline"><input type="radio" value="password" v-model="form.authType" style="width: auto" />密码</label>
            <label class="inline"><input type="radio" value="key" v-model="form.authType" style="width: auto" />公钥</label>
          </div>
        </div>
        <template v-if="form.authType === 'password'">
          <div class="form-row">
            <label>密码</label>
            <input v-model="form.password" type="password" @keydown.enter="valid && emit('connect', normalized(), true)" />
          </div>
        </template>
        <template v-else>
          <div class="form-row" v-if="!mobile">
            <label>私钥文件</label>
            <div class="inline">
              <input v-model="form.keyPath" placeholder="~/.ssh/id_ed25519" />
              <button @click="pickKey">浏览</button>
            </div>
          </div>
          <div class="form-row">
            <label>{{ mobile ? "私钥内容" : "或粘贴私钥内容（优先）" }}</label>
            <textarea v-model="form.keyData" rows="4" placeholder="-----BEGIN OPENSSH PRIVATE KEY-----" style="font-family: monospace; font-size: 11px" />
          </div>
          <div class="form-row">
            <label>私钥密码（可选）</label>
            <input v-model="form.passphrase" type="password" />
          </div>
        </template>
        <label class="inline muted">
          <input type="checkbox" v-model="form.rememberPassword" style="width: auto" />
          记住密码（以明文保存在本机配置目录）
        </label>
      </div>
      <footer>
        <button @click="emit('close')">取消</button>
        <button :disabled="!valid" @click="emit('save', normalized())">保存</button>
        <button v-if="isNew" :disabled="!valid" @click="emit('connect', normalized(), false)">仅连接</button>
        <button class="primary" :disabled="!valid" @click="emit('connect', normalized(), true)">保存并连接</button>
      </footer>
    </div>
  </div>
</template>
