import { ref } from "vue";
import { api, type SavedSession } from "./api";

export const sessions = ref<SavedSession[]>([]);

export async function loadSessions() {
  try {
    const list = await api.sessionsLoad();
    sessions.value = Array.isArray(list) ? list : [];
  } catch (e) {
    console.error(e);
  }
}

async function persist() {
  // 未勾选“记住密码”的会话不落盘保存密码
  const data = sessions.value.map((s) => {
    const c = { ...s };
    if (!c.rememberPassword) {
      delete c.password;
      delete c.passphrase;
    }
    return c;
  });
  await api.sessionsSave(data);
}

export async function upsertSession(s: SavedSession) {
  const i = sessions.value.findIndex((x) => x.id === s.id);
  if (i >= 0) sessions.value[i] = { ...s };
  else sessions.value.push({ ...s });
  await persist();
}

export async function removeSession(id: string) {
  sessions.value = sessions.value.filter((s) => s.id !== id);
  await persist();
}

export async function touchSession(id: string) {
  const s = sessions.value.find((x) => x.id === id);
  if (s) {
    s.lastUsed = Date.now();
    await persist();
  }
}
