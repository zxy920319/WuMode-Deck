import { computed, ref, shallowRef } from "vue";
import { defineStore } from "pinia";
import { invoke } from "@tauri-apps/api/core";

export type Run = {
  budget?: {
    level:"project"|"ticket"|"run"; limit:number; cents:number; remote:number;
    stop:boolean; paused:boolean; missing:boolean; status:string;
  }[];
  ticket: string;
  request: string;
  execution?: string;
  title?: string;
  key?: string;
  project?: string;
  phase: string;
  dispatchPhase?: string;
  milestoneStatus?: string;
  milestoneStep?: string;
  milestoneCount?: string;
  turn: number;
  started?: number;
  lastAnswer?: number;
  sequence?: number;
  receiptRecovered?: boolean;
  summary?: string;
  branch?: string;
  changes?: string;
  blocked?: boolean;
  checkout?: string;
  agent?: string;
};
export const toolNames: Record<string, string> = {
  codex: "Codex",
  dsh: "DeepSeek Harness",
  agy: "Antigravity",
  grok: "Grok",
  codebuddy: "CodeBuddy",
};
export const runTool = (run: Run) => run.agent?.toLowerCase() || "codex";
export const running = (r: Run) => ["reserved", "running"].includes(r.phase);
export const attention = (r: Run) => !running(r) && r.phase !== "done";
export function stage(r: Run) {
  if (r.milestoneStatus && !running(r) && !["done","pending","stopped","failed"].includes(r.phase)) {
    switch (r.milestoneStatus) {
      case "pending_integration": return "成果已交接 · 待集成";
      case "integrated": return "已集成 · 待里程碑合验";
      case "repair": return "合验退回 · 请核对原票";
      case "completed": return "已交接 · 待同步最终状态";
      default: return "里程碑状态待核对 · 请勿重复派发";
    }
  }
  switch (r.phase) {
    case "reserved":
      return "已领取 · 准备工作区";
    case "running":
      return r.turn
        ? "开发中 · 第 " + r.turn + " 轮"
        : "正在检查工单 · ticket-rubric";
    case "paused":
      return "已暂停 · 在 Hub 原票继续";
    case "stopped":
      return "已停止 · 保留本机修改";
    case "retryable":
      return "可恢复 · 在 Hub 原票继续";
    case "needs_input":
      return "需要你处理 · 请在 Hub 原票回答";
    case "waiting":
      return "等待外部条件 · 将自动重试";
    case "merge":
      return "等待合并 · 合并后自动核验关票";
    case "review":
      return r.blocked ? "需要处理 · 已回传" : "已回传 · 待核对交付";
    case "done":
      return r.dispatchPhase === "failed"
        ? "已关票 · 原派发失败，后续已收尾"
        : "已关票";
    case "pending":
      return "已保存 · 回执待核对";
    case "failed":
      return "执行失败";
    default:
      return "执行状态待核对";
  }
}
// IPC returns complete, flat snapshots. Preserve the rendered rows when
// neither their order nor any field changed, including removed fields.
function sameRun(a: Run, b: Run) {
  const keys = Object.keys(a) as (keyof Run)[];
  return keys.length === Object.keys(b).length &&
    keys.every(k => Object.hasOwn(b, k) && (k==="budget" ? JSON.stringify(a[k])===JSON.stringify(b[k]) : a[k] === b[k]));
}
export const useDevelopment = defineStore("development", () => {
  const rows = shallowRef<Run[]>([]),
    error = ref(false),
    busy = ref(false),
    checkedAt = ref(0);
  let generation = 0;
  function clear() {
    generation++;
    busy.value = error.value = false;
    checkedAt.value = nextSync = 0;
    rows.value = [];
  }
  const active = computed(() => rows.value.filter(running));
  const pending = computed(() => rows.value.filter(attention));
  let nextSync = 0;
  async function refresh(sync = false, localOnly = false) {
    if (busy.value || document.hidden) return;
    if (!localOnly && !sync && Date.now() >= nextSync && rows.value.some(r => ["failed","stopped","review","pending","retryable"].includes(r.phase))) sync = true;
    if (sync) nextSync = Date.now() + 60000;
    const id = generation;
    busy.value = true;
    try {
      const result = await invoke<Run[]>("development_history", { sync });
      if (id !== generation) return;
      if (!Array.isArray(result)) throw Error();
      const previous = rows.value;
      if (previous.length !== result.length || result.some((r, i) => !sameRun(r, previous[i])))
        rows.value = result;
      if (sync || !checkedAt.value) error.value = false;
      if (!error.value) checkedAt.value = Date.now();
    } catch {
      if (id === generation) error.value = true;
    } finally {
      if (id === generation) busy.value = false;
    }
  }
  return { rows, active, pending, refresh, error, busy, checkedAt, clear };
});
