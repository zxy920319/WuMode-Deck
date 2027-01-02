<script lang="ts">
type Group = {
  relative: string;
  kind: string;
  path: string;
  marker: string;
  files: number;
  bytes: number;
  models: number;
  flows: number;
  small: number;
};
type Catalog = {
  groups: Group[];
  omitted: number;
  problems?: [string, string][];
};
const recent = new WeakMap<object, { id: number; pending: Promise<Catalog>; mapped?: boolean }>();
</script>
<script setup lang="ts">
import { tr, displayMessage, language } from "./messages";
import ModelLibrary from "./ModelLibrary.vue";
import Feedback from "./Feedback.vue";
import RegisteredTrees from "./RegisteredTrees.vue";
import AskIcon from "./AskIcon.vue";
import SpaceDetails from "./SpaceDetails.vue";

import { computed, ref, shallowRef, watch, onBeforeUnmount } from "vue";
import { invoke } from "@tauri-apps/api/core";
import {
  FolderOpen,
  GitBranch,
  List,
  Brush,
  Search,
  FileText,
  Boxes,
  HardDrive,
  FolderGit2,
  Layers,
} from "@lucide/vue";

import CacheInventory from "./CacheInventory.vue";
import Docker from "./Docker.vue";
import { useInventory } from "./inventory";
import { suggest } from "./suggestions";
import { largestCategory } from "./scanReview";
const store = useInventory();
const analysis = ref<{
  path: string;
  label?: string;
  folder: boolean;
  bytes: number;
}>();
function analyze(path: string, label: string) {
  analysis.value = { path, label, folder: true, bytes: 0 };
}
import type { Candidate } from "./suggestions";
const props = defineProps<{ mapBytes?:number; issue?:string; id: number; size: (n: number | null) => string }>();
const emit = defineEmits<{
  settings: [];
  review: [Candidate[]];
  modelFolders: [];
  scope: [];
  tab: [string];
  quick: [];
  models: [boolean];
}>();
type Usage = {
  name: string;
  files: number;
  bytes: number;
  sessions: number;
  skills: number;
  plugins: number;
  configs: number;
  incomplete: boolean;
};
const usage = ref<Usage[]>();
const popup = ref<HTMLDialogElement>();
const info = ref<{
  index: number;
  git: boolean;
  offset: number;
  items: [string, number | string, string | boolean][];
}>();
async function inspect(index: number, git = false, offset = 0) {
  if (busy.value) return;
  const token = seq;
  busy.value = true;
  msg.value = "";
  try {
    const items = await invoke<[string, number | string, string | boolean][]>(
      "group_detail",
      { id: props.id, position: index, git, offset },
    );
    if (token !== seq) return;
    info.value = { index, git, offset, items };
    if (!popup.value?.open) popup.value?.showModal();
    popup.value?.scrollTo(0, 0);
  } catch (e) {
    if (token === seq) {
      if (popup.value?.open) popup.value.close();
      msg.value = typeof e === "string" ? e : "读取失败";
    }
  } finally {
    if (token === seq) busy.value = false;
  }
}
async function measure() {
  if (busy.value) return;
  const token = seq;
  busy.value = true;
  msg.value = "";
  try {
    const rows = await invoke<Usage[] | null>("agent_usage");
    if (rows && token === seq) usage.value = rows;
  } catch {
    if (token === seq && tab.value === "agents") msg.value = "无法检查用户目录，请确认没有扫描在运行。";
  } finally {
    if (token === seq) busy.value = false;
  }
}
const labels = {
  map: "空间地图",
  projects: "项目与工作树",
  models: "模型与绘画",
  docker: "Docker",
  agents: "AI 工具目录占用",
  skills: "Skills",
  mcp: "MCP",
  plugins: "插件",
  folders: "目录与小文件",
  cache: "开发工具缓存",
};
type Category = keyof typeof labels;
const categories: Category[] = [
  "map", "projects", "agents", "skills", "mcp", "plugins", "models", "docker", "folders", "cache",
];
function categoryKey(e: KeyboardEvent) {
  const buttons = Array.from((e.currentTarget as HTMLElement).querySelectorAll("button"));
  const at = buttons.indexOf(e.target as HTMLButtonElement);
  if (at < 0 || e.altKey || e.ctrlKey || e.metaKey) return;
  const target: Record<string,number> = {
    ArrowRight:(at+1)%buttons.length, ArrowLeft:(at+buttons.length-1)%buttons.length,
    Home:0, End:buttons.length-1,
  };
  if (!Object.hasOwn(target,e.key)) return;
  e.preventDefault();
  e.stopPropagation();
  buttons[target[e.key]].focus();
}
function sessions() {
  window.dispatchEvent(new CustomEvent("deck-go", { detail: "sessions" }));
}
const catalogFailure = ref("");
const autoDocker = store.dockerPending && !store.archived;
if (autoDocker) store.dockerPending = false;
const dockerOpened = ref(autoDocker);
const projectType = ref("all");
const queries: Record<string, string> = {};
const tab = ref<keyof typeof labels>("map");
const largest = computed(()=>{
  if(!catalog.value || loading.value || store.filter || store.modelsOnly) return;
  const item=largestCategory(catalog.value.groups,focusPath.value);
  if(!item) return;
  const [kind,bytes]=item;
  return { label:labels[kind as Category] ?? kind,bytes,kind };
});
defineExpose({
  largest,
  recommendations: (saved: (string | null)[]) =>
    store.archived
      ? []
      : suggest(all.value, saved).map((r) => ({
          ...r,
          title: r.kind === "skill_roots" ? "Skills 目录" : r.kind === "projects" ? r.marker : labels[r.kind as keyof typeof labels],
        })),
  projectGroups: () => store.archived ? [] : all.value.filter(g=>g.kind==="projects"),
  incomplete: () => !catalog.value || !!catalog.value.omitted || !!catalog.value.problems?.length,
  folderBytes: (path:string) => all.value.find(r=> r.path.toLowerCase()===path.toLowerCase())?.bytes,
  loadingSuggestions: () => loading.value || busy.value,
  message: () => catalogFailure.value || msg.value,
  cachePage: () => {
    tab.value = "cache";
  },
});
const catalog = shallowRef<Catalog>(),
  query = ref(""),
  page = ref(0),
  msg = ref(""),
  busy = ref(false),
  loading = ref(false),
  picked = ref<number[]>([]);
let seq = 0;
function clear() {
  seq++;
  usage.value = info.value = undefined;
  if (popup.value?.open) popup.value.close();
  catalog.value = undefined;
  catalogFailure.value = "";
  loading.value = busy.value = false;
  msg.value = "";
  picked.value = [];
  page.value = 0;
}
async function load() {
  clear();
  if (document.hidden) return;
  const n = seq;
  loading.value = true;
  try {
    const id = props.id;
    let entry = recent.get(store);
    if (entry?.id !== id) {
      const pending = invoke<Catalog>("discover", { id }).then(result => {
        if (!result?.groups) throw new Error("Missing catalog");
        return result;
      }).catch(e => {
        if (recent.get(store)?.pending === pending) recent.delete(store);
        throw e;
      });
      entry = { id, pending };
      recent.set(store, entry);
    }
    const result = await entry.pending;
    if (n === seq && result?.groups) {
      catalog.value = result;
      if (entry.mapped) return;
      entry.mapped = true;
      const names: Record<string, string> = {
        projects: "Git 仓库",
        models: "模型与绘画",
        agents: "AI 工具目录",
        cache: "开发工具",
        plugins: "AI 工具目录",
        skills: "AI 工具目录",
        skill_roots: "Skills 目录",
        mcp: "AI 工具目录",
        folders: "目录与小文件",
      };
      const groups: Record<string, string> = {};
      for (const r of result.groups)
        if (r.kind === "projects" || r.kind === "skill_roots" || !groups[r.path.toLowerCase()])
          groups[r.path.toLowerCase()] =
            r.marker === "项目标记" ? "开发项目" : r.kind === "projects" ? r.marker : names[r.kind];
      store.knownGroups = { ...store.knownGroups, ...groups };
    }
  } catch (e) {
    if (n === seq)
      catalogFailure.value = typeof e === "string" ? e : tr("分类暂不可用，仍可查看文件明细。");
  } finally {
    if (n === seq) loading.value = false;
  }
}
function visible() {
  if (!document.hidden && !loading.value && !catalog.value && !msg.value && !catalogFailure.value) void load();
}
document.addEventListener("visibilitychange", visible);
onBeforeUnmount(() => {
  clear();
  document.removeEventListener("visibilitychange", visible);
});
watch(() => props.id, load, { immediate: true });
watch(tab, (t, previous) => {
  if (t === "docker") dockerOpened.value = true;
  queries[previous] = query.value;
  emit("tab", t);
  query.value = queries[t] ?? "";
  msg.value = "";
  page.value = 0;
});
watch([query, projectType], () => {
  page.value = 0;
});
const all = computed(
  () => catalog.value?.groups.map((g, index) => ({ ...g, index })) ?? [],
);
const focusPath = computed(() => {
  const parts = [...(store.mapDirs ?? [])];
  if (!parts.length) return "";
  const roots = store.last?.ranges ?? [];
  const root =
    roots.length === 1
      ? roots[0]
      : roots
          .find((r) => r.startsWith(parts[0] + " · "))
          ?.split(" · ")
          .slice(1)
          .join(" · ");
  if (roots.length !== 1) parts.shift();
  return [root?.replace(/\\+$/, ""), ...parts].filter(Boolean).join("\\");
});
watch(
  () => store.mapDirs,
  () => {
    page.value = 0;
    picked.value = [];
    void store.load();
  },
);
const problems=computed(()=>{
 const root=focusPath.value.toLowerCase().replace(/\\+$/,"");
 return (catalog.value?.problems??[]).map(([path,reason],i)=>({path,reason,i})).filter(({path})=>!root || path.toLowerCase()===root || path.toLowerCase().startsWith(root+"\\"));
});
async function retryLocation(problem: number) {
  if (busy.value) return;
  busy.value = true;
  try {
    if (
      await invoke("scan_suggestions", {
        id: props.id,
        problem,
        indices: [],
        ids: [],
        hash: false,
        minimum: 0,
        reconcile: false,
      })
    )
      await store.refresh();
  } catch (e) {
    msg.value = typeof e === "string" ? e : "请确认目录已连接并允许访问。";
  } finally {
    busy.value = false;
  }
}
const shown = computed(() =>
  all.value.filter(
    (g) =>
      (!focusPath.value ||
        (g.path.toLowerCase() + "\\").startsWith(
          focusPath.value.toLowerCase() + "\\",
        )) &&
      g.kind === tab.value &&
      (g.kind !== "projects" ||
        projectType.value === "all" ||
        g.marker === projectType.value) &&
      g.path.toLowerCase().includes(query.value.toLowerCase().trim()),
  ),
);
const metrics = computed(() => {
  const rows = shown.value;
  const sum = (field: "bytes" | "files" | "small" | "models" | "flows") =>
    rows.reduce((n, r) => n + r[field], 0);
  const names = new Set(
    rows.map((g) => g.path.split("\\").pop()?.toLowerCase()),
  ).size;
  const sources = new Set(
    rows.map((g) => g.path.split("\\").slice(0, -1).join("\\")),
  ).size;
  const common = {
    文件数: sum("files").toLocaleString(language()),
    逻辑大小: props.size(sum("bytes")),
  };
  switch (tab.value) {
    case "models":
      return {
        模型文件: sum("models"),
        工作流候选: sum("flows"),
        所在目录: rows.length,
        合计占用: props.size(sum("bytes")),
      };
    case "projects":
      return {
        项目目录: rows.length,
        "Git 仓库": rows.filter((r) => r.marker === "Git 仓库").length,
        工作树或子模块: rows.filter((r) => r.marker === "Git 工作树或子模块")
          .length,
        合计占用: props.size(sum("bytes")),
      };
    case "skills":
    case "plugins":
      return {
        [tab.value === "skills" ? "技能目录名" : "插件目录名"]: names,
        候选位置: rows.length,
        来源目录: sources,
        目录占用: props.size(sum("bytes")),
      };
    case "folders":
      return {
        目录分组: rows.length,
        "小于 64 KiB": sum("small").toLocaleString(language()),
        ...common,
      };
    case "cache":
      return {
        缓存与依赖位置: rows.length,
        最大位置: props.size(rows[0]?.bytes ?? 0),
        ...common,
      };
    case "mcp":
      return { 配置位置: rows.length, 来源目录: sources, ...common };
    default:
      return { 工具目录: rows.length, 目录名称: names, ...common };
  }
});
function stage() {
  const items = picked.value.map(i=>all.value[i]).filter(Boolean);
  if (items.length) emit("review", items.map(r=>({...r, source:"category"})));
  picked.value = [];
}
function stageFolder() {
  if (!focusPath.value || props.mapBytes == null) return;
  emit("review", [{ kind:"folders", index:-1, path:focusPath.value, bytes:props.mapBytes,
    relative:store.mapDirs.join("\\"), marker:language()==="en-US"?"Space map":"空间地图", source:"map" }]);
}
async function locate(indices: number[]) {
  if (busy.value) return;
  const n = seq;
  busy.value = true;
  msg.value = "";
  try {
    await invoke("use_groups", { id: props.id, indices, save:false });
  } catch (e) {
    if (n === seq)
      msg.value = typeof e === "string" ? e : "操作未完成，请重新核对目录。";
  } finally {
    if (n === seq) busy.value = false;
  }
}
</script>
<template>
  <dialog ref="popup" aria-labelledby="drill-title" class="inv-dialog drill" :class="{ 'git-dialog': info?.git }" @close="info = undefined">
    <template v-if="info">
      <div class="inv-bar">
        <h2 id="drill-title">{{ info.git ? tr('本地 Git 登记') : tr('文件明细') }}</h2>
        <button class="outline" @click="popup?.close()">{{ tr('关闭') }}</button>
      </div>
      <p class="repo-path">{{ all[info.index]?.path }}</p>
      <p v-if="!info.git" class="notice">{{ tr('按扫描时的逻辑大小排列，标记为候选的文件仍需核对。') }}</p>
      <p v-if="!info.items.length">{{ tr('没有可用明细。') }}</p>
      <RegisteredTrees v-if="info.git" :catalog="[props.id,info.index]" :items="info.items" :details="all.filter(g=>g.kind==='projects')" :size="size" :archived="store.archived">
        <template #default="{index,path}"><AskIcon v-if="!store.archived" @click="analyze(':git:' + info!.index + ':' + index, '工作树 · ' + path)" /></template>
      </RegisteredTrees>
      <template v-else>
      <div
        class="entry"
        v-for="([path, value, kind], i) in info.items.slice(0, 40)"
        :key="i"
      >
        <b>{{ info.git ? (i ? tr('关联工作树') : tr('主工作目录')) + " · " + value + (kind ? tr(' · 已锁定') : "") : displayMessage(kind) + " · " + size(Number(value)) }}</b>
        <small>{{ path }}</small>
        <AskIcon
          v-if="!store.archived"
          @click="
            info.git
              ? analyze(':git:' + info.index + ':' + i, '工作树 · ' + path)
              : (analysis = {
                  path: [all[info.index].relative, path]
                    .filter(Boolean)
                    .join('\\'),
                  folder: false,
                  bytes: Number(value),
                })
          "
        />
      </div>
      </template>
      <footer v-if="!info.git">
        <button
          :disabled="!info.offset || busy"
          @click="inspect(info.index, false, info.offset - 40)"
        >{{ tr(' 上一页') }}</button
        >{{ tr('第 ') }}{{ 1 + info.offset / 40 }}{{ tr(' 页') }}<button
          :disabled="info.items.length <= 40 || busy"
          @click="inspect(info.index, false, info.offset + 40)"
        >{{ tr(' 下一页 ') }}</button>
      </footer>
    </template>
  </dialog>
  <details v-if="issue || problems.length" class="picked scan-warning">
    <summary>{{ tr('{0} · 查看详情', issue || tr('部分位置无法读取')) }}</summary>
    <p v-if="store.history.some(row=>row.status==='complete')">{{ tr('已保留上次完整基线') }}</p>
    <small v-if="problems.length">{{ tr('以下列出 {0} 个位置。', problems.length) }}</small>
    <div v-for="{path,reason,i} in problems" :key="path">
      <b>{{ displayMessage(reason) }}</b><small>{{ path }}</small
      ><button
        v-if="!store.archived"
        class="inv-link"
        :disabled="busy || store.busy"
        @click="retryLocation(i)"
      >{{ tr(' 重扫所在目录 ') }}</button>
    </div>
    <button class="outline" v-if="!store.archived" @click="emit('scope')">{{ tr(' 选择需要重新扫描的文件夹 ') }}</button>
  </details>
  <button class="inv-link" data-stage-folder v-if="!store.archived && mapBytes != null && /^[a-z]:\\[^\\]/i.test(focusPath)"
    :disabled="busy || loading" :title="focusPath" @click="stageFolder">
    {{ language()==="en-US" ? "Add current folder to selection" : "将当前目录加入待选" }}
  </button>
  <div class="inv-bar" v-if="focusPath && (tab!=='map' || store.mapDirs.length>1)">
    <b style="overflow-wrap: anywhere"
      >{{ tab === "docker" ? tr('Docker 为本机实时数据，已保留目录') : tr('当前范围') }}
      · {{ focusPath }}</b
    ><button class="inv-link" @click="store.mapDirs = []">{{ tr('清除目录筛选') }}</button>
  </div>
  <nav class="catalog" :aria-label="tr('扫描结果分类')" @keydown="categoryKey">
    <button v-for="key in categories" :key="key" :data-category="key"
      :aria-pressed="tab === key" @click="tab = key"
      :title="key === 'agents' ? displayMessage(labels.agents) : undefined">
      {{ key === 'agents' ? 'Agents' : displayMessage(labels[key]) }}
    </button>
  </nav>
  <div v-if="catalogFailure" role="status" class="category-warning">
    <strong>{{ tr('目录分类未读出，已保留盘点结果。') }}</strong>
    <button :disabled="loading" @click="load">{{ tr('只重试分类') }}</button>
    <details><summary>{{ tr('详情') }}</summary>{{ catalogFailure }} · {{ tr('仍可查看已索引文件，不会重新扫描。') }}</details>
  </div>
  <p v-if="loading && tab!=='map'" role="status">{{ tr('正在根据扫描记录归纳常用目录…') }}</p>
  <Feedback class="catalog-result" v-if="msg" :tone="catalog ? 'info' : 'warning'" :title="msg">
    <button v-if="tab === 'agents' && !store.archived" :disabled="busy" @click="measure">{{ tr('重试用户目录统计') }}</button>
  </Feedback>
  <SpaceDetails
    v-if="analysis"
    :key="analysis.path"
    v-bind="analysis"
    :id="id"
    :size="size"
    ask
    @close="analysis = undefined"
    @settings="
      analysis = undefined;
      emit('settings');
    "
    @scope="
      analysis = undefined;
      emit('scope');
    "
  />
  <Docker
    @analyze="analyze"
    explain
    v-if="dockerOpened && !store.archived"
    v-show="tab === 'docker'"
    :auto="autoDocker"
    :source="tr('盘点 · 本机实时资源，保留目录筛选')"
  />
  <KeepAlive v-if="!store.archived">
    <CacheInventory
      v-if="tab === 'cache'"
      @analyze="analyze"
      :rows="shown"
      :size="size"
      @locate="locate([$event])"
    />
  </KeepAlive>
  <template v-if="tab === 'docker' && !store.archived"></template>
  <p v-else-if="tab === 'docker'">{{ tr(' 历史文件快照不包含实时 Docker 状态。请返回最新结果读取。 ') }}</p>
  <template v-else-if="tab !== 'map'">
    <section
      class="live-agent"
      v-if="!store.archived && tab === 'agents'"
    >
      <div class="inv-bar">
        <b>{{ displayMessage(labels.agents) }} · {{ tr('本机 AI 工具 · 用户目录') }}</b>
        <p>{{ language() === "en-US" ? "Folder discovery only. Check loading and use in the original tool." : "这里只识别目录。Skills 是否加载、调用，请到对应工具的会话记录核对。" }}</p>
        <button class="outline" :disabled="busy" @click="measure">
          {{ usage ? tr('刷新统计') : tr('只读统计使用量') }}
        </button>
        <button class="inv-link" @click="sessions">{{ tr('查看已授权的会话活动') }} ↗</button>
      </div>
      <small
        >{{ tr('另行统计用户主目录内的常见数据位置，跳过链接和受保护路径。会话、技能、插件和 MCP 按文件标记计数，不读取内容。') }}</small
      >
      <p v-if="usage && !usage.length">{{ tr('未发现可统计的用户目录。') }}</p>
      <p v-if="usage?.length">{{ tr(' 共 ') }}{{ usage.length }}{{ tr(' 个工具目录 · 会话候选 ') }}{{ usage.reduce((n, u) => n + u.sessions, 0) }}{{ tr(' 个 · 占用 ') }}{{ size(usage.reduce((n, u) => n + u.bytes, 0)) }}
        <span v-if="usage.some((u) => u.incomplete)">{{ tr('（部分统计）') }}</span>
      </p>
      <div v-for="u in usage" :key="u.name" class="entry">
        <AskIcon @click="analyze(':agent:' + u.name, u.name)" />
        <b
          >{{ u.name }} · {{ size(u.bytes) }}
          {{ u.incomplete ? tr(' · 部分统计') : "" }}</b
        >
        <small
          >{{ tr('{0} 个文件 · 会话候选 {1} · 技能说明 {2} · 插件清单 {3} · MCP 配置 {4}', u.files.toLocaleString(language()), u.sessions, u.skills, u.plugins, u.configs) }}</small
        >
      </div>
    </section>
    <ModelLibrary v-if="tab === 'models' && !store.archived" embedded @model-folders="emit('modelFolders')" />
    <h2 v-if="tab === 'cache'" style="margin-top: 24px">{{ tr(' 扫描发现的缓存和依赖位置 ') }}</h2>
    <div class="tools">
      <button
        v-if="tab === 'models'"
        class="outline"
        @click="
          tab = 'map';
          emit('models', false);
        "
      >{{ tr(' 查看模型文件 ') }}</button>
      <button
        v-if="!store.archived && tab === 'agents'"
        class="outline"
        @click="
          store.cleanDraft.wanted = ['ai'];
          emit('quick');
        "
      >{{ tr(' 检查 AI 遗留文件 ') }}</button>
      <select
        v-if="tab === 'projects'"
        v-model="projectType"
        :aria-label="tr('项目类型')"
      >
        <option value="all">{{ tr('全部项目位置') }}</option>
        <option value="Git 仓库">{{ tr('Git 仓库') }}</option>
        <option value="Git 工作树或子模块">{{ tr('Git 工作树或子模块') }}</option>
        <option value="项目标记">{{ tr('其他项目候选') }}</option>
      </select>
      <label class="search"
        ><Search /><input
          type="search"
          v-model="query"
          :placeholder="tr('搜索名称或目录')" /></label
      ><button
        v-if="query"
        class="inv-link"
        :aria-label="tr('清除搜索')"
        @click="query = ''"
      >{{ tr(' 清除 ') }}</button>
      <button
        v-if="!store.archived"
        class="primary"
        :disabled="!picked.length || busy"
        @click="stage()"
      >{{ language()==="en-US" ? "Review folders" : "选择常用目录" }} · {{ picked.length }}</button>
    </div>
    <details v-if="picked.length" class="picked">
      <summary>{{ tr('已选 {0} 个目录（包含其他分类）', picked.length) }}</summary>
      <div v-for="i in picked" :key="i">
        {{ all[i]?.path }}
        <button class="outline" @click="picked = picked.filter((n) => n !== i)">{{ tr(' 取消选择 ') }}</button>
      </div>
      <button @click="picked = []">{{ tr('清空选择') }}</button>
    </details>
    <p class="notice" v-if="tab === 'projects'">{{ tr(' 按项目清单和 Git 入口归纳。只识别 .git 的类型，工作树归属和合并状态需另行核实。 ') }}</p>
    <p
      class="notice"
      v-if="tab === 'agents'"
    >{{ tr(' 仅统计本次可见的目录和配置文件。私密 Agent 目录、会话正文、凭据均不读取。未发现不代表未安装。 ') }}</p>
    <p v-if="catalog?.omitted" role="alert">{{ tr(' 分类数量超限，部分路径未汇总。请缩小范围后重扫。 ') }}</p>
    <section v-if="catalog" class="summary">
      <div v-for="(value, key, index) in metrics" :key="key">
        <span class="measure"
          ><Boxes v-if="index === 0" /><Layers
            v-else-if="index === 1"
          /><FolderGit2 v-else-if="index === 2" /><HardDrive v-else />{{
            key
          }}</span
        ><strong>{{ value }}</strong>
      </div>
    </section>
    <p v-if="catalog && !shown.length && problems.length" role="status">
      {{ language()==="en-US" ? "No matches in readable locations. Some locations could not be checked." : "已读取的位置没有匹配项，另有位置未能检查。" }}
    </p>
    <p v-else-if="catalog && !shown.length">{{ tr(' 当前范围没有匹配项。请核对搜索词或扫描范围。 ') }}</p>
    <section v-if="shown.length" class="catalog-list">
      <div
        class="group"
        v-for="r in shown.slice(page * 40, page * 40 + 40)"
        :key="r.index"
      >
        <label
          ><input
            v-if="!store.archived"
            type="checkbox"
            v-model="picked"
            :value="r.index"
            :disabled="
              r.marker.includes('受保护') ||
              busy ||
              (picked.length >= 512 && !picked.includes(r.index))
            "
          /><i class="inv-symbol"
            ><FolderGit2 v-if="r.kind === 'projects'" /><FileText v-else /></i
          ><span class="catalog-identity" :title="r.path"
            ><b>{{ r.path.split("\\").filter(Boolean).pop() || tr('扫描根目录') }}</b>
            <small class="catalog-path">{{ r.path || tr('扫描根目录') }}</small>
            <small
              >{{ r.marker }}
              {{ r.marker.includes("受保护") ? "" : tr(' · {0} 个文件', r.files.toLocaleString(language())) }}</small
            ></span
          ></label
        >
        <strong>{{ r.marker.includes("受保护") ? tr('未读取') : size(r.bytes) }}</strong>
        <div class="result-actions">
          <button
            :title="tr('检查项目遗留')"
            :aria-label="tr('检查项目遗留')"
            v-if="!store.archived && r.kind === 'projects'"
            @click="
              store.quickProject = { id, index: r.index, path: r.path };
              store.cleanDraft.wanted =
                r.marker === 'Git 仓库'
                  ? ['trees', 'artifacts']
                  : ['artifacts'];
              emit('quick');
            "
          >
            <Brush />
          </button>
          <button
            v-if="r.marker === 'Git 仓库'"
            :disabled="busy"
            :title="store.archived ? tr('查看当前登记') : tr('分支与工作树')"
            :aria-label="store.archived ? tr('查看当前登记') : tr('分支与工作树')"
            @click="inspect(r.index, true)"
          >
            <GitBranch />
          </button>
          <button
            v-if="!r.marker.includes('受保护') && r.files"
            :disabled="busy"
            :title="tr('文件明细')"
            :aria-label="tr('文件明细')"
            @click="inspect(r.index)"
          >
            <List />
          </button>
          <button
            v-if="!r.marker.includes('受保护')"
            :disabled="busy"
            :title="tr('打开文件夹')"
            :aria-label="tr('打开文件夹')"
            @click="locate([r.index])"
          >
            <FolderOpen />
          </button>
          <AskIcon
            v-if="!store.archived"
            @click="analyze(':group:' + r.index, r.path || r.marker)"
          />
        </div>
      </div>
      <footer v-if="shown.length > 40">
        <button :disabled="!page" @click="page--">{{ tr('上一页') }}</button
        >{{ page + 1 }} / {{ Math.ceil(shown.length / 40)
        }}<button :disabled="(page + 1) * 40 >= shown.length" @click="page++">{{ tr(' 下一页 ') }}</button>
      </footer>
    </section>
  </template>
</template>
<style scoped>
.catalog,
.tools,
.group {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
  margin: 12px 0;
}
.catalog-result { margin-block: 12px; }
.catalog {
  gap: 4px;
  padding: 6px 0;
  border-block: 1px solid var(--wu-divider);
}
.catalog button { white-space: nowrap; flex: none; }
@container results (max-width: 720px) {
  .catalog { flex-wrap: nowrap; overflow-x: auto; scrollbar-width: thin; padding: 6px; }
}
.category-warning {display:flex; align-items:center; flex-wrap:wrap; gap:4px}
.category-warning {color:#744817; background:#fff7e9; padding:4px 8px; border-radius:8px; font-size:14px; overflow-wrap:anywhere}
.category-warning strong {font-size:14px; line-height:1.3; font-weight:600}
.category-warning button {color:var(--wu-accent); min-height:28px}
.category-warning summary {cursor:pointer}
.category-warning details[open] {flex-basis:100%}
.catalog button {
  padding: 6px 9px;
}
.catalog button[aria-pressed="true"] {
  color: #5935ad;
  background: #ede8fc;
}
section.summary {
  padding: 18px 22px;
  margin-bottom: 16px;
}
section.catalog-list {
  padding: 0;
  container: catalog / inline-size;
}
.group {
  padding: 12px 0;
  border-bottom: 1px solid #eeeaf5;
  padding-bottom: 10px;
}
.group label {
  flex: 1;
  min-width: 170px;
  margin: 0;
  gap: 12px;
  flex-wrap: nowrap;
  align-items: center;
  overflow-wrap: anywhere;
  display: flex;
}
small,
.summary strong {
  display: block;
  margin-top: 5px;
}
.summary {
  display: grid;
  grid-template-columns: repeat(4, 1fr);
  gap: 10px;
}
.summary div {
  border-left: 2px solid #e8defc;
  padding-left: 14px;
}
.summary strong {
  font-size: 19px;
}
@media (max-width: 1000px) {
  .summary {
    grid-template-columns: 1fr 1fr;
  }
}

.catalog {
  gap: 1px;
  margin-top: 12px;
}
.catalog button {
  min-height: 34px;
  padding: 5px 9px;
}
.summary .measure {
  display: flex;
  align-items: center;
  gap: 8px;
  color: #625574;
}
.measure svg {
  color: #6941bf;
  width: 16px;
  height: 16px;
}
.group label {
  margin: 0;
  flex-wrap: nowrap;
}
.group span b {
  color: #21182f;
}
.group strong {
  font-size: 14px;
}

.group small {
  font-size: 12px;
}
.tools {
  justify-content: flex-start;
}
.tools .search {
  margin-right: auto;
}
.group label span {
  min-width: 0;
  line-height: 1.55;
}
.group label input,
.group label i {
  flex: none;
}
.picked {
  padding: 14px 18px;
  border: 1px solid #e3deef;
  border-radius: 12px;
  margin: 12px 0;
  background: white;
  overflow-wrap: anywhere;
}
.picked summary {
  cursor: pointer;
}
.picked div {
  padding: 10px 0;
}
.drill {
  width: 700px;
  max-width: 90vw;
  max-height: 80vh;
  overflow: auto;
  overflow-wrap: anywhere;
}
.drill.git-dialog {width: 920px; max-height: 88vh; padding: 22px 24px; border-radius: 16px;}
.git-dialog .repo-path {margin: 0 0 14px; color: #675e76; font-size: 13px;}
.git-dialog .inv-bar {position:static;padding:0 0 5px;}
.drill h2 {
  margin: 0;
}
.drill .inv-bar {
  position: sticky;
  top: -26px;
  background: #fff;
  padding: 14px 0;
  z-index: 1;
}
.entry {
  border-top: 1px solid #edeaf4;
  padding: 13px 4px;
  line-height: 1.55;
  overflow-wrap: anywhere;
}
.live-agent {
  padding: 18px 22px;
  margin-top: 12px;
}
.live-agent > small {
  margin: 10px 0 16px;
}

.catalog-list .group {
  display: grid;
  grid-template-columns: minmax(0, 1fr) max-content max-content;
  gap: 20px;
  align-items: center;
  margin: 0;
  padding: 14px 16px;
}
.catalog-list .group:hover {
  background: #faf9fe;
}
.catalog-list .group:last-child {
  border-bottom: 0;
}
.catalog-list .group label {
  min-width: 0;
  gap: 10px;
}
.catalog-list .catalog-identity {
  display: grid;
  gap: 2px;
  flex: 1;
}
.catalog-identity :is(b, small) {
  display: block;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  margin: 0;
}
.catalog-identity b {
  font-size: 14px;
}
.catalog-list .catalog-identity small {
  padding: 0;
  margin: 0;
  color: #655e76;
}
.catalog-identity .catalog-path {
  font-size: 13px;
  color: #514961;
  user-select: text;
}
.catalog-list .group strong {
  white-space: nowrap;
  text-align: right;
  font-size: 14px;
  font-variant-numeric: tabular-nums;
}
.catalog-list .result-actions {
  min-width: 168px;
}
.catalog-list .inv-symbol {
  width: 32px;
  height: 32px;
}
@container catalog (max-width:620px) {
  .catalog-list .group {
    grid-template-columns: minmax(0, 1fr) max-content;
    gap: 2px 10px;
    padding: 12px;
  }
  .catalog-list .group label {
    grid-row: 1/3;
  }
  .catalog-list .group strong {
    grid-column: 2;
    align-self: end;
    padding-right: 6px;
  }
  .catalog-list .group .result-actions {
    grid-column: 2;
    align-self: start;
  }
}
@container catalog (max-width:420px) {
  .catalog-list .group label {
    grid-row: auto;
  }
  .catalog-list .group .result-actions {
    grid-column: 1/-1;
    justify-self: end;
  }
}
@media (max-height:680px), (max-width:900px) {
  .catalog {margin:3px 0; gap:2px}
  .catalog button,.categories summary {font-size:14px; padding:4px 6px; min-height:30px}
  .picked.scan-warning:not([open]) {margin:2px 0; padding:4px 9px}
}
.picked.scan-warning{background:#fff7e9;color:#744817;margin:8px 0;padding:9px 14px;font-size:14px;border:1px solid #f1dfbf}
</style>
