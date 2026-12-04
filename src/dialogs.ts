import { reactive } from "vue";

// 自定义模态框（部分平台 WebView 不支持 window.prompt）
interface DialogState {
  open: boolean;
  kind: "prompt" | "confirm" | "alert";
  title: string;
  message: string;
  value: string;
  resolve?: (v: any) => void;
}

export const dialog = reactive<DialogState>({
  open: false,
  kind: "alert",
  title: "",
  message: "",
  value: "",
});

function show<T>(kind: DialogState["kind"], title: string, message = "", value = ""): Promise<T> {
  return new Promise((resolve) => {
    Object.assign(dialog, { open: true, kind, title, message, value, resolve });
  });
}

export const promptText = (title: string, value = "", message = "") =>
  show<string | null>("prompt", title, message, value);
export const confirmBox = (title: string, message = "") => show<boolean>("confirm", title, message);
export const alertBox = (title: string, message = "") => show<void>("alert", title, message);

export function closeDialog(ok: boolean) {
  const r = dialog.resolve;
  dialog.open = false;
  dialog.resolve = undefined;
  if (!r) return;
  if (dialog.kind === "prompt") r(ok ? dialog.value : null);
  else if (dialog.kind === "confirm") r(ok);
  else r(undefined);
}
