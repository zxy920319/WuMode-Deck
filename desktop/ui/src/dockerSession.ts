import { ref, shallowRef } from "vue";
import { windowSession } from "./scanSession";
import { invoke } from "@tauri-apps/api/core";
export const kinds = { container: "容器", image: "镜像", volume: "卷" };
export type Row = {
  references?: string[] | null;
  kind: keyof typeof kinds;
  id: string;
  name: string;
  state: string;
  size: string;
  eligible: boolean;
  protected?: boolean;
};
export type Report = [number, { rows: Row[]; totals: string[][] }];
type Action =
  | { kind: "protect"; index: number; locked: boolean }
  | { kind: "remove"; index: number }
  | { kind: "prune_cache"; days?: number };
const status = {
  updated: "保护设置已更新。",
  removed: "已确认移除",
  cancelled: "已取消",
  pruned: "缓存清理命令已完成，卷清单未变。",
  unconfirmed: "资源、引用或快照可能已变化，执行结果未确认。请重新读取后核对。",
};
function createSession() {
  const view = shallowRef<Report>(),
    busy = ref(false),
    info = ref(""),
    page = ref(0);
  const readAt = ref(0);
  const stale = ref(false);
  const before = ref<string[][]>([]);
  let expiresAt = 0;
  let turn = 0,
    timer = 0;
  function reset() {
    ++turn;
    clearTimeout(timer);
    if (view.value || busy.value)
      void Promise.resolve(invoke("close_docker")).catch(() => {});
    view.value = undefined;
    readAt.value = 0;
    stale.value = false;
    info.value = "";
    before.value = [];
    page.value = 0;
  }
  function invalidate() {
    clearTimeout(timer);
    if (view.value) stale.value = true;
  }
  function publish(next: Report, keepPage = false) {
    view.value = next;
    if (!keepPage) page.value = 0;
    readAt.value = Date.now();
    expiresAt = readAt.value + 120000;
    stale.value = false;
    clearTimeout(timer);
    timer = window.setTimeout(invalidate, 120000);
  }
  function current() {
    if (Date.now() >= expiresAt) invalidate();
    return stale.value ? undefined : view.value;
  }
  let pending: Promise<Report | null> | undefined;
  function read(
    force = false,
    load: () => Promise<Report | null> = () =>
      invoke<Report | null>("read_docker"),
  ) {
    if (pending) return pending;
    if (busy.value) return Promise.resolve(null);
    if (!force && current()) return Promise.resolve(view.value!);
    const id = ++turn;
    busy.value = true;
    info.value = "";
    pending = load()
      .then((next) => {
        if (id !== turn) return null;
        if (next) {
          before.value = [];
          publish(next);
        } else
          info.value = view.value
            ? "已取消刷新，保留上次结果。"
            : "已取消读取。";
        return next;
      })
      .catch((e) => {
        if (id === turn)
          info.value = view.value
            ? "刷新失败，保留上次结果。"
            : "本机 Docker 不可用或版本未通过核验，其他功能仍可使用。";
        throw e;
      })
      .finally(() => {
        busy.value = false;
        pending = undefined;
      });
    return pending;
  }
  async function run(action?: Action) {
    if (!action) return read(true).catch(() => null);
    const previous = current();
    if (busy.value || !previous) return;
    const id = ++turn;
    const oldPage = page.value;
    const protecting = action.kind === "protect";
    info.value = "";
    busy.value = true;
    try {
      const result = await invoke<{
        status: keyof typeof status;
        before: string[][];
        report: Report | null;
      }>("docker_action", {
        generation: previous[0],
        action,
      });
      if (id !== turn) return;
      info.value = status[result.status];
      if (!result.report && result.status !== "cancelled") {
        stale.value = true;
        return;
      }
      if (result.status !== "cancelled" && result.report) {
        if (protecting) view.value = result.report;
        else publish(result.report, true);
        if (!protecting) before.value = result.before;
        const rows = result.report[1].rows;
        let target = oldPage;
        if (action.kind === "remove") {
          const old = previous[1].rows;
          info.value += " · " + old[action.index].name;
          const neighbor = old[action.index + 1] ?? old[action.index - 1];
          const at = rows.findIndex(
            (r) => r.kind === neighbor?.kind && r.id === neighbor.id,
          );
          if (at >= 0) target = Math.floor(at / 30);
        }
        page.value = Math.min(
          target,
          Math.max(0, Math.ceil(rows.length / 30) - 1),
        );
      }
    } catch {
      if (id === turn) {
        invalidate();
        info.value = status.unconfirmed;
      }
    } finally {
      busy.value = false;
    }
  }
  function hide() {
    if (document.hidden) invalidate();
  }
  function dispose() {
    ++turn;
    clearTimeout(timer);
    document.removeEventListener("visibilitychange", hide);
  }
  document.addEventListener("visibilitychange", hide);
  return {
    view,
    busy,
    info,
    page,
    stale,
    before,
    readAt,
    run,
    reset,
    read,
    current,
    invalidate,
    dispose,
  };
}

// Native Docker commands use one generation per main window. Keep that identity
// and its original deadline with the report, independent of mounted panels.
export const useDockerSession = windowSession(createSession, (s) =>
  s.dispose(),
);
