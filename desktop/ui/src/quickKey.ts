import { ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
const setting = "waza.quick";
export const shortcut = ref(""),
  problem = ref("");
export async function register(key: string) {
  try {
    await invoke("quick_key", { key: key || null });
    shortcut.value = key;
    problem.value = "";
    try {
      localStorage.setItem(setting, key);
    } catch {
      problem.value = "无法保存偏好";
    }
  } catch (e) {
    problem.value =
      e === "conflict"
        ? "快捷键已被占用，请改键或从托盘打开 Waza"
        : "无法注册快捷键，请检查 Deck";
  }
}
export function restoreShortcut() {
  try {
    const key = localStorage.getItem(setting);
    if (key) void register(key);
  } catch {
    problem.value = "无法保存偏好";
  }
}
