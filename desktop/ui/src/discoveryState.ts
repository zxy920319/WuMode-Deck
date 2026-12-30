import { computed, reactive, onBeforeUnmount, ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { language, displayMessage } from "./messages";
import { windowSession } from "./scanSession";

export const t = (zh: string, en: string) => (language() === "en-US" ? en : zh);
export const key = (id?: number[]) => id?.join(",") ?? "";
export const same = (a: string, b: string) =>
  a.length > 0 && a.toLowerCase() === b.toLowerCase();
export const basename = (path: string) =>
  path.split(/[\\/]/).filter(Boolean).pop() || path;
export const time = (ms?: number) =>
  ms
    ? new Date(ms).toLocaleString(language(), {
        year: "numeric",
        month: "short",
        day: "numeric",
        hour: "2-digit",
        minute: "2-digit",
        second: "2-digit",
      })
    : t("时间未知", "Time unknown");
export function relative(ms?: number, now = Date.now()) {
  if (!ms || !Number.isFinite(ms)) return t("时间未知", "Time unknown");
  const seconds = Math.floor((now - ms) / 1000);
  if (seconds < -60) return time(ms);
  if (seconds < 60) return t("刚刚", "Just now");
  const formatter = new Intl.RelativeTimeFormat(language(), {
    numeric: "auto",
  });
  for (const [unit, span] of [
    ["year", 31536000],
    ["month", 2592000],
    ["day", 86400],
    ["hour", 3600],
    ["minute", 60],
  ] as const) {
    if (seconds >= span)
      return formatter.format(-Math.floor(seconds / span), unit);
  }
  return time(ms);
}
export function useRelativeTime() {
  const now = ref(Date.now());
  const timer = window.setInterval(() => (now.value = Date.now()), 30000);
  onBeforeUnmount(() => clearInterval(timer));
  return (ms?: number) => relative(ms, now.value);
}
export type Project = {
  id: number[];
  root: number[];
  name: string;
  archived: boolean;
  added?: number;
  location?: string;
};
export type Choice = { id: number[]; label: string | null };
export type Phase =
  "pending" | "running" | "paused" | "completed" | "interrupted";
export type Task = {
  branch: string;
  title: string;
  repo: string;
  path: string;
  updated: number;
  phase: Phase;
  codex: boolean;
  result: string;
};
export type View = {
  items: Project[];
  choices: Choice[];
  tasks?: Task[];
  candidate?: string;
  picked?: number[];
};
export type Panel =
  | "register"
  | "newTask"
  | "projects"
  | "project"
  | "task"
  | "requestHistory"
  | "layout";
export type Decision = {
  id: string;
  title: string;
  source: string;
  project: string;
  approved: boolean;
};
export const projectIndex = (action: Record<string, unknown>) =>
  invoke<View>("project_index", { action });
export const localTask = (request: Record<string, unknown>) =>
  invoke<{ id: number; message: string; ended: boolean }>("local_task", {
    request,
  });
const prefKey = "wumode.deck.home.layout";
export function preferences() {
  try {
    const v = JSON.parse(localStorage.getItem(prefKey) ?? "null");
    return {
      first: (v?.first ?? v?.tab) === 1 ? 1 : 0,
      compact: v?.compact === true,
    };
  } catch {
    return { first: 0, compact: false };
  }
}
export const useDiscovery = windowSession(() => {
  const layout = preferences();
  const state = reactive({
    layout,
    tab: layout.first,
    storageError: false,
    panel: undefined as Panel | undefined,
    projectId: "",
    taskId: "",
    receipt: "",
    selectedRequest: "",
    decisions: [] as Decision[],
    queueSeen: false,
    remoteReceipt: false,
    items: [] as Project[],
    choices: [] as Choice[],
    tasks: [] as Task[],
    draft: {
      root: undefined as number[] | undefined,
      repo: "",
      parent: "",
      selection: 0,
      title: "",
    },
    busy: "",
    error: "",
    readError: "",
    checkedAt: undefined as number | undefined,
    ready: false,
    loading: false,
  });
  const projects = computed(() =>
    state.items
      .filter((p) => !p.archived)
      .map((p) => {
        const path =
          p.location ??
          state.choices.find((c) => key(c.id) === key(p.root))?.label ??
          "";
        const latest = state.tasks.find((task) => same(path, task.repo));
        return {
          ...p,
          path,
          branch: latest?.branch,
          updated: Math.max(p.added ?? 0, latest?.updated ?? 0),
        };
      })
      .reverse()
      .sort((a, b) => b.updated - a.updated),
  );
  const projectFor = (task: Task) =>
    projects.value.find((p) => same(p.path, task.repo));
  const projectName = (task: Task) =>
    projectFor(task)?.name ?? basename(task.repo);
  const tool = (task: Task) =>
    task.codex ? "Codex" : t("手动编辑", "Manual editing");
  const phase = (task: Task) =>
    state.busy === task.branch && task.codex ? "checking" : task.phase;
  const status = (task: Task) =>
    ({
      pending: t("待开始", "Pending"),
      checking: t("等待执行回执", "Waiting for confirmation"),
      running: t("进行中", "Running"),
      paused: t("已暂停", "Paused"),
      completed: t("已完成", "Completed"),
      interrupted: t("执行未确认", "Unconfirmed"),
    })[phase(task)];
  const labels = computed(() => [
    t("最近项目", "Recent projects"),
    t("最近会话", "Recent sessions"),
  ]);
  function prefer(first: number, compact: boolean) {
    state.storageError = false;
    // Density is independent of the temporary tab currently being viewed.
    if (first !== state.layout.first) state.tab = first;
    state.layout = { first, compact };
    try {
      localStorage.setItem(
        prefKey,
        JSON.stringify({ version: 1, first, compact }),
      );
    } catch {
      state.storageError = true;
    }
  }
  let loadId = 0;
  async function load() {
    const id = ++loadId;
    state.loading = true;
    try {
      const data = await projectIndex({ kind: "home" });
      if (
        !Array.isArray(data?.items) ||
        !Array.isArray(data?.choices) ||
        !Array.isArray(data?.tasks)
      )
        throw Error();
      if (id !== loadId) return;
      state.items = data.items;
      state.choices = data.choices;
      state.tasks = [...data.tasks].sort((a, b) => b.updated - a.updated);
      state.checkedAt = Date.now();
      state.ready = true;
      state.readError = "";
    } catch {
      if (id === loadId)
        state.readError = t(
          "本机项目或任务暂不可读。",
          "Local projects or tasks are unavailable.",
        );
    } finally {
      if (id === loadId) state.loading = false;
    }
  }
  function showTask(task: Task) {
    state.taskId = task.branch;
    state.panel = "task";
    state.error = "";
  }
  function project(id: number[]) {
    state.projectId = key(id);
    state.panel = "project";
  }
  function newTask(root?: number[]) {
    const d = state.draft;
    if (root && key(root) !== key(d.root)) {
      d.root = root;
      d.repo = "";
      d.parent = "";
      d.selection = 0;
      d.title = "";
    }
    state.panel = "newTask";
  }
  async function progress(task: Task, next?: Phase) {
    if (state.busy || document.hidden) return;
    const { branch, updated } = task;
    state.busy = branch;
    state.error = "";
    try {
      const request =
        task.codex && !next
          ? { kind: "execute", branch, updated }
          : {
              kind: "progress",
              branch,
              updated,
              phase: next ?? (task.phase === "running" ? "paused" : "running"),
            };
      await localTask(request);
    } catch (e) {
      state.error =
        typeof e === "string"
          ? displayMessage(e)
          : t(
              "操作未确认，请核对后重试。",
              "Action unconfirmed. Review before retrying.",
            );
    } finally {
      await load();
      state.busy = "";
    }
  }
  return {
    state,
    projects,
    projectName,
    projectFor,
    project,
    showTask,
    newTask,
    tool,
    phase,
    status,
    progress,
    labels,
    prefer,
    load,
  };
});
