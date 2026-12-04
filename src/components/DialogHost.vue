<script setup lang="ts">
import { nextTick, ref, watch } from "vue";
import { dialog, closeDialog } from "../dialogs";

const input = ref<HTMLInputElement>();
watch(
  () => dialog.open,
  async (o) => {
    if (o && dialog.kind === "prompt") {
      await nextTick();
      input.value?.focus();
      input.value?.select();
    }
  },
);
</script>

<template>
  <div v-if="dialog.open" class="modal-mask" @mousedown.self="closeDialog(false)">
    <div class="modal" style="width: min(420px, calc(100vw - 24px))">
      <header>{{ dialog.title }}</header>
      <div class="content">
        <p v-if="dialog.message" style="margin: 0 0 10px; white-space: pre-wrap; word-break: break-all">
          {{ dialog.message }}
        </p>
        <input
          v-if="dialog.kind === 'prompt'"
          ref="input"
          v-model="dialog.value"
          @keydown.enter="closeDialog(true)"
          @keydown.esc="closeDialog(false)"
        />
      </div>
      <footer>
        <button v-if="dialog.kind !== 'alert'" @click="closeDialog(false)">取消</button>
        <button class="primary" @click="closeDialog(true)">确定</button>
      </footer>
    </div>
  </div>
</template>
