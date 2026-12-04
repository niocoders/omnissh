<script setup lang="ts">
import { computed, ref } from "vue";
import type { SavedSession } from "../api";
import { sessions } from "../sessions";

const props = defineProps<{ mobile: boolean }>();
const emit = defineEmits<{
  (e: "open", s: SavedSession): void;
  (e: "edit", s: SavedSession): void;
  (e: "duplicate", s: SavedSession): void;
  (e: "remove", s: SavedSession): void;
  (e: "new"): void;
}>();

const q = ref("");
const collapsed = ref<Record<string, boolean>>({});
const menu = ref<{ x: number; y: number; s: SavedSession } | null>(null);

const groups = computed(() => {
  const kw = q.value.trim().toLowerCase();
  const map = new Map<string, SavedSession[]>();
  for (const s of sessions.value) {
    if (kw && !`${s.name} ${s.host} ${s.username} ${s.group ?? ""}`.toLowerCase().includes(kw)) continue;
    const g = s.group?.trim() || "默认";
    if (!map.has(g)) map.set(g, []);
    map.get(g)!.push(s);
  }
  return [...map.entries()]
    .sort((a, b) => a[0].localeCompare(b[0]))
    .map(([name, list]) => ({ name, list: list.sort((a, b) => a.name.localeCompare(b.name)) }));
});

function onClick(s: SavedSession) {
  if (props.mobile) emit("open", s);
}
function showMenu(ev: MouseEvent, s: SavedSession) {
  menu.value = { x: Math.min(ev.clientX, window.innerWidth - 180), y: Math.min(ev.clientY, window.innerHeight - 160), s };
  const close = () => {
    menu.value = null;
    window.removeEventListener("click", close);
  };
  setTimeout(() => window.addEventListener("click", close));
}
</script>

<template>
  <div class="sidebar-inner">
    <div class="sb-head">
      <input v-model="q" placeholder="搜索会话..." />
      <button class="primary" title="新建会话" @click="emit('new')">＋</button>
    </div>
    <div class="sb-list">
      <div v-if="!sessions.length" class="muted empty">还没有保存的会话<br />点击 ＋ 新建</div>
      <div v-for="g in groups" :key="g.name">
        <div class="group" @click="collapsed[g.name] = !collapsed[g.name]">
          {{ collapsed[g.name] ? "▸" : "▾" }} {{ g.name }} <span class="muted">({{ g.list.length }})</span>
        </div>
        <template v-if="!collapsed[g.name]">
          <div
            v-for="s in g.list"
            :key="s.id"
            class="item"
            :title="`${s.username}@${s.host}:${s.port}`"
            @click="onClick(s)"
            @dblclick="emit('open', s)"
            @contextmenu.prevent="showMenu($event, s)"
          >
            <div class="name">🖥 {{ s.name }}</div>
            <div class="sub muted">{{ s.username }}@{{ s.host }}:{{ s.port }}</div>
            <button class="icon more" @click.stop="showMenu($event, s)">⋯</button>
          </div>
        </template>
      </div>
    </div>
    <div v-if="menu" class="ctx-menu" :style="{ left: menu.x + 'px', top: menu.y + 'px' }">
      <div @click="emit('open', menu.s)">连接</div>
      <div @click="emit('edit', menu.s)">编辑</div>
      <div @click="emit('duplicate', menu.s)">复制会话</div>
      <hr />
      <div @click="emit('remove', menu.s)" style="color: #fca5a5">删除</div>
    </div>
  </div>
</template>

<style scoped>
.sidebar-inner { display: flex; flex-direction: column; height: 100%; }
.sb-head { display: flex; gap: 6px; padding: 10px; border-bottom: 1px solid var(--border); }
.sb-head button { padding: 4px 10px; font-size: 15px; }
.sb-list { flex: 1; overflow: auto; padding: 6px; }
.empty { text-align: center; padding: 40px 0; line-height: 1.8; }
.group { padding: 6px 6px; color: var(--text2); cursor: pointer; font-size: 12px; }
.item { position: relative; padding: 7px 10px 7px 16px; border-radius: 6px; cursor: pointer; }
.item:hover { background: var(--bg4); }
.item .name { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; padding-right: 20px; }
.item .sub { font-size: 11px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.item .more { position: absolute; right: 4px; top: 8px; opacity: 0; }
.item:hover .more { opacity: 1; }
</style>
