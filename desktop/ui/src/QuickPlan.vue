<script setup lang="ts">
import { tr, displayMessage, language } from "./messages";
import Feedback from "./Feedback.vue";
import DockerResource from "./DockerResource.vue";
import DockerScope from "./DockerScope.vue";
import { intersects } from "./cleanupPaths";
import {cacheError,cacheResult} from "./cacheFeedback";
import CleanupResult, {
  fileReceipt,
  type Outcome,
  type Receipt,
} from "./CleanupResult.vue";
const receipt = ref<Receipt>();
const needsLookup = ref(false);
import {
  computed,
  ref,
  watch,
  onBeforeUnmount,
  onMounted,
  reactive,
} from "vue";
import { invoke, Channel } from "@tauri-apps/api/core";
import { ChevronRight, ShieldCheck, CheckCircle, RefreshCw } from "@lucide/vue";
const props = defineProps<{
  recent: boolean;
  days: number;
  disabled: boolean;
  scanStatus?: string;
  scanId?: number;
  project?: { id: number; index: number; path: string };
  draft?: {
    wanted: string[];
    choices: Record<string, boolean>;
    tickets: Record<string, string>;
    expanded: Record<string, boolean>;
  };
}>();
const actionBlocked = computed(() => props.disabled || !!props.scanStatus);
const emit = defineEmits<{
  lock: [boolean];
  unfocus: [];
  finished: [];
  records: [];
  prepare: [];
}>();
type FileRow = {
  relative: string;
  entry: number;
  bytes: number;
  kind: string;
  created_seconds: number | null;
  idle_seconds: number | null;
};
type Cache = {
  files: number;
  bytes: number;
  tool_found: boolean;
  unavailable: boolean;
  skipped: number;
  truncated: boolean;
};
type Preview = {
  files: { number: number; rows: FileRow[] } | null;
  page?: {
    more: boolean;
    visited: number;
    skipped: [string, string, number | null][];
  } | null;
  caches: [string, Cache | null, boolean][];
};
import {useDockerSession,type Report as Docker} from "./dockerSession";
const sharedDocker=useDockerSession();
const eraseTrees = ref(false);
const targetSelection = ref<number[]>([]);
const targetIds = computed({
  get: () => wanted.value.includes("artifacts") ? targetSelection.value : [],
  set: (ids: number[]) => { targetSelection.value = ids; },
});
const inspected = ref<string[]>([]);
const inspectionNotes: Record<string, string> = {
  project_limit: "零散构建文件仅检查占用最大的 32 个项目。其他项目可用“指定项目或 Git 主仓库”单独检查。",
  target_unreadable: "部分项目的构建目录无法读取，未计入可清理容量。",
  root_unavailable: "部分项目或临时目录无法打开，已跳过。",
  directory_unreadable: "部分子目录无法读取，已跳过。",
  file_unreadable: "部分文件无法打开，已跳过。",
  root_limit: "单个目录已列出 120 个候选文件，其余文件未检查。",
  entry_limit: "已检查 30,000 个目录项，剩余位置未检查。",
  output_limit: "已列出 400 个候选文件，剩余位置未检查。",
  time_limit: "零散文件检查已达到 12 秒上限，剩余位置未检查。",
};
type Batch = {
  notes?: string[];
  targets?: {
    path: string;
    bytes: number;
    allocated?: number | null;
    partial: boolean;
    selectable: boolean;
    reason?: string;
  }[];
  docker?: Docker;
  revision: number;
  partial: boolean;
  outputs: (Omit<FileRow, "relative" | "entry"> & {
    path: string;
    root: string;
  })[];
  trees: {
    path: string;
    main: string;
    branch: string;
    bytes?: number | null;
    incomplete?: boolean;
    locked: boolean;
  }[];
};
const batch = ref<Batch>();
const allowUnmerged = ref(false);
const draft = reactive(
  props.draft ?? {
    wanted: ["files"],
    choices: {} as Record<string, boolean>,
    tickets: {} as Record<string, string>,
    expanded: {} as Record<string, boolean>,
  },
);
const groups = [
  {
    id: "files",
    name: "临时文件与日志",
    help: "当前用户 Temp 顶层 · 按时间筛选，默认隔离，可恢复",
  },
  {
    id: "artifacts",
    name: "项目构建产物",
    help: "按目录删除 target 构建产物，或按时间隔离零散文件",
  },
  {
    id: "custom",
    name: "自定义临时文件",
    help: "仅检查清理白名单目录顶层，常用扫描目录不会自动加入",
  },
  {
    id: "ai",
    name: "AI 临时文件与日志",
    help: "本机 AI 工具临时与缓存目录中的日志和临时文件 · 不含会话和配置",
  },
  {
    id: "build",
    name: "Docker 构建缓存",
    help: "仅清理超过所选天数未使用的构建缓存",
  },
  {
    id: "trees",
    name: "Git 工作树",
    help: "默认暂存整个本地副本，不释放空间；永久删除需单独选择",
  },
  {
    id: "tools",
    name: "开发工具缓存",
    help: "uv、pip、npm、pnpm · 清理后可能需要重新下载依赖",
  },
  {
    id: "images",
    name: "未引用的 Docker 镜像",
    help: "不限时间 · 跳过有引用、受保护或身份不明确的镜像",
  },
];
const tools: Record<string, string> = {
  uv: "清理未使用项",
  pip: "清空整个默认缓存",
  npm: "校验并回收",
  pnpm: "清理未引用项",
};
const wanted = computed({
    get: () => draft.wanted,
    set: (v: string[]) => (draft.wanted = v),
  }),
  pending = ref(false),
  review = ref(false),
  running = ref(false);
const report = ref<Preview>(),
  docker = ref<Docker>(),
  issues = ref<string[]>([]),
  results = ref<string[]>([]);
const filePage = ref(0),
  skipPage = ref(0);
const pageSize = 50;
const reasonNames: Record<string, string> = {
  busy: "正被占用",
  denied: "无访问权限",
  missing: "已移走或不存在",
  unreadable: "无法读取",
};
const skipped = computed(() => report.value?.page?.skipped ?? []);
const skippedSummary = computed(() => {
  const counts = new Map<string, number>();
  let bytes = 0,
    unknown = 0;
  for (const [, reason, n] of skipped.value) {
    counts.set(reason, (counts.get(reason) ?? 0) + 1);
    if (n == null) unknown++;
    else bytes += n;
  }
  return (
    [...counts]
      .map(([key, n]) => reasonNames[key] + " " + n + " 项")
      .join("、") +
    " · 已知大小 " +
    size(bytes) +
    (unknown ? "，另有 " + unknown + " 项大小未知" : "")
  );
});
const selected = ref<string[]>([]),
  permanent = ref(false),
  expired = ref(false);
const size = (n: number) =>
  n >= 1073741824
    ? (n / 1073741824).toFixed(2) + " GiB"
    : n >= 1048576
      ? (n / 1048576).toFixed(1) + " MiB"
      : n >= 1024
        ? (n / 1024).toFixed(1) + " KiB"
        : n + " B";
const matches = (f: Pick<FileRow, "idle_seconds" | "created_seconds">) =>
  !props.days ||
  (props.recent
    ? !props.days ||
      (f.created_seconds != null && f.created_seconds <= props.days * 86400)
    : f.idle_seconds != null && f.idle_seconds > props.days * 86400);
type Item = {
  key: string;
  label: string;
  note: string;
  bytes?: number;
  index?: number;
  low?: boolean;
  blocked?: boolean;
  tree?: boolean;
};
const sections = computed(() =>
  groups
    .filter(
      (g) =>
        wanted.value.includes(g.id) &&
        !(g.id === "build" && (props.recent || !props.days)),
    )
    .map((g) => {
      const items: Item[] = [];
      const rows = docker.value?.[1].rows ?? [];
      let empty = "没有符合条件的项目";
      if (g.id === "files") {
        if (!report.value?.files) empty = "未完成检查，未选入";
        for (const f of report.value?.files?.rows ?? [])
          if (matches(f))
            items.push({
              key: "f:" + f.relative,
              index: f.entry,
              label: f.relative,
              note:
                size(f.bytes) +
                (f.bytes === 0
                  ? " · 空文件，默认不选"
                  : f.bytes >= 64 * 1024 * 1024
                    ? " · 大文件"
                    : "") +
                (f.kind === "low" ? " · 低风险" : " · 请核对内容"),
              bytes: f.bytes,
              low: f.kind === "low",
            });
      } else if (g.id === "artifacts" || g.id === "ai" || g.id === "custom") {
        if (g.id === "custom")
          empty = "没有符合条件的文件，可在保护清单中添加白名单";
        if (!batch.value) empty = "尚未核对，请检查项目或指定仓库";
        batch.value?.outputs.forEach((f, index) => {
          if (f.kind === g.id && matches(f))
            items.push({
              index,
              key: "o:" + f.path,
              label: f.path,
              note: size(f.bytes) + " · 隔离后恢复根目录 " + f.root,
              bytes: f.bytes,
            });
        });
      } else if (g.id === "trees") {
        empty = "未发现附加工作树，可指定 Git 主仓库重新检查";
        batch.value?.trees.forEach((t, index) =>
          items.push({
            index,
            key: "w:" + t.path,
            label: t.path,
            bytes: t.bytes ?? 0,
            note:
              (t.bytes == null
                ? "未能核实位置"
                : size(t.bytes) + (t.incomplete ? "（部分统计）" : "")) +
              " · " +
              t.branch +
              " · " +
              (t.locked
                ? "Git 已锁定"
                : "永久删除包含本地改动，保留分支"),
            tree: true,
            blocked: t.locked || t.bytes === null,
          }),
        );
      } else if (g.id === "tools") {
        for (const [name, p, allowed] of report.value?.caches ?? []) {
          const reason = !p
            ? "无法核对"
            : p.unavailable
              ? "默认目录不可用"
              : !allowed
                ? "保护或排除规则限制"
                : !p.tool_found
                  ? "未找到工具"
                  : p.skipped || p.truncated
                    ? "仅部分可读"
                    : !p.files
                      ? "缓存为空"
                      : "";
          items.push({
            key: "t" + name,
            label: name + " · " + tools[name],
            note:
              (p && !p.unavailable
                ? "约 " + size(p.bytes) + " · " + p.files + " 个文件"
                : "") + (reason ? " · " + reason : ""),
            bytes: p?.bytes,
            blocked: !!reason,
          });
        }
      } else if (!docker.value) empty = "未读取 Docker，未选入";
      else if (g.id === "build") {
        const line = docker.value[1].totals.find((t) => t[0] === "Build Cache");
        if (line && Number(line[1]) > 0)
          items.push({
            key: "build:" + props.days,
            label: "超过 " + props.days + " 天未使用",
            note: "缓存总量 " + line[2] + " · 实际回收量由 Docker 决定",
          });
      } else {
        rows.forEach((r, index) => {
          if (
            r.kind === "image" &&
            r.eligible &&
            !r.protected &&
            rows.filter((x) => x.kind === "image" && x.id === r.id).length === 1
          )
            items.push({
              key: "i:" + r.id,
              index,
              label: r.name,
              note: r.size + " · " + r.id.slice(0, 19),
            });
        });
      }
      return {
        ...g,
        items,
        empty,
        hint:
          g.id === "build"
            ? items[0]?.label
            : g.id === "trees"
              ? "已统计占用 " +
                size(items.reduce((n, i) => n + (i.bytes ?? 0), 0))
              : g.id === "images"
                ? items.length + " 个无引用镜像"
                : (g.id === "tools" ? "缓存占用（非预计释放）" : "可隔离 ") +
                  size(
                    items
                      .filter((i) => !i.blocked)
                      .reduce((n, i) => n + (i.bytes ?? 0), 0),
                  ),
        available: items.filter((i) => !i.blocked),
      };
    }),
);
const selectedKeys = computed(() => new Set(selected.value));
const chosen = computed(() =>
  sections.value.flatMap((g) =>
    g.items.filter((i) => !i.blocked && selectedKeys.value.has(i.key)),
  ),
);
const targets = computed(() => batch.value?.targets ?? []);
const targetProjects = computed(() => {
  const projects = new Map<
    string,
    {
      path: string;
      bytes: number;
      items: { row: (typeof targets.value)[number]; id: number }[];
    }
  >();
  targets.value.forEach((row, id) => {
    if (!row.selectable) return;
    const path = row.path
      .replace(/^\\\\\?\\/, "")
      .replace(/\\target(?:\\.*| · 顶层文件)$/i, "");
    const project = projects.get(path) ?? {
      path,
      bytes: 0,
      items: [] as { row: typeof row; id: number }[],
    };
    project.bytes += row.bytes;
    project.items.push({ row, id });
    projects.set(path, project);
  });
  return [...projects.values()].sort((a, b) => b.bytes - a.bytes);
});
const excludedTargets = computed(() => targets.value.filter((row) => !row.selectable));
const targetExclusive = computed(() => {
  const valid = targets.value.filter(row=>row.selectable);
  if (!valid.length || valid.some(row=>row.allocated == null)) return null;
  return valid.reduce((n,row)=>n+(row.allocated ?? 0),0);
});
const targetSize = computed(() =>
  targetProjects.value.reduce((sum, project) => sum + project.bytes, 0),
);
const overlap = computed(() =>
  chosen.value.some(
    (i) =>
      i.key.startsWith("o:") &&
      targetIds.value.some((id) =>
        i.label
          .toLowerCase()
          .replace(/^\\\\\?\\/, "")
          .startsWith(
            targets.value[id].path.toLowerCase().replace(/^\\\\\?\\/, "") +
              "\\",
          ),
      ),
  ),
);
const countSelected = computed(
  () => chosen.value.length + targetIds.value.length,
);
const outputs = computed(() =>
  chosen.value.filter((i) => i.key.startsWith("o:")),
);
const trees = computed(() => chosen.value.filter((i) => i.tree));

const files = computed(() => chosen.value.filter((i) => i.key.startsWith("f")));
const canDelete = computed(
  () => files.value.length > 0,
);
const irreversible = computed(
  () =>
    permanent.value ||
    chosen.value.length >
      files.value.length + outputs.value.length + trees.value.length,
);
const amount = computed(() =>
  size(files.value.reduce((n, i) => n + (i.bytes ?? 0), 0)),
);
const resultDetails = ref<HTMLElement>();
const previewFailed = computed(() => !pending.value && !review.value && issues.value.length > 0);
const completed = ref(false);
const partial = ref(false);
const resultSummary = computed(() => {
  const r = receipt.value;
  if (r && (r.skipped || r.failed))
    return "跳过 " + r.skipped + " 项，失败或未确认 " + r.failed + " 项。请核对明细。";
  return completed.value ? undefined : "请先查看明细，确认已执行和未完成的项目。";
});
function showDetails() {
  const el = resultDetails.value;
  const log = el?.parentElement?.querySelector<HTMLDetailsElement>(".result-log");
  if (log) log.open = true;
  el?.focus({ preventScroll: true });
  el?.scrollIntoView?.({ block: "center" });
}
const step = ref("");
const progress = ref("");
let touchedFiles = false;
let epoch = 0,
  timer = 0;
function cancelRead() {
  if (!pending.value || running.value) return;
  clear();
  pending.value = false;
  emit("lock", false);
  issues.value = ["已取消预览，没有执行清理。"];
}
function clear() {
  if (pending.value) {
    void invoke("clear_installed").catch(() => {});
  }
  epoch++;
  clearTimeout(timer);
  clearTimeout(debounce);
  if (report.value?.files)
    void invoke("cleanup_discard", { number: report.value.files.number }).catch(
      () => {},
    );
  touchedFiles = false;
  filePage.value = skipPage.value = 0;
  report.value = undefined;
  docker.value = undefined;
  targetIds.value = [];
  inspected.value = [];
  batch.value = undefined;
  review.value = false;
  selected.value = [];
  expired.value = false;
  eraseTrees.value = false;
  allowUnmerged.value = false;
  permanent.value = false;
  issues.value = [];
}
defineExpose({
  invalidate() { if (review.value && !running.value) expired.value=true; },
  reset: () => {
    if (running.value) return;
    if (pending.value) cancelRead();
    else clear();
  },
  // Leaving the preview path should not discard a completed review or interrupt an active operation.
  cancelScheduledPreview: () => clearTimeout(debounce),
});
watch([sharedDocker.view,sharedDocker.stale],()=>{
  // Row indices only identify targets in the snapshot shown during selection.
  if(!running.value && docker.value && sharedDocker.current()?.[0]!==docker.value[0]) expired.value=true;
});
function hide() {
  if(document.hidden && review.value && !running.value){
    expired.value=true;
    return;
  }
  if (document.hidden && !running.value) {
    if (review.value && !pending.value) {
      // The visible selection survives minimization, the old execution
      // permission does not. Revalidate before asking for confirmation.
      expired.value = true;
      permanent.value = eraseTrees.value = allowUnmerged.value = false;
      return;
    }
    const interrupted = pending.value;
    const previous = issues.value;
    clear();
    issues.value = interrupted ? ["已取消预览。返回窗口后请重新检查。"] : previous;
    pending.value = false;
    emit("lock", false);
  }
}
document.addEventListener("visibilitychange", hide);
onBeforeUnmount(() => {
  document.removeEventListener("visibilitychange", hide);
  clear();
});
const whole = (id: string) => ["trees", "tools", "images"].includes(id);
function restoreSelection(complete = false) {
  eraseTrees.value = false;
  allowUnmerged.value = false;
  permanent.value = false;
  selected.value = sections.value.flatMap((g) =>
    g.items
      .filter(
        (i) =>
          !i.blocked &&
          (draft.choices[i.key] ??
            (g.id === "files" &&
              g.items.length <= pageSize &&
              (complete || !pending.value) &&
              !touchedFiles &&
              !!i.bytes)),
      )
      .slice(0, g.id === "files" ? undefined : g.id === "trees" ? 20 - targetIds.value.length : 20)
      .map((i) => i.key),
  );
}
function pick(items: Item[], on: boolean) {
  if (items[0]?.key.startsWith("f:")) touchedFiles = true;
  let count = 0;
  for (const i of items)
    if (!i.blocked) {
      const overlaps = (i.tree || i.key.startsWith("o:")) &&
        (targetIds.value.some(id => intersects(targets.value[id].path,i.label)) ||
         [...trees.value,...outputs.value].some(row=>row.key !== i.key && intersects(row.label,i.label)));
      draft.choices[i.key] = on && !overlaps &&
        (i.key.startsWith("f:") || count++ < 20 - (i.tree ? targetIds.value.length : 0));
    }
  restoreSelection();
}
function toggleItem(i: Item, on: boolean) {
  if (on && (i.tree || i.key.startsWith("o:"))) replaceOverlap(i.label);
  if (i.key.startsWith("f:") && !touchedFiles) {
    touchedFiles = true;
    for (const key of selected.value)
      if (key.startsWith("f:")) draft.choices[key] = true;
  }
  draft.choices[i.key] = on;
  eraseTrees.value = false;
  allowUnmerged.value = false;
  permanent.value = false;
  selected.value = on
    ? [...selected.value, i.key]
    : selected.value.filter((k) => k !== i.key);
}
const availableGroups = computed(() => groups.filter(g =>
  g.id !== "build" || (!props.recent && !!props.days)).map(g => g.id));
const allGroups = computed(() => availableGroups.value.every(id => wanted.value.includes(id)));
const needsPreview = computed(() => review.value && sections.value.some(g => !inspected.value.includes(g.id)));
function toggleGroups() {
  clearTimeout(debounce);
  wanted.value = allGroups.value ? [] : [...availableGroups.value];
  restoreSelection();
}
// A deliberate new selection takes precedence. Selecting a child never
// implicitly opts the user into deleting its entire parent.
function replaceOverlap(path:string) {
  targetIds.value=targetIds.value.filter(id=>!intersects(targets.value[id].path,path));
  for (const item of [...trees.value,...outputs.value]) {
    if (!intersects(item.label,path)) continue;
    draft.choices[item.key]=false;
    selected.value=selected.value.filter(key=>key!==item.key);
  }
}
function toggleTarget(id:number,on:boolean){
  if (on) {
    replaceOverlap(targets.value[id].path);
    targetIds.value=[...targetIds.value,id];
  } else targetIds.value=targetIds.value.filter(value=>value!==id);
}
const bulkTargets = computed(() => {
  const ids = [...targetIds.value];
  if (!wanted.value.includes("artifacts")) return [];
  for (const [id, row] of targets.value.entries()) {
    if (ids.length + trees.value.length >= 20) break;
    if (row.selectable && !ids.some(i => intersects(targets.value[i].path, row.path)) &&
      !trees.value.some(tree => intersects(tree.label, row.path)) &&
      !outputs.value.some(item => intersects(item.label, row.path))) ids.push(id);
  }
  return ids;
});
const bulkKeys = computed(() => {
  const dirs = bulkTargets.value.map(id => targets.value[id].path);
  const keys = new Set(selected.value);
  const pickedTrees = trees.value.map(t => t.label);
  for (const group of sections.value) {
    if (!inspected.value.includes(group.id)) continue;
    let count = group.available.filter(i => keys.has(i.key)).length;
    for (const item of group.available) {
      if (keys.has(item.key)) continue;
      if (group.id !== "files" && count >= 20) break;
      if (item.tree) {
        if (count + dirs.length >= 20) break;
        if ([...dirs,...pickedTrees].some(path => intersects(path,item.label)) ||
            sections.value.some(g => g.items.some(i => i.key.startsWith("o:") && keys.has(i.key) && intersects(i.label,item.label)))) continue;
        pickedTrees.push(item.label);
      }
      if (item.key.startsWith("o:") && [...dirs,...pickedTrees].some(p => intersects(p,item.label))) continue;
      keys.add(item.key);
      count++;
    }
  }
  return keys;
});
const bulkCount = computed(() => bulkKeys.value.size + bulkTargets.value.length);
function selectBatch(on: boolean) {
  const keys = bulkKeys.value;
  targetIds.value = on ? [...bulkTargets.value] : [];
  touchedFiles = true;
  for (const group of sections.value)
    for (const item of group.available) draft.choices[item.key] = on && keys.has(item.key);
  restoreSelection();
}
watch(
  () => [props.recent, props.days],
  () => {
    if (running.value) return;
    filePage.value = 0;
    for (const key in draft.choices)
      if (!key.startsWith("f:") && !key.startsWith("o:"))
        delete draft.choices[key];
    restoreSelection();
  },
);
let debounce = 0;
function schedule() {
  clearTimeout(debounce);
  if (!wanted.value.length) {
    clear();
    return;
  }
  if (props.scanStatus) return;
  debounce = window.setTimeout(() => void preview(), 250);
}
onBeforeUnmount(() => clearTimeout(debounce));
onMounted(() => {
  if (props.draft && wanted.value.every((k) => k === "files" || k === "tools"))
    schedule();
});
function changeGroup(id: string, on: boolean) {
  wanted.value = on
    ? [...wanted.value, id]
    : wanted.value.filter((k) => k !== id);
  clearTimeout(debounce);
  if (review.value) {
    if (id === "artifacts" && on)
      targetSelection.value = targetSelection.value.slice(0, Math.max(0, 20 - trees.value.length));
    restoreSelection();
  }
}
function inspectBuilds() {
  clearTimeout(debounce);
  wanted.value = ["artifacts"];
  restoreSelection();
  if (!review.value || expired.value || !inspected.value.includes("artifacts")) void preview();
}
async function preview(pickRepo = false) {
  clearTimeout(debounce);
  if (pickRepo) emit("unfocus");
  if (
    pickRepo &&
    !wanted.value.includes("artifacts") &&
    !wanted.value.includes("trees")
  )
    wanted.value = [...wanted.value, "artifacts", "trees"];
  if (pending.value || running.value || actionBlocked.value || !wanted.value.length)
    return;
  const previousTargets = new Map(
    (pickRepo ? [] : targetIds.value).map((id) => {
      const row = targets.value[id];
      return [row.path, row.bytes] as const;
    }),
  );
  clear();
  results.value = [];
  receipt.value = undefined;
  needsLookup.value = false;
  emit("prepare");
  emit("lock", true);
  pending.value = true;
  const n = epoch,
    has = (key: string) => wanted.value.includes(key);
  try {
    if (has("files") || has("tools")) {
      try {
        step.value = "正在检查本机文件和缓存…";
        const p = await invoke<Preview | null>("quick_inventory", {
          files: has("files"),
          tools: has("tools"),
        });
        if (n !== epoch) {
          if (p?.files)
            void invoke("cleanup_discard", { number: p.files.number });
          return;
        }
        if (!p) {
          issues.value.push("已取消本机检查。");
          return;
        }
        report.value = p;
        if (has("files") && p.files) inspected.value.push("files");
        if (has("tools")) inspected.value.push("tools");
        if (has("files") && !p.files)
          issues.value.push("无法读取当前用户的 Temp 目录，未检查临时文件。");
        while (report.value?.page?.more && p.files) {
          review.value = true;
          if (!touchedFiles) restoreSelection();
          step.value =
            "已检查 " +
            report.value.page.visited.toLocaleString(language()) +
            " 个目录项";
          const number = p.files.number;
          const next = await invoke<Preview>("quick_inventory", {
            files: true,
            tools: false,
            resume: number,
          });
          if (n !== epoch) {
            void invoke("cleanup_discard", { number }).catch(() => {});
            return;
          }
          if (
            !next?.page ||
            next.files?.number !== number ||
            !report.value?.files
          )
            throw Error("expired");
          report.value.files.rows.push(...next.files.rows);
          report.value.page.skipped.push(...next.page.skipped);
          report.value.page.visited = next.page.visited;
          report.value.page.more = next.page.more;
        }
      } catch {
        if (n !== epoch) return;
        if (report.value?.page?.more) {
          cancelRead();
          issues.value = [];
          issues.value.push("临时文件检查中断，请重新检查。");
          return;
        }
        issues.value.push("本机检查未完成，请确认没有其他扫描正在运行。");
      }
    }
    const sources =
      has("artifacts") || has("ai") || has("custom") || has("trees");
    const includeDocker = !!(
      has("images") ||
      (has("build") && !props.recent && props.days)
    );
    const withSources=includeDocker && !sharedDocker.busy.value && !sharedDocker.current();
    if (sources) {
      step.value = "正在检查项目与 AI 遗留文件…";
      try {
        const fetchSources = () => invoke<Batch | null>("quick_sources", {
          id: props.project?.id ?? props.scanId ?? null,
          position: pickRepo ? null : (props.project?.index ?? null),
          projects: has("artifacts"),
          agents: has("ai"),
          custom: has("custom"),
          trees: has("trees"),
          pick: pickRepo,
          docker: withSources,
        });
        const request=fetchSources();
        if(withSources) await sharedDocker.read(false,async()=> (await request)?.docker??null);
        const data=await request;
        if (n !== epoch) return;
        if (data) {
          batch.value = data;
          inspected.value.push(...["artifacts", "ai", "custom", "trees"].filter(has));
          if (withSources) {
            docker.value = data.docker;
            if (!docker.value)
              issues.value.push(
                "Docker 未读取，请检查 Docker Desktop 是否已启动。",
              );
          }
          if (data.notes?.length)
            issues.value.push(...data.notes.map((key) => inspectionNotes[key] ?? "部分位置未完成检查。"));
          else if (data.partial) issues.value.push("部分位置未完成检查。");
        } else issues.value.push("已取消项目与 AI 检查。");
      } catch {
        if (n !== epoch) return;
        issues.value.push("未能核对项目，请指定主仓库重试。");
      }
    }
    if (includeDocker && (!sources || !withSources)) {
      try {
        step.value = "正在核对本机 Docker 资源…";
        const d = await sharedDocker.read();
        if (n !== epoch) return;
        if (d) docker.value = d;
        else issues.value.push("未读取 Docker。");
      } catch {
        if (n !== epoch) return;
        issues.value.push(
          "无法读取 Docker，请检查 Docker Desktop 是否已启动。",
        );
      }
    }
    if (!report.value && !docker.value && !batch.value) return;
    if (docker.value) {
      inspected.value.push("images","build");
      if(sharedDocker.current()?.[0]!==docker.value[0]) expired.value=true;
    }
    review.value = true;
    restoreSelection(true);
    if (previousTargets.size) {
      // Indices belong to one preview only. Recheck eligibility before restoring a choice.
      targetIds.value = targets.value.flatMap((row, id) =>
        row.selectable && previousTargets.get(row.path) === row.bytes ? [id] : [],
      ).slice(0, Math.max(0, 20 - trees.value.length));
      if (targetIds.value.length !== previousTargets.size)
        issues.value.push("部分已选目录发生变化，已取消勾选，请核对。");
    }
    timer = window.setTimeout(
      () => (expired.value = true),
      docker.value ? Math.max(0,sharedDocker.readAt.value+120000-Date.now()) : 270000,
    );
  } finally {
    if (n === epoch) {
      pending.value = false;
      emit("lock", false);
    }
  }
}
const onlyBuilds = computed(() => targetIds.value.length > 0 && !chosen.value.length);
const actionLabel = computed(() => {
  if (running.value) return displayMessage(progress.value) || tr("处理中…");
  if (onlyBuilds.value) return expired.value ? tr("重新核对并确认永久删除…") : tr("永久删除构建目录…");
  if (eraseTrees.value && trees.value.length === chosen.value.length && !trees.value.some(t => draft.tickets[t.key]?.trim()))
    return tr("永久删除所选…");
  if (permanent.value && files.value.length === countSelected.value) return tr("永久删除所选…");
  return tr("继续确认");
});
async function confirmSelection() {
  if (!expired.value) return execute();
  const previous = onlyBuilds.value
    ? new Map(targetIds.value.map(id => [targets.value[id].path, targets.value[id].bytes] as const))
    : null;
  await preview();
  // Only continue to the native confirmation for exactly the same build selection.
  // Limits on unrelated loose files do not invalidate fully checked folders.
  if (previous && onlyBuilds.value && targetIds.value.length === previous.size &&
      targetIds.value.every(id => {
        const row = targets.value[id];
        return row.selectable && !row.partial && previous.get(row.path) === row.bytes;
      }))
    await execute();
}
async function execute() {
  if (
    !review.value ||
    pending.value ||
    overlap.value ||
    !countSelected.value ||
    expired.value ||
    running.value ||
    actionBlocked.value ||
    (permanent.value && !canDelete.value)
  )
    return;
  clearTimeout(debounce);
  const n = epoch;
  running.value = true;
  completed.value = false;
  emit("lock", true);
  results.value = [];
  receipt.value = undefined;
  partial.value=false;
  const log = (s: string) => {
    if (n === epoch) results.value.push(s);
  };
  clearTimeout(timer);
  const live = () => n === epoch && !document.hidden && !expired.value;
  progress.value = "";
  try {
    const channel =
      files.value.length > pageSize
        ? new Channel<[number, number]>()
        : undefined;
    if (channel)
      channel.onmessage = ([done, total]) => {
        if (n === epoch)
          progress.value =
            done === total ? "" : "正在处理临时文件 " + done + " / " + total;
      };
    const local = trees.value.filter((t) => !draft.tickets[t.key]?.trim());
    const combined =
      permanent.value && (local.length > 0 || targetIds.value.length > 0);
    if (!combined && files.value.length && live()) {
      const entries = files.value.map((i) => i.index);
      const outcome = await invoke<Outcome<number> | null>("cleanup_hold", {
        number: report.value!.files!.number,
        entries,
        ...(channel ? { progress: channel } : {}),
        ...(permanent.value ? { permanent: true } : {}),
      }).catch((e)=> {
        if (e!=="busy") needsLookup.value = true;
        log(e==="busy"?"临时文件未处理，另一个任务正在运行。":"临时文件未收到执行结果，请查看清理记录。");
        return undefined;
      });
      if(outcome===undefined){partial.value=true;}
      else if (!outcome) {
        log("临时文件操作已取消。");
        return;
      } else {
      const blocked = outcome.items;
      if (permanent.value) receipt.value = fileReceipt(entries.length, outcome);
      else
        log(
          "已隔离" +
            " " +
            (entries.length - blocked.length) +
            " 项 · 未确认 " +
            blocked.length +
            " 项",
        );
      if (blocked.length) {
        const failed = new Set(blocked);
        for (const file of files.value)
          if (failed.has(file.index!)) log(file.label+" · "+(outcome.reasons?.[file.index!]??"未完成，请查看清理记录"));
        partial.value=true;
      }
      }
    }
    if (outputs.value.length && live() && batch.value) {
      const failed = await invoke<number[] | null>("quick_outputs", {
        revision: batch.value.revision,
        indices: outputs.value.map((i) => i.index),
      }).catch(()=>outputs.value.map(i=>i.index!));
      if (!failed) {
        log("已取消文件隔离");
        return;
      }
      log(
        "所选文件 · 已隔离 " + (outputs.value.length - failed.length) + " 项",
      );
      if (failed.length) {
        for (const i of outputs.value)
          if (failed.includes(i.index!))
            log("未隔离，文件已变化、受保护或被占用 · " + i.label);
        partial.value=true;
      }
    }

    if ((local.length || targetIds.value.length) && batch.value && live()) {
      const outcome = await invoke<Outcome<boolean> | null>(
        "quick_local_trees",
        {
          revision: batch.value.revision,
          indices: local.map((t) => t.index),
          allowUnmerged: allowUnmerged.value,
          ...(combined
            ? {
                ...(channel ? { progress: channel } : {}),
                lowFiles: [
                  report.value!.files!.number,
                  files.value.map((i) => i.index),
                ],
              }
            : {}),
          ...(eraseTrees.value ? { permanent: true } : {}),
          ...(targetIds.value.length ? { targets: targetIds.value } : {}),
        },
      ).catch(()=>undefined);
      if(outcome===undefined){
        partial.value=true;
        needsLookup.value = true;
        log("所选目录未收到执行结果，请查看清理记录。");
      }else if (!outcome) {
        log("已取消目录操作");
        return;
      }else{
      const done = outcome.items;
      const end = local.length + targetIds.value.length;
      if (eraseTrees.value || targetIds.value.length || combined) {
        receipt.value = {
          files: done.slice(end).filter(Boolean).length,
          folders: done
            .slice(eraseTrees.value ? 0 : local.length, end)
            .filter(Boolean).length,
          skipped: outcome.skipped,
          failed: done.filter((v) => !v).length - outcome.skipped,
          delta: outcome.free_delta,
        };
      }
      local.forEach((t, i) =>
        log(
          t.label +
            (done[i]
              ? eraseTrees.value
                ? " · 已永久删除，分支已保留"
                : " · 已暂存"
              : " · " + (outcome.reasons?.[i] || "未处理，任务已暂停")),
        ),
      );
      targetIds.value.forEach((id, i) =>
        log(
          targets.value[id].path +
            (done[local.length + i]
              ? " · 已永久删除"
              : " · " + (outcome.reasons?.[local.length+i] || "未处理，任务已暂停")),
        ),
      );
      if (combined)
        files.value.forEach((f, i) =>
          log(
            f.label +
              (done[local.length + targetIds.value.length + i]
                ? " · 已永久删除"
                : " · "+(outcome.reasons?.[end+i]??"未完成，请查看清理记录")),
          ),
        );
      if (
        done.length !==
          local.length +
            targetIds.value.length +
            (combined ? files.value.length : 0)
      ) throw new Error("missing results");
      if(done.some(v=>!v)) partial.value=true;
      }
    }
    for (const t of trees.value.filter((t) => draft.tickets[t.key]?.trim())) {
      if (!live() || !batch.value) return;
      const result = await invoke<number[] | null>("quick_tree", {
        revision: batch.value.revision,
        index: t.index,
        ticket: draft.tickets[t.key]?.trim() ?? "",
      }).catch(() => undefined);
      if (!result) {
        log(
          t.label +
            (result === null
              ? " · 已取消"
              : " · 未确认，请在工作树与依赖中核对交付、占用和修改状态"),
        );
        if(result===null) return;
        partial.value=true;
        continue;
      }
      log(
        t.label + " · 已暂存 " + result[0] + " 个文件，可在工作树与依赖中恢复",
      );
    }
    if (docker.value && live()) {
      const images = chosen.value.filter((i) => i.key.startsWith("i")),
        build = selected.value.includes("build:" + props.days);
      const labels = [
        ...(build ? ["构建缓存"] : []),
        ...images.map((i) => i.label),
      ];
      if (labels.length) {
        const done = await invoke<string[]>("quick_docker", {
          generation: docker.value[0],
          images: images.map((i) => i.index),
          days: build ? props.days : null,
        }).catch(()=>labels.map(()=>"unconfirmed"));
        if(done[0]!=="cancelled" && sharedDocker.view.value?.[0]===docker.value[0]) sharedDocker.invalidate();
        for (const [i, label] of labels.entries()) {
          const ok = done[i] === (build && i === 0 ? "pruned" : "removed");
          log(
            label +
              " · " +
              (ok ? "已处理" : done[i] === "cancelled" ? "已取消" : done[i]==="expired" ? "清单过期，请重新读取" : "未收到结果，请重新读取 Docker 资源"),
          );
          if (done[i] === "cancelled") return;
          if (!ok) partial.value=true;
        }
      }
    }
    const kinds = chosen.value.filter(i => i.key.startsWith("t")).map(i=>i.key.slice(1));
    if(kinds.length && live()){
      type CacheReceipt = NonNullable<Parameters<typeof cacheResult>[0]>;
      type CacheOutcome = {Ok:CacheReceipt}|{Err:string};
      const runCaches=async ():Promise<CacheOutcome[]|null>=>{
        if(kinds.length>1) return invoke("cache_apply_batch",{kinds});
        const receipt=await invoke<CacheReceipt|null>("cache_apply",{kind:kinds[0]});
        return receipt?[{Ok:receipt}]:null;
      };
      const outcomes=await runCaches().catch(e=>kinds.map(()=>({Err:String(e)})));
      if(!outcomes){log("已取消，未运行缓存命令。");return;}
      kinds.forEach((kind,i)=>{
        const item=outcomes[i];
        if(!item||"Err" in item){
          log(kind+" · "+cacheError(item?.Err));
          partial.value=true;
        }else{
          log(kind+" · "+cacheResult(item.Ok));
          if(item.Ok.code!==0||item.Ok.after==null) partial.value=true;
        }
      });
    }
    if (live()) {
      if(partial.value){log("处理结束，部分项目未完成。");return;}
      completed.value = true;
      log(
        receipt.value
          ? "已处理选中内容。"
          : "已处理选中内容。隔离文件可在清理记录中恢复。",
      );
    }
  } catch {
    needsLookup.value = true;
    log("未收到完整结果，已完成的操作不会撤销。请查看清理记录。");
  } finally {
    progress.value = "";
    if (n === epoch) {
      if (!completed.value && !partial.value)
        log("已停止，后续操作未继续。");
      for (const i of chosen.value) draft.choices[i.key] = false;
      clear();
      running.value = false;
      emit("lock", false);
      emit("finished");
    }
  }
}
</script>
<template>
  <div class="plan">
    <p v-if="project" style="overflow-wrap: anywhere">{{ tr(' 项目范围 · ') }}{{ project.path
      }}<button
        :disabled="running || pending"
        class="inv-link"
        @click="
          clear();
          emit('unfocus');
        "
      >{{ tr(' 返回扫描范围 ') }}</button>
    </p>
    <div class="summary category-toggle">
      <b>{{ tr('清理类别') }}</b>
      <button class="inv-link" data-build-only :disabled="running || pending || disabled || !!scanStatus"
        @click="inspectBuilds">{{ tr('只检查构建目录') }}</button>
      <button class="inv-link" data-all-groups :disabled="running || pending || disabled" @click="toggleGroups">
        {{ allGroups ? tr('取消全选类别') : tr('全选类别') }}
      </button>
    </div>
    <p v-if="review" class="lead">
      <ShieldCheck />{{ tr('清理预览 · 查看明细可逐项选择。容器和卷不会被移除。') }}<span
        v-if="docker"
        >{{ tr('受保护容器 {0} 个', docker[1].rows.filter((r) => r.kind === "container" && r.protected)
            .length) }}</span
      >
    </p>
    <DockerScope v-if="docker" :report="docker" page="plan" :source="tr('清理 · 核对清单')" :days="recent || !days || !wanted.includes('build') ? null : days" :stale="expired"/>
    <template v-for="group in groups" :key="group.id">
      <p v-if="group.id === 'files'" class="separate">{{ tr('临时文件与构建缓存') }}</p>
      <p v-if="group.id === 'trees'" class="separate">{{ tr('整项处理 · 请核对项目副本和下载成本') }}</p>
      <div
        class="part"
        :class="{ muted: group.id === 'build' && (recent || !days) }"
      >
        <label>
          <input
            type="checkbox"
            :data-want="group.id"
            :disabled="
              running ||
              pending ||
              disabled ||
              (group.id === 'build' && (recent || !days))
            "
            :checked="
              wanted.includes(group.id) &&
              !(group.id === 'build' && (recent || !days))
            "
            @change="
              changeGroup(group.id, ($event.target as HTMLInputElement).checked)
            "
          />
          <span
            ><b>{{ displayMessage(group.name) }}</b
            ><small>{{ group.id === "build" && (recent || !days) ? tr('请在长期未用中选择具体天数') : displayMessage(group.help) }}</small></span
          >
        </label>
        <small v-if="review && !pending && wanted.includes(group.id) && !inspected.includes(group.id)" class="not-checked">
          {{ tr('此类别尚未检查，点“更新预览”后可选。') }}
        </small>
        <template v-if="review && inspected.includes(group.id)">
          <div
            v-for="g in sections.filter((v) => v.id === group.id)"
            :key="g.id"
            class="choices"
          >
            <small v-if="g.id === 'trees' || (g.id === 'artifacts' && targets.length)">{{ tr('工作树和构建目录合计每批最多 20 项。') }}</small>
            <template v-if="g.id === 'files' && report?.page">
              <div class="temp-info" role="status">
                {{ tr('{0} {1} 个目录项 · 符合时间范围 {2} 个文件，共 {3}', report.page.more ? tr('正在检查') : tr('已检查'), report.page.visited.toLocaleString(language()), g.items.length, size(g.items.reduce((sum, i) => sum + (i.bytes ?? 0), 0))) }}
              </div>
              <details v-if="skipped.length">
                <summary>
                  <ChevronRight />{{ tr('跳过 ') }}{{ skipped.length }}{{ tr(' 项（全部时间） · ') }}{{ displayMessage(skippedSummary) }}
                </summary>
                <div class="pager" v-if="skipped.length > pageSize">
                  <button
                    class="inv-link"
                    :disabled="!skipPage"
                    @click="skipPage--"
                  >{{ tr(' 上一页 ') }}</button>
                  {{ skipPage + 1 }} /
                  {{ Math.ceil(skipped.length / pageSize) }}
                  <button
                    class="inv-link"
                    :disabled="(skipPage + 1) * pageSize >= skipped.length"
                    @click="skipPage++"
                  >{{ tr(' 下一页 ') }}</button>
                </div>
                <div class="scroll" :key="skipPage">
                  <div
                    class="temp-info"
                    v-for="([name, reason, n], idx) in skipped.slice(
                      skipPage * pageSize,
                      (skipPage + 1) * pageSize,
                    )"
                    :key="idx"
                  >
                    {{ name }} · {{ displayMessage(reasonNames[reason]) }} ·
                    {{ n == null ? tr('大小未知') : size(n) }}
                  </div>
                </div>
              </details>
            </template>
            <template v-if="g.id === 'artifacts' && targets.length">
              <div class="summary">
                <strong
                  >{{ tr('可清理构建目录 {0} 个 · {1}', targets.length - excludedTargets.length, size(targetSize)) }}</strong
                ><span v-if="targetExclusive != null">{{ tr('独占空间 {0}，共享文件未计入', size(targetExclusive)) }}</span>
                <span>{{ tr('整目录永久删除 · 不限时间') }}</span>
                <button v-if="targetProjects.length" class="inv-link" data-all-targets
                  :disabled="running || pending || !bulkTargets.length"
                  @click="targetIds = targetIds.length === bulkTargets.length ? [] : [...bulkTargets]">
                  {{ targetIds.length === bulkTargets.length ? tr('取消选择构建目录') : tr('本批选中 {0} 个目录', bulkTargets.length) }}
                </button>
              </div>
              <div v-if="targetProjects.length" class="scroll">
                <details
                  v-for="(project, pos) in targetProjects"
                  :key="project.path"
                  :open="pos === 0"
                >
                  <summary style="padding: 12px 16px; overflow-wrap: anywhere">
                    {{ size(project.bytes) }} · {{ project.path }}\target
                  </summary>
                  <label v-for="{ row, id } in project.items" :key="row.path">
                    <input
                      type="checkbox"
                      :checked="targetIds.includes(id)"
                      @change="toggleTarget(id, ($event.target as HTMLInputElement).checked)"
                      :value="id"
                      :data-target="id"
                      :disabled="
                        running ||
                        !row.selectable ||
                        (!targetIds.includes(id) &&
                          targetIds.length + trees.length >= 20)
                      "
                    />
                    <span style="overflow-wrap: anywhere"
                      >{{ row.allocated == null ? size(row.bytes) : tr('目录大小 {0} · 独占 {1}',size(row.bytes),size(row.allocated)) }} ·
                      {{ row.path.replace(/^\\\\\?\\/, "")
                      }}</span>
                  </label>
                </details>
              </div>
              <details v-if="excludedTargets.length" data-excluded-targets>
                <summary>{{ tr('仅统计，不参与清理（{0}）', excludedTargets.length) }}</summary>
                <div class="scroll">
                  <p v-for="row in excludedTargets" :key="row.path" style="overflow-wrap: anywhere">
                    {{ row.path.replace(/^\\\\\?\\/, "") }}
                    <small>{{ size(row.bytes) }}{{ row.partial ? tr('（部分统计）') : '' }} ·
                      {{ row.reason ? displayMessage(row.reason) : tr('未识别为独立构建目录') }}</small>
                  </p>
                </div>
              </details>
              <small>{{ tr('以下是按时间筛选的零散文件，可能已计入目录占用。') }}</small>
            </template>
            <small
              v-if="
                !g.items.length && !(g.id === 'files' && report?.page?.more)
              "
              >{{ g.id === "artifacts" && targets.length ? tr('没有符合时间条件的零散文件') : g.empty }}</small
            >
            <template v-else>
              <div class="summary">
                <span
                  >{{ tr('{0} / {1} 项 · {2}', g.items.filter((i) => selectedKeys.has(i.key)).length, g.items.length, g.id === "files" && g.items.every((i) => i.bytes === 0) ? tr('均为空文件，默认不选') : displayMessage(g.hint)) }}</span
                >
                <button
                  class="inv-link"
                  v-if="g.id === 'files'"
                  data-all-files
                  :disabled="running || pending || !g.available.length"
                  @click="
                    pick(
                      g.available,
                      !g.available.every((i) => selectedKeys.has(i.key)),
                    )
                  "
                >
                  {{ g.available.every((i) => selectedKeys.has(i.key)) ? tr('取消全选') : tr('全选 {0} 项{1}', g.available.length, (g.available.length > pageSize ? tr('（跨页）') : "")) }}
                </button>
                <button
                  v-else
                  class="inv-link"
                  :disabled="running || !g.available.length"
                  @click="
                    pick(g.items, !g.items.some((i) => selectedKeys.has(i.key)))
                  "
                >
                  {{ g.items.some((i) => selectedKeys.has(i.key)) ? tr('取消本类') : g.items.length > 20 ? tr('选择前 20 项') : tr('选择本类') }}
                </button>
              </div>
              <details
                :open="
                  draft.expanded[g.id] ?? (whole(g.id) || g.id !== 'files')
                "
                @toggle="
                  draft.expanded[g.id] = (
                    $event.target as HTMLDetailsElement
                  ).open
                "
              >
                <summary>
                  <ChevronRight />{{ tr('查看明细') }}{{ g.id === "files" ? g.items.length > pageSize ? tr(' · 每页 50 项') : "" : g.items.length > 20 ? tr(' · 每次清理最多 20 项') : "" }}
                </summary>
                <div
                  class="pager"
                  v-if="g.id === 'files' && g.items.length > pageSize"
                >
                  <button
                    class="inv-link"
                    :disabled="!filePage"
                    @click="filePage--"
                  >{{ tr(' 上一页 ') }}</button>
                  {{ filePage + 1 }} /
                  {{ Math.ceil(g.items.length / pageSize) }}
                  <button
                    class="inv-link"
                    data-next-files
                    :disabled="(filePage + 1) * pageSize >= g.items.length"
                    @click="filePage++"
                  >{{ tr(' 下一页 ') }}</button>
                </div>
                <div class="scroll" :key="g.id === 'files' ? filePage : g.id">
                  <div
                    v-for="i in g.id === 'files'
                      ? g.items.slice(
                          filePage * pageSize,
                          (filePage + 1) * pageSize,
                        )
                      : g.items"
                    :key="i.key"
                  >
                    <label
                      ><input
                        type="checkbox"
                        :checked="selectedKeys.has(i.key)"
                        :data-item="i.key"
                        :disabled="
                          running ||
                          i.blocked ||
                          (g.id !== 'files' &&
                            !selectedKeys.has(i.key) &&
                            g.items.filter((x) => selectedKeys.has(x.key))
                              .length +
                              (i.tree ? targetIds.length : 0) >=
                              20)
                        "
                        @change="
                          toggleItem(
                            i,
                            ($event.target as HTMLInputElement).checked,
                          )
                        "
                      />
                      <span
                        >{{ i.label }}<small>{{ displayMessage(i.note) }}</small>
                        <small>{{ i.tree ? (eraseTrees && !draft.tickets[i.key]?.trim() ? tr('永久删除目录，保留分支') : tr('暂存可恢复，释放 0 字节')) :
                          g.id === 'files' && permanent ? tr('永久删除清单文件') :
                          ['files','artifacts','ai','custom'].includes(g.id) ? tr('隔离可恢复，释放 0 字节') :
                          g.id === 'images' ? tr('永久移除镜像，不进隔离区') : tr('只清理缓存，不可撤销') }}</small></span
                      ></label
                    >
                    <DockerResource v-if="docker && (g.id === 'images' || g.id === 'build')"
                      :report="docker" :index="i.index" :days="recent || !days ? 30 : days"
                      :source="tr('清理 · 核对清单')" :stale="expired" />
                    <input
                      v-if="i.tree && selectedKeys.has(i.key)"
                      class="ticket"
                      :disabled="running"
                      v-model="draft.tickets[i.key]"
                      :placeholder="tr('仅受托工作树填写工单号')"
                      :aria-label="tr('工作树工单号')"
                      maxlength="60"
                    />
                  </div>
                </div>
              </details>
            </template>
          </div>
        </template></div
    ></template>
    <div class="extras">
      <button
        class="inv-link"
        :disabled="pending || running || actionBlocked"
        @click="preview(true)"
      >{{ tr(' 指定项目或 Git 主仓库… ') }}</button>

    </div>
    <label v-if="trees.some((t) => !draft.tickets[t.key]?.trim())" class="hard"
      ><input
        type="checkbox"
        v-model="eraseTrees"
        :disabled="running"
        data-erase-trees
      />{{ tr('永久删除所选本地工作树，保留分支（不勾选则暂存，不释放空间）') }}</label
    >
    <label v-if="!eraseTrees && trees.some((t) => !draft.tickets[t.key]?.trim())" class="hard"
      ><input
        type="checkbox"
        v-model="allowUnmerged"
        :disabled="running"
      />{{ tr('暂存时包括未合入 main 的干净工作树') }}</label
    >
    <label v-if="canDelete" class="hard"
      ><input
        type="checkbox"
        v-model="permanent"
        :disabled="running"
      />{{ files.every(i=>i.low) ? tr('永久清除所选低风险临时文件，无法恢复') : tr('永久清除所选临时文件，无法恢复') }}</label
    >
    <div v-if="!pending && (issues.length > 1 || results.length)" ref="resultDetails" tabindex="-1">
      <p v-for="s in issues" :key="s">{{ displayMessage(s) }}</p>
      <b v-if="results.length">{{ tr('处理结果') }}</b>
    </div>
    <CleanupResult v-if="receipt" :value="receipt" />
    <component
      :is="receipt && !running ? 'details' : 'div'"
      :class="{ 'result-log': receipt && !running }"
      v-if="results.length"
    >
      <summary v-if="receipt && !running">{{ tr('查看操作明细') }}</summary>
      <p v-for="(s, i) in results" :key="i">
        <CheckCircle v-if="s.startsWith('已处理选中')" />{{ displayMessage(s) }}
      </p>
    </component>
    <p v-if="overlap" class="hard">{{ tr(' 已选整个目录，请取消其中重复勾选的零散文件。 ') }}</p>
    <div class="actions">
      <div v-if="scanStatus && !running && !pending" class="scan-status" data-scan-status>
        <b>{{ scanStatus }}</b>
        <small role="status">{{ tr('可以先选清理类别，文件盘点结束后再预览或执行清理。') }}</small>
      </div>
      <Feedback v-if="!pending && !running && results.length" class="plan-result"
        :tone="completed ? 'success' : 'warning'"
        :title="needsLookup ? (language()==='en-US' ? 'Result unconfirmed. Check the original record before retrying.' : '结果待核实，请先查原记录，勿重复执行。') : completed ? tr('已处理选中内容') : partial ? tr('部分项目未完成') : tr('操作已停止')"
        :detail="resultSummary">
        <button @click="showDetails">{{ tr('查看明细') }}</button>
        <button v-if="needsLookup || receipt?.failed" data-check-original @click="emit('records')">
          {{ language()==='en-US' ? 'Check cleanup history' : '核对清理记录' }}
        </button>
      </Feedback>
      <Feedback v-else-if="!pending && !running && issues.length" class="plan-result"
        :tone="review ? 'warning' : issues[0].startsWith('已取消') ? 'info' : 'error'"
        :urgent="previewFailed && !issues[0].startsWith('已取消')"
        :title="review ? tr('检查提示') : issues[0].startsWith('已取消') ? tr('预览已取消') : tr('尚未清理文件 · 未能生成预览')"
        :detail="previewFailed ? tr('本次预览范围：{0}。{1}', sections.map(g => displayMessage(g.name)).join('、'), displayMessage(issues[0])) : issues[0]">
        <button v-if="issues.length > 1" @click="showDetails">{{ tr('查看 {0} 条详情', issues.length) }}</button>
      </Feedback>
      <div v-if="!review || pending">
        <b>{{ pending ? displayMessage(step) : tr('已选 {0} 类', wanted.filter((k) => k !== "build" || (!recent && !!days))
                .length) }}</b><small>{{ tr('只读预览，可逐项取消。') }}</small>
      </div>
      <div v-else>
        <b>{{ tr('已选 {0} 项', countSelected) }}</b>
        <small v-if="needsPreview">{{ tr('新增类别尚未检查，已有结果仍可选择。') }}</small>
        <small v-if="expired">{{ tr('预览已过期，请重新核对后继续确认。') }}</small>
        <small v-if="files.length"
          >{{ permanent ? tr('永久清除') : tr('可恢复隔离') }} {{ amount
          }}{{ permanent ? "" : tr(' · 不释放空间') }}</small
        ><small v-if="outputs.length"
          >{{ tr('其他文件隔离 {0} · 不释放空间', size(outputs.reduce((n, i) => n + (i.bytes ?? 0), 0))) }}</small
        >

        <small v-if="targetIds.length || eraseTrees" class="hard"
          >{{ tr('永久删除所选目录 · 请确认所选内容可以安全删除，删除后将无法恢复。') }}</small
        >
        <small v-else-if="irreversible" class="hard"
          >{{ tr('缓存维护和永久移除无法撤销，实际释放量以执行结果为准。') }}</small
        >
      </div>
      <button v-if="review && !pending && bulkCount" data-all-ready class="inv-link"
        :disabled="running" @click="selectBatch(countSelected < bulkCount)">
        {{ countSelected >= bulkCount ? tr('取消全选') : tr('全选本批 {0} 项', bulkCount) }}
      </button>
      <button class="outline" v-if="pending" @click="cancelRead">{{ tr(' 取消检查 ') }}</button>

      <button
        :class="review && !expired ? 'outline' : 'primary'"
        data-quick-preview
        :disabled="
          actionBlocked ||
          running ||
          pending ||
          !wanted.some((k) => k !== 'build' || (!recent && !!days))
        "
        @click="preview()"
      >
        <RefreshCw v-if="expired" />{{ expired && countSelected ? tr('重新核对') : review ? tr('更新预览') : previewFailed ? tr('重新预览') : tr('预览清理') }}
      </button>
      <button
        v-if="review && (!expired || onlyBuilds) && !pending"
        class="primary"
        data-quick-run
        :disabled="overlap || running || actionBlocked || !countSelected"
        @click="confirmSelection"
      >
        {{ actionLabel }}
      </button>
    </div>
  </div>
</template>
<style scoped>
.temp-info {
  padding: 10px 16px;
  overflow-wrap: anywhere;
  font-size: 14px;
  color: #534d61;
}
.pager {
  display: flex;
  align-items: center;
  justify-content: flex-end;
  gap: 14px;
  padding: 8px 16px;
  font-size: 14px;
}

.plan {
  font-size: 15px;
  line-height: 1.55;
  min-width: 0;
}
fieldset {
  border: 0;
  min-width: 0;
  margin: 0;
  padding: 0;
}
label,
.actions,
.part,
p {
  padding: 13px 20px;
  margin: 0;
  border-top: 1px solid #eeebf4;
}
label {
  display: flex;
  flex-wrap: nowrap;
  align-items: center;
  gap: 15px;
  cursor: pointer;
  font-size: 15px;
}
label span {
  min-width: 0;
  overflow-wrap: anywhere;
}
label input {
  flex: none;
}
.muted {
  color: #766e87;
}
.category-toggle { padding:8px 20px; }
.not-checked { margin-left:32px; }
.part > label {
  padding: 4px 2px;
  border: 0;
}
details {
  margin: 8px 0 0 32px;
}
summary {
  cursor: pointer;
  display: flex;
  align-items: center;
  gap: 5px;
  color: #6042b3;
  font-size: 14px;
  padding: 6px 0;
}
details[open] summary svg {
  transform: rotate(90deg);
}
.scroll {
  max-height: 245px;
  overflow: auto;
  background: #faf9fd;
  border: 1px solid #e9e5f2;
  border-radius: 10px;
  margin-top: 8px;
}
.scroll label {
  font-size: 14px;
  padding: 12px 16px;
}
.actions,
.lead,
p {
  display: flex;
  align-items: center;
  gap: 12px;
  flex-wrap: wrap;
}
.actions {
  position: sticky;
  bottom: 0;
  z-index: 3;
  box-shadow: 0 -4px 14px #2c16500a;
  background: #fbfaff;
}
.actions > div { flex: 1 1 200px; }
.actions > .scan-status {
  flex-basis: 100%;
  color: #523892;
  font-size: 14px;
}
.actions > .plan-result {
  flex-basis: 100%;
  max-height: 23vh;
  overflow: auto;
}
.actions:has(.plan-result) { gap: 8px; padding-block: 10px; }
.plan [tabindex="-1"] { scroll-margin-block-end: 220px; }
.actions button {
  display: inline-flex;
  gap: 6px;
}
.lead,
p {
  color: #523892;
  background: #f6f3ff;
  font-size: 14px;
}
svg {
  width: 17px;
  height: 17px;
}
.plan .hard {
  color: #a63634;
}
.choices {
  margin: 8px 0 0 30px;
  padding: 8px 12px;
  background: #faf9fd;
  border-radius: 10px;
}
.summary,
.extras {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  flex-wrap: wrap;
  font-size: 14px;
}
.extras {
  padding: 10px 24px;
}
.choices details {
  margin: 0;
}
.ticket {
  margin: 4px 16px 14px 46px;
  padding: 10px 14px;
  border: 1px solid #dcd5ed;
  border-radius: 8px;
  max-width: 75%;
}
.plan small {
  display: block;
  color: var(--wu-muted);
  padding: 0;
  margin-top: 2px;
}
.separate {
  font-weight: 600;
}
.part:has(> label:first-child input:enabled):hover { background: #f9f7fe; }
.part:has(> label:first-child input:checked) { background: #f7f4ff; }
.part:focus-within { scroll-margin-block-end: 155px; }
.part input { scroll-margin-block-end: 185px; }
.actions { border-radius: 0 0 10px 10px; }
@media (max-height: 640px) {
  .part, .actions { padding: 10px 16px; }
  .category-toggle { padding:8px 20px; }
.not-checked { margin-left:32px; }
.part > label { gap: 12px; padding: 1px 0; }
}
</style>
