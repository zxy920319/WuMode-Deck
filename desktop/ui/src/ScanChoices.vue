<script setup lang="ts">
import { tr, displayMessage, language } from "./messages";
import FolderMaintenance from "./FolderMaintenance.vue";
import ScanScope from "./ScanScope.vue";
import Feedback from "./Feedback.vue";
import {
  FolderGit2,
  FolderOpen,
  Box,
  FileCode,
  Boxes,
  ScanLine,
  Plus,
  RefreshCw,
  Ellipsis,
  ChevronRight,
  HardDrive,
  Brain,
  Image as ImageIcon,
} from "@lucide/vue";
import { evidence, folderProjects } from "./folderProjects";
import type { Candidate } from "./suggestions";
import { computed, ref, watch, onBeforeUnmount, nextTick } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { useInventory } from "./inventory";
const inventory = useInventory();
import FolderFilters from "./FolderFilters.vue";
import type ScanCatalog from "./ScanCatalog.vue";
const props = withDefaults(defineProps<{
  hash: boolean;
  reconcile: boolean;
  catalog?: InstanceType<typeof ScanCatalog>;
  scanId?: number;
  countCandidates?: boolean;
  cleanupEnabled?: boolean;
  size?: (n: number) => string;
}>(), {cleanupEnabled:undefined});
type Choice = { id: number[]; label: string | null; category?: string | null };
const rows = ref<Choice[]>([]),
  busy = ref(false),
  error = ref("");
const message = ref("");
const loaded = ref(false);
function protection() {
  window.dispatchEvent(new CustomEvent("deck-go", {detail:"protection"}));
}
const ignored = ref<string[]>([]);
const drive = ref("");
const classifications = ref<Record<string,string>>({});
const pathKey = (path: string) =>
  path.replace(/[\\/]+$/, "").toLowerCase() + "\\";
const staged = ref<Candidate[]>([]);
const covered = (path:string) => rows.value.some(r=>r.label && pathKey(path).startsWith(pathKey(r.label)));
const allSuggestions = computed(() => {
  const items = new Map<string, Candidate & {title:string}>();
  for (const r of props.catalog?.recommendations(rows.value.map(r=>r.label)) ?? [])
    items.set(pathKey(r.path),r);
  for (const r of staged.value) {
    if (covered(r.path)) continue;
    const k=pathKey(r.path);
    const known=items.get(k);
    items.set(k,known ? {...known,source:r.source} : {...r,title:r.marker});
  }
  return [...items.values()].sort((a,b)=>b.bytes-a.bytes);
});
const suggested = computed(() => allSuggestions.value.filter(r => !ignored.value.includes(r.path)));
const drives = computed(() => [...new Set(suggested.value.map(r=>r.path.slice(0,2).toUpperCase()))].sort());
type Recommendation = (typeof suggested.value)[number];
const reviewText = (zh:string,en:string) => language()==="en-US" ? en : zh;
function scopeMatches(r:Recommendation) {
  return (!drive.value || r.path.slice(0,2).toUpperCase()===drive.value) &&
    matches(r.path + " " + (r.marker ?? ""), tag(r));
}
function ignoreFolder(path:string) {
  chosen.value = chosen.value.filter(p=>p!==path);
  ignored.value.push(path);
  if (!drives.value.includes(drive.value)) drive.value="";
}
const workspaces = computed(() => {
  const groups = new Map<string, Recommendation[]>();
  for (const r of suggested.value) {
    if (r.marker !== "Git 仓库") continue;
    const parent = r.path.slice(0, r.path.lastIndexOf("\\"));
    if (parent.length < 3) continue;
    const k = parent.toLowerCase();
    const group = groups.get(k) ?? [];
    group.push(r);
    groups.set(k, group);
  }
  return [...groups.values()]
    .filter((items) => items.length > 1)
    .map((items) => ({
      path: items[0].path.slice(0, items[0].path.lastIndexOf("\\")),
      items,
    }))
    .sort((a, b) => b.items.length - a.items.length);
});
const others = computed(() => {
  const grouped = new Set(workspaces.value.flatMap((g) => g.items));
  return suggested.value
    .filter((r) => !grouped.has(r))
    .sort((a, b) => rank(a) - rank(b));
});
function rank(r: Recommendation) {
  if (r.kind === "skill_roots") return -1;
  if (r.marker === "Git 仓库") return 0;
  if (r.marker === "Git 工作树或子模块") return 4;
  if (r.kind === "cache") return 3;
  return r.kind === "models" ? 1 : 2;
}
function toggleWorkspace(items: Recommendation[], checked: boolean) {
  const paths = new Set(items.map((r) => r.path));
  chosen.value = [
    ...chosen.value.filter((p) => !paths.has(p)),
    ...(checked ? [...paths] : []),
  ];
}
const pageSize = 20;
function filters() {
  const query = ref(""),
    category = ref(""),
    page = ref(0);
  watch(
    [query, category],
    () => {
      page.value = 0;
    },
    { flush: "sync" },
  );
  function matches(path: string, tag: string) {
    return (
      (!category.value || category.value === tag) &&
      path
        .toLowerCase()
        .includes(query.value.trim().toLowerCase().replaceAll("/", "\\"))
    );
  }
  return { query, category, page, matches };
}
const { query, category, page, matches } = filters();
const {
  query: savedQuery,
  category: savedCategory,
  page: savedPage,
  matches: savedMatches,
} = filters();
function tag(r: Recommendation) {
  return classifications.value[r.path] || (r.kind === "projects" ? r.marker : r.title);
}
const types = computed(() => [...new Set(suggested.value.map(tag))]);
const matched = computed(() =>
  [...workspaces.value.flatMap((g) => g.items), ...others.value].filter((r) =>
    scopeMatches(r),
  ),
);
const visibleItems = computed(() =>
  matched.value.slice(page.value * pageSize, (page.value + 1) * pageSize),
);
const visibleWorkspaces = computed(() => {
  const visible = new Set(visibleItems.value);
  return workspaces.value
    .map((group) => ({
      path: group.path,
      items: group.items.filter((r) =>
        scopeMatches(r),
      ),
      visible: group.items.filter((r) => visible.has(r)),
    }))
    .filter((group) => group.visible.length);
});
const visibleOthers = computed(() => {
  const visible = new Set(visibleItems.value);
  return others.value.filter((r) => visible.has(r));
});
const workspaceOpen = ref<Record<string, boolean>>({});
watch(drive, () => { page.value = 0; });
watch([page, query, category], () => {
  workspaceOpen.value = {};
});
const pageSelected = computed(
  () =>
    visibleItems.value.length > 0 &&
    visibleItems.value.every((r) => chosen.value.includes(r.path)),
);
watch(matched, (items) => {
  page.value = Math.min(
    page.value,
    Math.max(0, Math.ceil(items.length / pageSize) - 1),
  );
});
watch(types, (names) => {
  if (!names.includes(category.value)) category.value = "";
});
const chosen = computed({
  get: () => inventory.pickedRecommendations,
  set: (v: string[]) => (inventory.pickedRecommendations = v),
});
const chosenRoots = computed(() => {
  const items = suggested.value.filter(r => chosen.value.includes(r.path));
  return items.filter((r,i) => !items.some((other,j) =>
    (i !== j && pathKey(r.path).startsWith(pathKey(other.path))) &&
    (pathKey(r.path) !== pathKey(other.path) || j < i)));
});
const accepted = computed(() => [...chosenRoots.value].sort((a,b)=>Number(a.index<0)-Number(b.index<0)));
const mapPaths = computed(()=>accepted.value.filter(r=>r.index<0).map(r=>r.relative!));
const pendingReceipt = ref<string[]>([]);
const includesSavedChild = computed(()=>chosenRoots.value.some(r =>
  rows.value.some(saved=>saved.label && pathKey(saved.label).startsWith(pathKey(r.path)))));
const savedPendingRefresh = ref(false);
const failed = ref<string[]>([]);
const canSkip = ref(false);
const missing = ref<string[]>([]);
const total = computed(() => selected.value.length + suggested.value.filter(r=>chosen.value.includes(r.path)).length);
watch(
  () => props.scanId,
  () => {
    drive.value = "";
    staged.value = [];
    ignored.value = [];
    classifications.value = {};
    chosen.value = [];
    page.value = 0;
    workspaceOpen.value = {};
    failed.value = [];
  },
);
function basename(path: string) {
  return path.split(/[\\/]/).filter(Boolean).at(-1) || path;
}
const skillStats = computed(() => {
  const values = new Map<string, string>();
  for (const scan of inventory.history) {
    for (const total of scan.skill_totals ?? []) {
      const raw = scan.ranges?.[total.position];
      if (!raw) continue;
      const key = pathKey(raw.replace(/^[a-z]盘-\d+ · /i, ""));
      if (values.has(key)) continue;
      const delta = total.delta ?? 0;
      const net = total.net ?? 0;
      const change =
        total.net === null
          ? "首次记录"
          : (net
              ? (net > 0 ? "净增 " : "净减 ") + Math.abs(net) + " 个 · "
              : "") +
            (delta === 0
              ? "空间不变"
              : (delta > 0 ? "+" : "−") + props.size?.(Math.abs(delta)));
      values.set(
        key,
        total.count + " 个技能 · " + props.size?.(total.bytes) + " · " + change,
      );
    }
  }
  return values;
});
function occupied(path: string | null) {
  if (path && basename(path).toLowerCase() === "skills")
    return skillStats.value.get(pathKey(path)) ?? "扫描后统计";
  const n = path && props.catalog?.folderBytes?.(path);
  return typeof n === "number" ? props.size?.(n) : "";
}
const selected = computed({
  get: () => inventory.draftChoices,
  set: (value: number[][]) => {
    inventory.draftChoices = value;
  },
});
const selectedRows = computed(() =>
  rows.value.filter((r) => r.label && selected.value.includes(r.id)),
);
const missingRows = computed(() => selectedRows.value.filter((row) =>
  failed.value.includes(row.label!) && missing.value.includes(row.label!),
));
const selectionPreview = computed(() =>
  [
    ...selectedRows.value.map((r) => r.label!),
    ...suggested.value
      .filter((r) => chosen.value.includes(r.path))
      .map((r) => r.path),
  ].slice(0, pageSize),
);
const scanRecommendations = computed(() =>
  chosenRoots.value.filter(
    (r) =>
      !selectedRows.value.some((parent) =>
        pathKey(r.path).startsWith(pathKey(parent.label!)),
      ),
  ),
);
const outerRows = computed(() =>
  selectedRows.value.filter(
    (r) =>
      !scanRecommendations.value.some((parent) =>
        pathKey(r.label!).startsWith(pathKey(parent.path)),
      ) &&
      !selectedRows.value.some(
        (other) =>
          other !== r &&
          pathKey(r.label!).startsWith(pathKey(other.label!)) &&
          pathKey(r.label!) !== pathKey(other.label!),
      ),
  ),
);
const scanCount = computed(
  () => outerRows.value.length + scanRecommendations.value.length,
);
const emit = defineEmits<{ projects:[string]; changed: [Choice[]]; started: [] }>();
watch(
  [selected, chosen],
  () => {
    if (!busy.value) {
      message.value = "";
      error.value = "";
      failed.value = [];
    }
  },
  { flush: "sync" },
);
function skipFailed() {
  const invalid = new Set(failed.value.map(pathKey));
  const before = total.value;
  chosen.value = chosen.value.filter((p) => !invalid.has(pathKey(p)));
  selected.value = selectedRows.value
    .filter((r) => !invalid.has(pathKey(r.label!)))
    .map((r) => r.id);
  failed.value = [];
  error.value = "";
  message.value = tr("本次已跳过 {0} 个目录，还剩 {1} 个扫描位置。常用目录未更改。", before - total.value, scanCount.value);
}
function startSelected() {
  const ids = selected.value.filter((id) =>
    outerRows.value.some((r) => r.id === id),
  );
  void run("start", ids[0], ids.slice(1));
}
function select(id: number[], event: Event) {
  const others = selected.value.filter((item) => item !== id);
  if ((event.target as HTMLInputElement).checked) others.push(id);
  selected.value = others;
}
type ModelRow = { path: string; bytes: number; precision: string | null };
const preview = ref<{ root: Choice; offset: number; items: ModelRow[] }>();
watch(
  () => inventory.state.model_batch,
  () => {
    preview.value = undefined;
  },
);
async function models(root: Choice, offset = 0) {
  const batch = inventory.state.model_batch;
  if (!batch || busy.value) return;
  const seq = ++version;
  busy.value = true;
  error.value = "";
  preview.value = undefined;
  try {
    const items = await invoke<ModelRow[]>("batch_models", {
      batch,
      id: root.id,
      offset,
    });
    if (seq === version && batch === inventory.state.model_batch)
      preview.value = { root, offset, items };
  } catch {
    if (seq === version && batch === inventory.state.model_batch)
      error.value = "目录不在当前批次内或结果已失效。";
  } finally {
    busy.value = false;
  }
}
let version = 0;
function reset() {
  ++version;
  preview.value = undefined;
  rows.value = [];
  error.value = "";
}
async function run(
  kind: "list" | "import" | "export" | "add" | "remove" | "start" | "save" | "removemissing",
  id?: number[],
  additional?: number[][],
) {
  if (busy.value) return;
  const previousFailures = failed.value;
  const removals = kind === "removemissing" ? missingRows.value : [];
  message.value = "";
  failed.value = [];
  const seq = ++version;
  busy.value = true;
  error.value = "";
  try {
    if (kind === "start") {
      if (
        additional && scanRecommendations.value.length
          ? await invoke<boolean>("scan_suggestions", {
              id: props.scanId,
              indices: scanRecommendations.value.map((r) => r.index),
              ids: id ? [id, ...additional] : [],
              minimum: 0,
              hash: false,
              reconcile: false,
            })
          : await invoke<boolean>("scan_choice", {
              id,
              ...(additional ? { additional } : {}),
              hash: false,
              reconcile: false,
            })
      ) {
        inventory.dockerPending = inventory.withDocker;
        emit("started");
        await inventory.refresh();
      } else message.value = "已取消扫描，选择已保留。";
    } else {
      const before = new Set(rows.value.map((r) => r.id.join()));
      if (kind === "save") {
        pendingReceipt.value = accepted.value.map(r=>r.path);
        await invoke("use_groups", {
          id: props.scanId,
          indices: accepted.value.filter(r=>r.index>=0).map(r=>r.index),
          ...(mapPaths.value.length ? {mapPaths:mapPaths.value} : {}),
          ...(Object.keys(classifications.value).length ? {
            classifications: accepted.value.map(r=>classifications.value[r.path] || "")
          } : {}),
          save: true,
        });
        if (seq !== version) return;
        savedPendingRefresh.value = true;
      }
      const result = await invoke<Choice[]>("scan_choices", {
        action: kind === "removemissing"
          ? { kind, ids: removals.map((r) => r.id) }
          : id ? { kind, id } : { kind: kind === "save" ? "list" : kind },
      });
      if (seq === version) {
        const current = new Map(
          result.filter((r) => r.label).map((r) => [r.id.join(","), r]),
        );
        selected.value = selected.value.flatMap((key) => {
          const row = current.get(key.join(","));
          return row ? [row.id] : [];
        });
        if (savedPendingRefresh.value) {
          const savedPaths = new Set(pendingReceipt.value.map(pathKey));
          const confirmed = new Set([...current.values()].map(r=>pathKey(r.label!)));
          const absent = pendingReceipt.value.filter(path=>!confirmed.has(pathKey(path)));
          const added = [...current.values()].filter(r=>!before.has(r.id.join()) && savedPaths.has(pathKey(r.label!)));
          selected.value = [...selected.value, ...added.map(r=>r.id)];
          chosen.value = absent;
          failed.value = absent;
          if (absent.length) error.value = reviewText("以下目录未回读到，请核对后仅重试缺项。","Not found after saving. Check and retry only missing folders.");
          staged.value = staged.value.filter(r=>!confirmed.has(pathKey(r.path)));
          savedPendingRefresh.value = false;
          const existing=savedPaths.size-absent.length-added.length;
          message.value = reviewText(
            "新增登记 " + added.length + " 个，已有 " + existing + " 个。已有同范围完整记录可作基线，无需重新扫描。",
            "Saved " + added.length + ". Already saved: " + existing + ". A complete scan of the same scope can serve as the baseline.");
        }
        if (preview.value && !current.has(preview.value.root.id.join(",")))
          preview.value = undefined;
        if (kind === "remove" && id)
          message.value = result.some((r) => r.id.join(",") === id.join(","))
            ? "已保留目录。"
            : "已从常用范围移除。文件、项目登记和历史记录保留。";
        if (kind === "import")
          message.value =
            "已合并常用目录，新增 " +
            Math.max(0, result.length - rows.value.length) +
            " 项。";
        if (kind === "export")
          message.value = "已导出 " + result.length + " 个常用目录。";
        rows.value = result;
        loaded.value = true;
        emit("changed", result);
        if (kind === "removemissing") {
          const removed = removals.filter((r) => !current.has(r.id.join(",")));
          const paths = new Set(removed.map((r) => r.label));
          chosen.value = chosen.value.filter((path) => !paths.has(path));
          failed.value = previousFailures.filter((path) => !paths.has(path));
          message.value = removed.length
            ? tr("已从常用目录移除 {0} 条记录，磁盘文件未改动。", removed.length)
            : tr("已保留常用目录。");
        }
        if ((kind === "remove" || kind === "removemissing") && inventory.state.patrol_enabled)
          void inventory.refresh();
      }
    }
  } catch (e) {
    if (seq === version) {
      error.value =
        typeof e === "string" ? e : "操作未完成，请重新打开扫描设置。";
      if (kind==="save" && /timeout|timed out|超时/i.test(String(e))) savedPendingRefresh.value=true;
      if (savedPendingRefresh.value) error.value = reviewText("保存结果待核对，请刷新清单。","Refresh the list to verify the save.");
      if (error.value.startsWith("unavailable:")) {
        canSkip.value = kind === "start";
        const info = JSON.parse(error.value.slice("unavailable:".length));
        failed.value = Array.isArray(info) ? info : info.paths;
        missing.value = info.missing ?? [];
        error.value = missingRows.value.length
          ? tr("有 {0} 个常用目录已不存在，可直接移除记录。", missingRows.value.length)
          : "以下目录无法访问、已变化或受保护。";
      }
      if (error.value.startsWith("已取消")) {
        message.value = error.value;
        error.value = "";
      }
    }
  } finally {
    busy.value = false;
    if (seq !== version && !document.hidden && panel.value?.open)
      void run("list");
  }
}
const panel = ref<HTMLDetailsElement>();
function show() {
  if (!panel.value) return;
  if (panel.value.open) void run("list");
  else panel.value.open = true;
}
function importFolders() {
  if (!panel.value) return;
  panel.value.open = true;
  void run("import");
}
const candidateCount = computed(()=>loaded.value && !props.catalog?.loadingSuggestions?.() ? suggested.value.length : undefined);
watch(()=>props.countCandidates && props.scanId, id=>{
  if (id && !document.hidden) void run("list");
},{immediate:true});
async function review(items:Candidate[]) {
  if (!panel.value) return;
  panel.value.open=true;
  if (items.length) {
    query.value=category.value=drive.value="";
    const incoming=new Map(items.map(r=>[pathKey(r.path),r]));
    staged.value=[...staged.value.filter(r=>!incoming.has(pathKey(r.path))), ...incoming.values()];
    ignored.value=ignored.value.filter(p=>!incoming.has(pathKey(p)));
    const paths=suggested.value.filter(r=>incoming.has(pathKey(r.path))).map(r=>r.path);
    chosen.value=[...new Set([...chosen.value,...paths])];
    page.value=Math.max(0,Math.floor(matched.value.findIndex(r=>paths.includes(r.path))/pageSize));
  }
  await nextTick();
  const target=panel.value?.querySelector<HTMLElement>(".recommended, [data-no-saved]") ?? panel.value;
  target?.focus({preventScroll:true});
  target?.scrollIntoView?.({block:"start"});
}
const projectHits = computed(()=>folderProjects(rows.value,props.catalog?.projectGroups?.() ?? [],props.scanId));
const maintenance = ref("");
async function locateControl(kind:"patrol"|"cleanup") {
  await nextTick();
  const selector = kind==="patrol" ? '[aria-describedby="patrol-hint"],[data-open-observation]' : '[aria-describedby="tree-hint"]';
  const button = panel.value?.querySelector<HTMLButtonElement>(selector);
  if (!button) return;
  const target = button.disabled ? button.closest<HTMLElement>(".patrol-row") : button;
  if (!target) return;
  if (button.disabled) target.tabIndex=-1;
  target.focus();
  target.scrollIntoView?.({block:"center"});
}
const projectSummary = computed(()=>{
  const counts=new Map<string,number>();
  for (const hit of projectHits.value) {
    const id=hit.owner.id.join();
    counts.set(id,(counts.get(id) ?? 0)+1);
  }
  const status=(v?:boolean)=>inventory.stale || v==null ? "—" : v ? (inventory.state.paused ? reviewText("暂停","Paused") : reviewText("开","On")) : reviewText("关","Off");
  return new Map(rows.value.map(row=>{
    const id=row.id.join(), n=counts.get(id) ?? 0;
    const {last,delta,offline,complete}=evidence(row.label,inventory.history,props.scanId);
    const growth=delta==null ? "—" : (delta>0?"+":delta<0?"−":"")+(props.size?.(Math.abs(delta)) ?? "");
    const title=offline ? reviewText("离线或不可用","Offline or unavailable") :
      n ? reviewText("项目 "+n,"Projects "+n) : complete && !props.catalog?.incomplete?.() ?
      reviewText("未发现项目","No projects found") : reviewText("项目待检查","Check projects");
    const detail=[
      reviewText("上次扫描 ","Last scan ")+(last ? new Date(last.started*1000).toLocaleDateString(language()) : "—"),
      reviewText("增长 ","Change ")+growth,
      inventory.state.patrol_observing ? reviewText("只读计划 · 查看范围","Read-only plan · See scope") : reviewText("工作区巡检 ","Workspace patrol ")+status(row.label ? inventory.state.patrol_enabled : undefined),
      reviewText("自动清理 ","Auto-clean ")+status(row.label ? props.cleanupEnabled : undefined),
    ].join(" · ");
    return [id,{title,detail}];
  }));
});
async function revealFolder(id:string) {
  if (!panel.value) return;
  panel.value.open=true;
  savedQuery.value=savedCategory.value="";
  savedPage.value=Math.max(0,Math.floor(filteredSaved.value.findIndex(r=>r.id.join()===id)/pageSize));
  await nextTick();
  const el=panel.value?.querySelector<HTMLButtonElement>('[data-folder-projects="'+id+'"]');
  el?.closest("details")?.setAttribute("open","");
  el?.focus();
  el?.scrollIntoView?.({block:"center"});
}
defineExpose({ show, importFolders, candidateCount, review, projectHits, revealFolder });
const savedGroups = computed(() => {
  const map = new Map<string, Choice[]>();
  for (const r of rows.value) {
    const path = r.label?.toLowerCase() ?? "";
    const tag =
      r.category ??
      inventory.knownGroups[path] ??
      (/comfyui|models|stable-diffusion/.test(path)
        ? "模型与绘画"
        : /node_modules|pnpm|cache|\.venv/.test(path)
          ? "开发工具"
          : /skills|plugins|\.agents/.test(path)
            ? "AI 工具目录"
            : "自定义目录");
    const group = map.get(tag) ?? [];
    group.push(r);
    map.set(tag, group);
  }
  return [...map.entries()].map(([name, items]) => ({
    name,
    items,
    valid: items.filter((i) => i.label),
    count: items.filter((i) => selected.value.includes(i.id)).length,
  }));
});
const filteredSaved = computed(() =>
  savedGroups.value.flatMap((g) =>
    g.items.filter((r) => savedMatches(r.label ?? "", g.name)),
  ),
);
watch(filteredSaved, (items) => {
  savedPage.value = Math.min(
    savedPage.value,
    Math.max(0, Math.ceil(items.length / pageSize) - 1),
  );
});
watch(savedGroups, (groups) => {
  if (!groups.some((g) => g.name === savedCategory.value))
    savedCategory.value = "";
});
const pageRows = computed(() =>
  filteredSaved.value.slice(
    savedPage.value * pageSize,
    (savedPage.value + 1) * pageSize,
  ),
);
const selectableRows = computed(() => pageRows.value.filter((r) => r.label));
const savedPageSelected = computed(() =>
  selectableRows.value.every((r) => selected.value.includes(r.id)),
);
const groups = computed(() =>
  savedGroups.value
    .map((g) => {
      const items = g.items.filter((r) => pageRows.value.includes(r));
      return {
        name: g.name,
        items,
        valid: items.filter((i) => i.label),
        count: items.filter((i) => selected.value.includes(i.id)).length,
      };
    })
    .filter((g) => g.items.length),
);
const icons: Record<string, unknown> = {
  "Git 仓库": FolderGit2,
  开发工具: Box,
  模型与绘画: ImageIcon,
  "AI 工具目录": Brain,
  目录与小文件: FileCode,
  数据目录: HardDrive,
};
function selectGroup(items: Choice[], checked: boolean) {
  const ids = items.map((r) => r.id);
  selected.value = [
    ...selected.value.filter((key) => !ids.includes(key)),
    ...(checked ? ids : []),
  ];
}

function toggle(e: Event) {
  if ((e.target as HTMLDetailsElement).open) void run("list");
}
function hide() {
  if (document.hidden) {
    ++version;
    preview.value = undefined;
    rows.value = [];
    loaded.value = false;
    message.value = error.value = "";
    failed.value = [];
  } else if (props.countCandidates || document.querySelector("details[data-scan-choices][open]"))
    void run("list");
}
document.addEventListener("visibilitychange", hide);
onBeforeUnmount(() => {
  reset();
  document.removeEventListener("visibilitychange", hide);
});
</script>
<template>
  <details ref="panel" data-scan-choices @toggle="toggle">
    <summary>{{ tr('常用目录') }}</summary>
    <small>{{ tr('添加或导入仅保存到常用目录，不立即扫描。勾选并确认后才开始。') }}</small>
    <div class="inv-bar">
      <h2>{{ tr(' 我的常用目录 ') }}<span class="folder-count" v-if="rows.length">{{ rows.length }}</span>
      </h2>
      <div class="inv-buttons">
        <button
          data-refresh-choices
          class="inv-link"
          :aria-label="tr('刷新目录')"
          :title="tr('刷新目录')"
          :disabled="busy"
          @click="run('list')"
        >
          <RefreshCw :size="16" />
        </button>
        <button
          data-add-folder
          class="outline"
          :disabled="busy"
          @click="run('add')"
        >
          <Plus />{{ tr('保存到常用目录 ') }}</button>
        <details class="folder-menu">
          <summary :aria-label="tr('更多目录操作')"><Ellipsis /></summary>
          <div
            @click="
              (
                $event.currentTarget as HTMLElement
              ).parentElement?.removeAttribute('open')
            "
          >
            <button data-import :disabled="busy" @click="run('import')">{{ tr(' 导入目录 ') }}</button>
            <button :disabled="busy || !rows.length" @click="run('export')">{{ tr(' 导出目录 ') }}</button>
          </div>
        </details>
      </div>
    </div>
    <slot name="patrol" :folders="rows" :pending="busy" />
    <p v-if="loaded && !busy && !error && !rows.length" data-no-saved role="status">{{ reviewText("还没有常用目录，可选择目录添加。","No saved folders. Choose a folder to add.") }}</p>
    <div v-if="rows.length">
      <small>{{ reviewText("移除将停止该目录巡检及相关扫描，项目观察可能需重新绑定。文件、历史和项目登记保留。","Removing stops checks and related scans. Project monitoring may need relinking. Files, history and projects remain.") }}</small>
      <button class="outline" type="button" data-choice-protection @click="protection">{{ reviewText("查看保护设置","Review protection") }}</button>
    </div>
    <section class="choice-list" v-show="rows.length">
      <div class="inv-bar">
        <small>{{ tr('已选择 {0} 个常用目录', selected.length) }}</small>
        <ScanScope v-if="selected.length" />
        <button
          class="inv-link"
          :disabled="busy || inventory.busy"
          @click="selectGroup(selectableRows, !savedPageSelected)"
        >
          {{ savedPageSelected ? tr('取消本页选择') : tr('全选本页') }}
        </button>
      </div>
      <FolderFilters
        :label="tr('常用目录')"
        v-model:query="savedQuery"
        v-model:category="savedCategory"
        v-model:page="savedPage"
        :types="savedGroups.map((g) => g.name)"
        :count="filteredSaved.length"
        :size="pageSize"
      />
      <details
        v-for="g in groups"
        :key="g.name"
        :open="true"
        class="scope-group"
      >
        <summary>
          <input
            type="checkbox"
            :aria-label="tr('选择{0}', g.name)"
            :disabled="!g.valid.length || busy || inventory.busy"
            :checked="!!g.count && g.count === g.valid.length"
            :indeterminate="!!g.count && g.count < g.valid.length"
            @change="
              selectGroup(g.valid, ($event.target as HTMLInputElement).checked)
            "
          />
          <i class="inv-symbol"
            ><component :is="icons[g.name] ?? FolderOpen"
          /></i>
          <b>{{ displayMessage(g.name) }}</b><span>{{ g.count }} / {{ g.items.length }}</span
          ><ChevronRight />
        </summary>
        <div v-for="row in g.items" :key="row.id.join('-')" class="choice">
          <label
            ><input
              :checked="selected.includes(row.id)"
              @change="select(row.id, $event)"
              type="checkbox"
              :disabled="busy || !row.label || inventory.busy"
            /><span
              ><b>{{ row.label ? row.category === "Skills 目录" ? row.label.split("\\").slice(-2).join("\\") : basename(row.label) : tr('目录不可用') }}</b
              ><small>{{ row.label }}</small>
              <small>{{ projectSummary.get(row.id.join())?.detail }}</small></span
            ></label
          >
          <small>{{ displayMessage(occupied(row.label)) }}</small>
          <details class="folder-menu">
            <summary :aria-label="tr('目录操作 {0}', row.label)">
              <Ellipsis />
            </summary>
            <div
              @click="
                (
                  $event.currentTarget as HTMLElement
                ).parentElement?.removeAttribute('open')
              "
            >
              <button
                :disabled="
                  busy ||
                  !row.label ||
                  inventory.busy ||
                  inventory.state.paused ||
                  !inventory.state.ready
                "
                @click="run('start', row.id)"
              >{{ tr(' 扫描此目录 ') }}</button>
              <button
                :disabled="busy || inventory.busy"
                @click="run('remove', row.id)"
              >{{ tr(' 移除 ') }}</button>
              <button
                v-if="inventory.state.model_batch && row.label"
                :disabled="busy"
                @click="models(row)"
              >{{ tr(' 本批模型 ') }}</button>
            </div>
          </details>
          <button type="button" class="inv-link" :data-folder-projects="row.id.join()" :disabled="!row.label"
            @click="emit('projects',row.id.join())">{{ projectSummary.get(row.id.join())?.title }}</button>
          <button type="button" class="inv-link" :data-maintain-folder="row.id.join()" :disabled="!row.label"
            :aria-expanded="maintenance===row.id.join()" @click="maintenance=maintenance===row.id.join()?'':row.id.join()">
            {{ reviewText("巡检与清理","Maintenance") }}</button>
          <FolderMaintenance v-if="row.label && maintenance===row.id.join()" :folder="row.label" :id-key="maintenance"
            @locate="locateControl" />
        </div>
      </details>
    </section>
    <p v-if="staged.some(r=>covered(r.path))">{{ reviewText("已登记或已包含在常用目录中","Already saved or covered") }} · {{ staged.filter(r=>covered(r.path)).map(r=>r.path).join(" · ") }}</p>
    <section v-if="suggested.length" class="recommended" tabindex="-1">
      <div class="inv-bar">
        <h3>{{ tr(' 为你推荐 ') }}<span class="folder-count">{{ suggested.length }}</span>
        </h3>
        <button
          class="inv-link"
          :disabled="busy"
          @click="toggleWorkspace(visibleItems, !pageSelected)"
        >
          {{ pageSelected ? tr('取消本页选择') : tr('全选本页') }}
        </button>
      </div>
      <FolderFilters
        :label="tr('推荐目录')"
        v-model:query="query"
        v-model:category="category"
        v-model:page="page"
        :types="types"
        :count="matched.length"
        :size="pageSize"
      />
      <div class="inv-buttons" v-if="drives.length > 1 || drive">
        <select data-suggestion-drive v-model="drive" :aria-label="reviewText('按盘筛选','Filter drives')">
          <option value="">{{ reviewText("所有盘", "All drives") }}</option>
          <option v-for="letter in drives" :key="letter">{{ letter }}</option>
        </select>
        <button v-if="drive" class="inv-link" :disabled="busy || inventory.busy || !matched.length"
          @click="toggleWorkspace(matched,!matched.every(r=>chosen.includes(r.path)))">
          {{ matched.length && matched.every(r=>chosen.includes(r.path)) ? reviewText("取消本盘匹配项","Clear matches") : reviewText("选中本盘匹配项","Select matches") }} · {{ matched.length }}
        </button>
      </div>
      <details class="review-tags">
        <summary>{{ reviewText("查看推荐依据、用途和分类","Review reasons, use and categories") }}</summary>
        <div v-for="r in visibleItems" :key="r.path">
          <bdi>{{ r.path }}</bdi>
          <small>{{ r.source==="map" ? reviewText("地图","Map") : r.source==="category" ? reviewText("分类","Category") : reviewText("推荐","Suggested") }} · {{ displayMessage(r.marker || r.title) }} · {{ size?.(r.bytes) }} ·
            {{ r.kind==="cache" ? reviewText("可能仍在使用，先查占用","Cache may be in use") : reviewText("可能包含作品或共享文件，建议保留","May contain original or shared files. Keep them.") }}</small>
          <select v-model="classifications[r.path]" :aria-label="r.path">
            <option :value="undefined">{{ displayMessage(r.title) }}</option>
            <option v-for="name in ['开发项目','模型与绘画','AI 工具目录','开发工具','其他']" :key="name" :value="name">{{ displayMessage(name) }}</option>
          </select>
          <button data-ignore-folder class="inv-link" :disabled="busy || inventory.busy" @click="ignoreFolder(r.path)">{{ reviewText("本次忽略","Ignore for now") }}</button>
        </div>
      </details>
      <p v-if="suggested.some(r=>r.kind==='skill_roots')" class="meta">
        {{ reviewText("另列本机已知的 Skills 目录，未扫描的位置不计入本次占用。","Known Skills folders are listed separately. Unscanned locations are excluded from the scan total.") }}
      </p>
      <div class="recommend-list">
        <details
          v-for="(group, i) in visibleWorkspaces"
          :key="group.path"
          class="workspace"
          :open="workspaceOpen[group.path] ?? (i === 0 || !!query)"
          @toggle="
            workspaceOpen[group.path] = (
              $event.target as HTMLDetailsElement
            ).open
          "
        >
          <summary>
            <input
              type="checkbox"
              :aria-label="tr('选择工作区 {0}', group.path)"
              :checked="group.items.every((r) => chosen.includes(r.path))"
              :indeterminate="
                group.items.some((r) => chosen.includes(r.path)) &&
                !group.items.every((r) => chosen.includes(r.path))
              "
              :disabled="busy || inventory.busy"
              @click.stop
              @change="
                toggleWorkspace(
                  group.items,
                  ($event.target as HTMLInputElement).checked,
                )
              "
            />
            <span
              ><b>{{ basename(group.path) }}</b
              ><small>{{ group.path }}</small></span
            >
            <strong
              >{{ tr('{0} 个 Git 仓库{1}', group.items.length, group.items.length > group.visible.length ? tr(' · 本页 {0} 个', group.visible.length) : "") }}</strong
            >
          </summary>
          <label
            v-for="r in (workspaceOpen[group.path] ?? (i === 0 || !!query))
              ? group.visible
              : []"
            :key="r.path"
            :title="r.path"
          >
            <input
              type="checkbox"
              v-model="chosen"
              :value="r.path"
              :disabled="busy || inventory.busy"
            />
            <span>{{ basename(r.path) }}</span>
            <small>{{ size?.(r.bytes) }}</small>
          </label>
        </details>
        <label v-for="r in visibleOthers" :key="r.path">
          <input
            type="checkbox"
            v-model="chosen"
            :value="r.path"
            :disabled="busy || inventory.busy"
          />
          <span
            ><b>{{ r.kind === "skill_roots" ? r.marker : basename(r.path) }}</b>
            · {{ displayMessage(r.title) }}<small>{{ r.path }}</small></span
          >
          <small>{{ r.kind === "skill_roots" ? displayMessage(occupied(r.path)) : size?.(r.bytes) }}</small>
        </label>
      </div>
    </section>
    <p v-else-if="catalog?.loadingSuggestions()" role="status">{{ tr(' 正在整理推荐目录… ') }}</p>
    <button v-if="ignored.length" class="inv-link" @click="ignored=[]">{{ reviewText("重新显示忽略项","Show ignored") }} · {{ ignored.length }}</button>
    <label class="scope-docker"
      ><input
        type="checkbox"
        v-model="inventory.withDocker"
        :disabled="busy || inventory.busy"
      /><Boxes :size="17" />{{ tr('同时检查 Docker Desktop ') }}<small>{{ tr('单独确认') }}</small></label
    >
    <div class="inv-foot folder-actions">
      <Feedback v-if="error || message || busy" class="feedback"
        :tone="error ? 'error' : 'info'" :urgent="!!error"
        :title="displayMessage(error) || displayMessage(message) || tr('正在核对目录…')">
        <button v-if="savedPendingRefresh && !busy" class="inv-link" data-refresh-saved @click="run('list')">{{ tr('刷新') }}</button>
        <button v-else-if="error && !busy && !failed.length" class="inv-link" data-choose-instead @click="run('add')">
          {{ language()==="en-US" ? "Choose a folder manually" : "手动选择文件夹" }}
        </button>
        <details v-if="failed.length" open class="failed-paths">
          <summary>{{ tr('查看 {0} 个不可用目录', failed.length) }}</summary>
          <p v-for="path in failed" :key="path">{{ path }}
            <b v-if="missing.includes(path)">{{ tr('已不存在') }}</b>
          </p>
        </details>
        <button v-if="canSkip && missingRows.length" data-remove-missing class="primary" @click="run('removemissing')">
          {{ tr('从常用目录移除（{0}）', missingRows.length) }} · {{ tr('仅移除登记，保留文件') }}
        </button>
        <button v-if="failed.length && canSkip && failed.length > missingRows.length" class="inv-link" @click="skipFailed">{{ tr(' 跳过这些目录 ') }}</button>
      </Feedback>
      <small data-scope-counts v-if="rows.length || accepted.length">
        {{ reviewText("已登记","Saved") }} {{ rows.length }} ·
        {{ reviewText("定时盘点","Scheduled") }} {{ inventory.stale ? "—" : inventory.state.patrol_roots ?? "—" }} ·
        {{ reviewText("全局自动清理覆盖","Global cleanup scope") }} {{ inventory.stale || cleanupEnabled == null ? "—" : cleanupEnabled ? rows.filter(r=>r.label).length : 0 }}
      </small>
      <small v-if="includesSavedChild" data-child-impact>
        {{ reviewText("本次按父目录计一次。已登记子目录保留，移除子目录登记才会停止其单独巡检。","Count the parent once. Saved children keep their own checks until removed.") }}
      </small>
      <div class="selection">
        <details v-if="total">
          <summary>{{ tr('已选 {0} 个目录', total) }}</summary>
          <button
            class="inv-link"
            :disabled="busy || inventory.busy"
            @click="
              selected = [];
              chosen = [];
            "
          >{{ tr(' 清空全部选择 ') }}</button>
          <p v-for="path in selectionPreview" :key="path">{{ path }}</p>
          <small v-if="total > pageSize"
            >{{ tr('仅显示前 {0} 个目录，另有 {1} 个已选。', pageSize, total - pageSize) }}</small
          >
        </details>
        <span v-else>{{ tr('请选择要扫描的目录') }}</span>
        <small v-if="accepted.length && rows.length + accepted.length > 512"
          >{{ tr('常用目录还可保存 {0} 项', 512 - rows.length) }}</small
        >
        <small v-if="scanCount > 512">{{ tr('一次最多选择 512 个位置') }}</small>
        <small v-else-if="scanCount > 32"
          >{{ tr('分批扫描 {0} 个位置，结果合并显示', scanCount) }}</small
        >
        <small v-else-if="scanCount < total"
          >{{ tr('子目录随上层一起扫描，共 {0} 个位置', scanCount) }}</small
        >
        <small v-if="mapPaths.length">{{ reviewText("先保存地图目录，再按常用目录扫描","Save map folders before scanning them") }}</small>
        <small v-if="inventory.withDocker">{{ tr('包含 Docker') }}</small>
      </div>
      <div class="inv-buttons">
        <button
          v-if="accepted.length"
          class="outline"
          data-save-selected
          :disabled="
            busy || savedPendingRefresh ||
            rows.length + accepted.length > 512 ||
            catalog?.loadingSuggestions()
          "
          @click="run('save')"
        >{{ tr(' 加入常用目录（{0}） ', accepted.length) }}</button>
        <button
          data-scan-selected
          class="primary"
          :disabled="
            busy ||
            !!mapPaths.length ||
            !scanCount ||
            scanCount > 512 ||
            inventory.stale ||
            inventory.busy ||
            inventory.state.paused ||
            !inventory.state.ready
          "
          @click="startSelected"
        >
          <ScanLine />{{ tr('开始扫描 ') }}</button>
      </div>
    </div>
    <section v-if="preview" data-model-page>
      <h3>{{ tr('{0} · 本批模型（只读）', displayMessage(preview.root.label)) }}</h3>
      <p v-if="!preview.items.length">{{ tr('此目录未发现模型候选') }}</p>
      <ul>
        <li v-for="item in preview.items.slice(0, 50)" :key="item.path">
          {{ tr('{0} · {1} · {2} 字节 ', item.path, item.precision ?? tr('未知'), item.bytes.toLocaleString(language())) }}</li>
      </ul>
      <button
        :disabled="preview.offset === 0"
        @click="models(preview.root, preview.offset - 50)"
      >{{ tr(' 上一页 ') }}</button>
      <button
        :disabled="preview.items.length <= 50"
        @click="models(preview.root, preview.offset + 50)"
      >{{ tr(' 下一页 ') }}</button>
    </section>
  </details>
</template>
<style scoped>
.review-tags {margin:8px 0}
.review-tags > div {display:flex;align-items:center;gap:6px;flex-wrap:wrap;padding:8px 0;border-bottom:1px solid var(--wu-divider)}
.review-tags bdi,.review-tags small {flex-basis:100%;overflow-wrap:anywhere}
details {
  font-size: 14px;
  padding: 12px 0;
}
summary {
  font-weight: 600;
  cursor: pointer;
  color: #543794;
}
.choice {
  display: grid;
  grid-template-columns: 1fr auto auto;
  gap: 8px;
  align-items: center;
  border-bottom: 1px solid #eeeaf5;
}
section,
label {
  overflow-wrap: anywhere;
}

details[data-scan-choices] {
  padding: 0;
}
details[data-scan-choices] > summary {
  display: none;
}
.scope-group,
.scope-docker {
  padding: 0;
  border-top: 1px solid #eeebf4;
}
.choice-list {
  border-radius: 15px;
  border-color: #e7e3ed;
}
.choice-list > .inv-bar {
  padding: 10px 24px;
  background: #faf9fc;
}
.scope-group summary,
.scope-docker {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 12px 24px;
  color: #221a35;
  cursor: pointer;
  margin: 0;
}
.scope-group summary > svg {
  width: 16px;
}
.scope-group[open] summary > svg {
  transform: rotate(90deg);
}
.scope-group:nth-child(even) .inv-symbol {
  background: #e8f0ff;
  color: #3269bd;
}
.scope-group:nth-child(3n) .inv-symbol {
  background: #e4f6f3;
  color: #187f73;
}
.inv-symbol {
  width: 30px;
  height: 30px;
  border-radius: 8px;
}
.scope-group span {
  color: #7054b2;
}
.choice {
  padding: 3px 14px 3px 58px;
  grid-template-columns: minmax(0, 1fr) auto auto auto;
}
.choice label {
  margin: 0;
  flex-wrap: nowrap;
}
.scope-docker span {
  margin-left: auto;
}
.inv-bar {
  flex-wrap: wrap;
}
.inv-foot details {
  padding: 4px 0 0;
}
.recommended {
  background: white;
  border: 1px solid #e3deef;
  border-radius: 14px;
  padding: 18px 22px;
  margin: 16px 0;
}
.recommended summary {
  font-weight: 600;
  cursor: pointer;
}
.recommend-list {
  margin: 14px 0;
}
.workspace {
  margin: 8px 0;
  border: 1px solid #e6e1f1;
  border-radius: 12px;
  overflow: hidden;
}
.workspace summary {
  display: flex;
  align-items: center;
  gap: 14px;
  padding: 12px;
  background: #f6f4fb;
  cursor: pointer;
}
.workspace summary span {
  flex: 1;
  min-width: 0;
  overflow-wrap: anywhere;
}
.workspace summary strong {
  font-size: 13px;
  color: #6042a2;
}
.workspace summary::after {
  content: "›";
  font-size: 20px;
}
.workspace[open] summary::after {
  transform: rotate(90deg);
}
.recommend-list .workspace label {
  padding: 8px 16px 8px 40px;
}
.recommend-list label {
  display: flex;
  flex-wrap: nowrap;
  gap: 14px;
  align-items: flex-start;
  padding: 12px 8px;
  margin: 0;
  border-top: 1px solid #efecf5;
  overflow-wrap: anywhere;
  line-height: 1.55;
}
.recommend-list input {
  flex: none;
  margin-top: 3px;
}
.choice label span,
.recommend-list label span {
  flex: 1;
  min-width: 0;
}
.choice small,
.recommend-list small {
  display: block;
  line-height: 1.55;
}
.choice small:last-of-type,
.recommend-list label > small {
  flex: none;
}
.choice {
  grid-template-columns: minmax(0, 1fr) auto auto;
  padding-block: 10px;
}
.folder-menu {
  position: relative;
  padding: 0;
}
.folder-menu summary {
  display: flex;
  padding: 7px;
  align-items: center;
}
.folder-menu > div {
  position: absolute;
  right: 0;
  top: 100%;
  padding: 5px;
  border: 1px solid #e6deef;
  background: white;
  border-radius: 12px;
  box-shadow: 0 6px 24px #29145222;
  z-index: 5;
  min-width: 142px;
}
.folder-menu button {
  width: 100%;
  white-space: nowrap;
}
.folder-menu button:hover {
  background: #f4f1fa;
}
.inv-foot.folder-actions {
  position: sticky;
  bottom: 8px;
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
  padding: 12px 18px;
  box-shadow: 0 4px 24px #32145818;
  border: 0;
}
.folder-actions .feedback {
  flex-basis: 100%;
  overflow-wrap: anywhere;
  max-height: 36vh;
  overflow: auto;
}
.folder-actions details[open] {
  max-height: 28vh;
  overflow: auto;
}
.folder-actions .failed-paths[open] {
  max-height: 16vh;
  max-width: min(460px, 52vw);
}
.failed-paths p {
  margin: 4px 0;
  overflow-wrap: anywhere;
}
.folder-actions .selection {
  flex: 1 1 152px;
}
.folder-actions .inv-buttons {
  flex-wrap: wrap;
}
.folder-actions summary {
  margin: 0;
}
.folder-count {
  display: inline-block;
  vertical-align: middle;
  margin-left: 6px;
  padding: 1px 8px;
  color: #6344a6;
  background: #f0ebfb;
  border-radius: 12px;
  font:
    600 13px/1.5 "Segoe UI",
    sans-serif;
}
.choice label small,
.recommend-list label span small {
  padding: 0;
  margin: 3px 0 0;
}
.recommended h3 {
  margin: 0;
}
.scope-docker {
  font-size: 14px;
}
@media (max-width: 850px) {
  .choice {
    padding-left: 12px;
  }
  .folder-actions .inv-buttons button {
    padding-inline: 10px;
  }
}
</style>
