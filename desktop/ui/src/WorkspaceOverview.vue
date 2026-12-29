<script setup lang="ts">
import FunctionSearch from "./FunctionSearch.vue";
import { tr, displayMessage } from "./messages";
import { ui, locale } from "./i18n";
import { inject, computed, ref, watch, onMounted, onUnmounted, nextTick } from "vue";
import { invoke } from "@tauri-apps/api/core";
import {
  Ellipsis,
  Boxes,
  GitPullRequest,
  GitBranch,
  Bot,
  History,
  ChevronRight,
  RefreshCw,
  ArrowUpRight,
  ArrowLeft,
  CalendarDays,
  Inbox,
} from "@lucide/vue";
import HomeActions from "./HomeActions.vue";
import OverviewPulls from "./OverviewPulls.vue";
import ProjectOverview from "./ProjectOverview.vue";
import OverviewSessions from "./OverviewSessions.vue";
import UsageCompare from "./UsageCompare.vue";
import TokenMeter from "./TokenMeter.vue";
import OverviewTrees from "./OverviewTrees.vue";
import DecisionPanel from "./DecisionPanel.vue";
import {
  journal,
  maskFor,
  sources,
  type Snapshots,
  type Snapshot,
  type Source,
  type Period,
} from "./workspaceJournal";
import "./workspaceOverview.css";
import {useFeatureAccess} from "./catalogue";
const t=(cn:string,en:string)=>locale.value==="en-US"?en:cn;
const {allowed,setRepository}=useFeatureAccess();
const hubConfigured = inject("hubConfigured", ref(true));
const props = defineProps<{ active: boolean; embedded?: boolean }>();
const emit = defineEmits<{ manage: [path?: string]; open:[page:string, id?:string, project?:string] }>();
const panels = {
  sessions: OverviewSessions,
  pulls: OverviewPulls,
  trees: OverviewTrees,
};
const icons = { sessions: Bot, pulls: GitPullRequest, trees: GitBranch };
const labels = ui;
const periods = computed<Record<Period, string>>(() => ({
  new: ui.value.since, day: ui.value.today, week: ui.value.week, month: ui.value.month,
}));
const data = ref<Snapshots>({});
const busy = ref<Partial<Record<Source, boolean>>>({});
const errors = ref<Partial<Record<Source, string>>>({});
const generation = { pulls: 0, sessions: 0, trees: 0 };
const last = ref<Partial<Record<Source, number>>>({});
const view = ref<Source | "journal">("journal");
const meterSession = ref<string | null>(null);
const meterRow = ref("");
const meterIds=ref<string[]>();
const visibleSessions=ref<string[]>();
const meterBack = ref<HTMLButtonElement>();
const detailBack = ref<HTMLButtonElement>();
let meterOrigin: HTMLElement | null = null;
let journalOrigin: HTMLElement | null = null;
let meterScroll = 0;
function showMeter(id = "", row = "", ids?:string[]) {
  meterIds.value=ids;
  suspendLayout();
  if (props.embedded) return emit("open", "usage", id, project.value);
  if (meterSession.value === null) {
    meterScroll = root.value?.scrollTop ?? 0;
    meterOrigin = document.activeElement instanceof HTMLElement ? document.activeElement : null;
  }
  budgetRequest.value=undefined;
  meterRow.value = row;
  meterSession.value = id;
  nextTick(() => {
    if (root.value) root.value.scrollTop = 0;
    meterBack.value?.focus({ preventScroll: true });
  });
}
async function closeMeter() {
  meterSession.value = null;
  await nextTick();
  if (root.value) root.value.scrollTop = meterScroll;
  const origin = meterOrigin?.isConnected ? meterOrigin : detailBack.value;
  origin?.focus({ preventScroll: true });
  meterOrigin = null;
}
const focusRef = ref("");
const project = ref(""),
  device = ref(""),
  period = ref<Period>("new"),
  limit = ref(8);
const now = ref(new Date());
const root = ref<HTMLElement>();
let manageOrigin: HTMLElement | null = null;
let returnTree = "";
function manage(path?: string) {
  // Tree rows are rebuilt after a fresh read. Only retain their ID while in management.
  const trigger = document.activeElement;
  manageOrigin = !path && trigger instanceof HTMLElement && root.value?.contains(trigger) ? trigger : null;
  returnTree = path ? data.value.trees?.items.find(row => row.path === path)?.id ?? "" : "";
  emit("manage", path);
}
function restoreFocus() {
  const tab = root.value?.querySelector<HTMLButtonElement>('.ws-tabs [aria-pressed="true"]');
  (manageOrigin?.isConnected ? manageOrigin : tab)?.focus();
  manageOrigin = null;
  if (view.value === "trees" && returnTree) focusRef.value = returnTree;
  returnTree = "";
}
async function locateSession(request:string) {
  if (!request || document.hidden || !props.active) return;
  reset("sessions");
  jump("sessions");
  const reading=load("sessions");
  const revision=generation.sessions;
  await reading;
  if (revision!==generation.sessions || document.hidden || !props.active || view.value!=="sessions") return;
  const matches=data.value.sessions?.items.filter(row=>row.request===request) ?? [];
  if (matches.length!==1) {
    message.value="未核实唯一的原执行，请检查授权或刷新记录。";
    return;
  }
  project.value=device.value="";
  focusRef.value=matches[0].ref;
  await nextTick();
  root.value?.querySelector<HTMLElement>(".session.expanded .summary")?.focus();
}
import { type Destination, reveal } from "./deckNavigation";
const budgetRequest=ref<string>();
const findingRepeats=ref(false);
const repository=computed(()=>String(data.value.trees?.items.find(row=>row.main && row.project===project.value)?.github || project.value));
watch(repository,value=>{
  if(!props.embedded)setRepository(value);
},{flush:"sync"});
watch(project,()=>{
  budgetRequest.value=undefined;
},{flush:"sync"});
watch(()=>allowed("budget"),enabled=>{
  if(!enabled && budgetRequest.value!==undefined){
    budgetRequest.value=undefined;
    message.value=t("预算权限已变化，请重新核对。","Budget access changed. Check permission again.");
  }
});
function navigate(d:Destination) {
  if(d.page==="sessions" && d.request) return locateSession(d.request);
  if (d.project) project.value=d.project;
  if (d.page === "overview") {
    if (view.value !== "journal" || meterSession.value !== null) jump("journal");
    nextTick(restoreFocus);
    return;
  }
  if (d.page==="budget" && !allowed("budget")) {
    message.value=t("当前项目没有可核对的执行预算权限。","Budget access is not available for this project.");
    return false;
  }
  if (d.page==="usage" || d.page==="budget") {
    showMeter(d.id);
    budgetRequest.value=d.page==="budget" ? d.request || d.id || "" : undefined;
    void reveal(d.page);
    return;
  }
  const key=d.page==="repeat" ? "sessions" : d.page;
  if (key==="trees" || key==="sessions" || key==="pulls") {
    jump(key,d.id);
    nextTick(()=>{ if(!d.id) detailBack.value?.focus(); });
    if (d.page==="repeat") {findingRepeats.value=true; void reveal("repeat");}
  } else restoreFocus();
}
defineExpose({ restoreFocus, navigate, locateSession });
const message = ref("");
type Tile = "journal" | "decisions" | Source;
type Panel = { id: Tile; hidden: boolean; wide: boolean };
type Layout = { revision: number; panels: Panel[] };
const defaults = (): Panel[] => (["journal", "decisions", ...sources] as Tile[])
  .map(id => ({ id, hidden: false, wide: false }));
const layout = ref<Layout>({ revision: 0, panels: defaults() });
const editing = ref(false);
const draftPending = ref(false);
function editLayout() {
  moreOpen.value = false;
  if (editing.value) { suspendLayout(); return; }
  if (!draftPending.value) draft.value = layout.value.panels.map(p => ({...p}));
  editing.value = true;
  nextTick(() => root.value?.querySelector<HTMLInputElement>("[data-tile]")?.focus());
}
function suspendLayout() {
  if (!editing.value || saving.value) return;
  draftPending.value = JSON.stringify(draft.value) !== JSON.stringify(layout.value.panels);
  editing.value = false;
  nextTick(() => layoutButton.value?.focus());
}
function escapeLayout(event: KeyboardEvent) {
  if (event.key === "Escape" && props.active && editing.value && !event.defaultPrevented && !document.querySelector("dialog[open]")) {
    event.preventDefault();
    suspendLayout();
  }
}
const moreOpen = ref(false);
const layoutButton = ref<HTMLButtonElement>();
function closeLayout() {
  draftPending.value = false;
  editing.value = false;
  nextTick(() => layoutButton.value?.focus());
}
const saving = ref(false);
const loaded = ref(false);
const draft = ref<Panel[]>([]);
const showDecisions = ref(false);
const shown = computed(() => layout.value.panels.filter(p => !p.hidden));
const hasFeed = computed(() => loaded.value && shown.value.some(p => p.id === "journal"));
const tileLabel = (id: Tile) => id === "journal" ? ui.value.journal : id === "decisions" ? tr("待处理事项") : labels.value[id];
function move(i: number, step: number) {
  const tiles = draft.value;
  const [tile] = tiles.splice(i, 1);
  tiles.splice(i + step, 0, tile);
  nextTick(() => root.value?.querySelector<HTMLInputElement>('[data-tile="' + tile.id + '"]')?.focus());
}
async function loadLayout(update?: Layout) {
  saving.value = true;
  try {
    const saved = await invoke<Layout>("workspace_layout", { update: update ?? null });
    if (Array.isArray(saved?.panels)) layout.value = saved;
    if (update) closeLayout();
    showDecisions.value = false;
  } catch {
    if (update) message.value = tr("布局保存失败，请重新打开工作区后再试");
  } finally {
    loaded.value = true;
    saving.value = false;
  }
}
const readWarning = ref(false);
const loadedHub = ref(false);
let clock = 0;
let scroll = 0;
const mask = computed(() => maskFor(project.value, device.value));
const projects = computed(() =>
  [
    ...new Set(
      [...(data.value.trees?.registrations ?? []).map(r=>r.key), ...sources.flatMap((s) =>
        [...(data.value[s]?.items || []), ...(data.value[s]?.events || [])]
          .map((row) => row.project || ("repo" in row && row.repo))
          .filter(Boolean),
      )],
    ),
  ].sort(),
);
function projectLabel(key:string) {
  const reg = data.value.trees?.registrations?.find(r=>r.key===key);
  return reg ? reg.name + " · " + (key.startsWith("local:") ? key.slice(6,14) : key) : key;
}
const recentProjects = computed(() => [...new Set(
  sources.flatMap(s => data.value[s]?.items ?? [])
    .sort((a,b) => (b.contact || b.time || 0) - (a.contact || a.time || 0))
    .map(r => r.project || r.repo).filter(Boolean).concat(projects.value)
)].slice(0, 5));
const devices = computed(() => [
  ...new Set(
    sources.flatMap(
      (s) =>
        data.value[s]?.events.map(
          (e) =>
            e.device ||
            (s === "trees" ? "本机" : s === "pulls" ? "GitHub" : "未知设备"),
        ) || [],
    ),
  ),
]);
const events = computed(() =>
  journal(data.value, project.value, device.value, period.value, now.value),
);
const visible = computed(() => events.value.slice(0, limit.value));
const count = (s: Source) => rows(s).length;
const rows = (s: Source) =>
  data.value[s]?.items.filter(
    (r) => !project.value || project.value === (r.project || r.repo),
  ) || [];
const fmt = (n: number) =>
  new Date(n * 1000).toLocaleTimeString(locale.value, {
    hour: "2-digit",
    minute: "2-digit",
    hour12: false,
  });
const day = (n: number) =>
  new Date(n * 1000).toLocaleDateString(locale.value, {
    month: "short",
    day: "numeric",
  });
const preview = (s: Source, r: Record<string, any>) =>
  s === "pulls"
    ? "#" + r.number + " " + r.title
    : s === "trees"
      ? r.branch || r.path
      : [r.agent, r.key || r.title].filter(Boolean).join(" · ");
const highlights = (s: Source) =>
  rows(s)
    .slice()
    .sort((a, b) =>
      s === "sessions" && (a.state === "running") !== (b.state === "running")
        ? Number(b.state === "running") - Number(a.state === "running")
        : s === "pulls"
        ? Number(a.bot) - Number(b.bot) ||
          Number(b.requested) - Number(a.requested)
        : (b.contact || b.time || 0) - (a.contact || a.time || 0),
    )
    .slice(0, 2);
const coverage = computed(
  () => rows("sessions").filter((r) => r.usage != null).length,
);
const status = (s: Source) =>
  busy.value[s]
    ? "正在核对…"
    : data.value[s]
      ? [
          data.value[s]?.partial ? (s === "trees" ? tr("部分工作树未查完，数量和占用可能偏低") : tr("部分结果")) : "",
          data.value[s]?.decisionsUnavailable ? tr("待处理事项未能更新，请刷新重试") : "",
          s === "pulls"
            ? data.value[s]?.login
            : s === "sessions"
              ? loadedHub.value
                ? tr("含 Hub")
                : tr("本机")
              : tr("本机"),
          fmt(data.value[s]!.fetchedAt),
        ]
          .filter(Boolean)
          .join(" · ")
      : last.value[s]
        ? "上次成功 " + fmt(last.value[s]!)
        : "";
const hubNotice = computed(() => data.value.sessions?.notice);
function reset(s: Source) {
  generation[s]++;
  busy.value[s] = false;
  delete data.value[s];
  delete errors.value[s];
  if (s === "sessions") loadedHub.value = false;
}
async function load(
  s: Source,
  hub = false,
  shared = s === "pulls" && !!data.value.pulls?.shared,
) {
  if ((hub && !hubConfigured.value) || !props.active || busy.value[s] || document.hidden) return;
  if(s!=="trees") reset(s);
  else {generation[s]++;delete errors.value[s];}
  const id = generation[s];
  busy.value[s] = true;
  try {
    const result = await invoke<Snapshot>("workspace_read", {
      source: hub ? "hub" : shared ? "pulls_shared" : s,
    });
    if (id !== generation[s]) return;
    if (
      !result?.scope ||
      !Array.isArray(result.items) ||
      !Array.isArray(result.events)
    )
      throw new Error();
    if (s==="trees") {
      // A folder label is not a project identity. Keep local-only repositories
      // separated even when two unrelated folders share a basename.
      for (const registration of result.registrations ?? []) {
        if (!registration.tree || !registration.key.startsWith("local:")) continue;
        const tree = result.items.find(t=>t.id===registration.tree);
        if (!tree) continue;
        const ids = new Set<string>();
        for (const row of result.items) {
          if (row.id===tree.id || (tree.repoId && tree.repoId===row.repoId)) {
            row.localName = registration.name;
            row.project = registration.key;
            ids.add(row.id);
          }
        }
        for (const event of result.events) if (ids.has(event.ref)) event.project=registration.key;
      }
    }
    data.value[s] = result;
    if (s === "sessions") loadedHub.value = hub;
    last.value[s] = result.fetchedAt;
    now.value = new Date();
  } catch (e) {
    if (generation[s] === id)
      errors.value[s] =
        typeof e === "string" && e.length < 150
          ? e
          : "没有取得数据，请重新核对权限或连接。";
  } finally {
    if (id === generation[s]) {
      busy.value[s] = false;
      if (
        project.value &&
        !sources.some((k) => busy.value[k]) &&
        !projects.value.includes(project.value)
      )
        project.value = "";
      if (
        device.value &&
        !sources.some((k) => busy.value[k]) &&
        !devices.value.includes(device.value)
      )
        device.value = "";
    }
  }
}
function refresh() {
  void load("trees");
  void load("sessions", loadedHub.value);
  if (data.value.pulls) void load("pulls");
}
function refreshDecisions(source: Source | "hub" | "pulls_shared") {
  if (source === "hub") void load("sessions", true);
  else if (source === "pulls_shared") void load("pulls", false, true);
  else void load(source);
}
function jump(target: Source | "journal", id = "") {
  findingRepeats.value=false;
  suspendLayout();
  if (props.embedded && target !== "journal") return emit("open", target, id, project.value);
  meterSession.value = null;
  if (target !== "journal" && !sources.includes(target)) return;
  const returning = view.value !== "journal" && target === "journal";
  const fromGrid = document.activeElement?.closest(".ws-grid");
  if (view.value === "journal" && target !== "journal") {
    scroll = root.value?.scrollTop || 0;
    journalOrigin = document.activeElement instanceof HTMLElement &&
      fromGrid ? document.activeElement : null;
  }
  if (
    target !== "journal" &&
    id &&
    project.value &&
    !rows(target).some((r) => (r.ref || r.id) === id)
  )
    project.value = "";
  focusRef.value = id;
  view.value = target;
  message.value = "";
  nextTick(() => {
    if (root.value) root.value.scrollTop = target === "journal" ? scroll : 0;
    if (returning && document.activeElement === document.body) {
      const fallback = root.value?.querySelector<HTMLButtonElement>('.ws-tabs [aria-pressed="true"]');
      (journalOrigin?.isConnected ? journalOrigin : fallback)?.focus({ preventScroll: true });
    } else if (target !== "journal" && (fromGrid || document.activeElement === document.body)) {
      detailBack.value?.focus({ preventScroll: true });
    }
  });
}
const locating = ref(false);
async function openBoard(project: string, ticket: string) {
  if (locating.value || !data.value.sessions?.scope) return;
  locating.value = true;
  message.value = "正在核对 Hub 当前授权…";
  try {
    await go("workspace_board", {
      project,
      ticket,
      scope: data.value.sessions.scope,
    });
  } finally {
    locating.value = false;
  }
}
async function go(command: string, args: Record<string, string>) {
  try {
    await invoke(command, args);
    message.value = "";
  } catch {
    message.value = "无法定位目标，请重新核对来源。";
  }
}
function sync() {
  if (!props.active || document.hidden) {
    suspendLayout();
    if (props.embedded && !props.active && !document.hidden) return;
    meterSession.value = null;
    if (document.hidden) {
      manageOrigin = null;
      returnTree = "";
    }
    for (const s of sources) if(s!=="trees") reset(s);
    if (document.hidden) project.value = "";
    device.value = focusRef.value = message.value = "";
    last.value = {};
  } else {
    if (!data.value.sessions || !props.embedded) void load("sessions");
    if(!data.value.trees) void load("trees");
  }
}
watch(hubConfigured, (enabled) => {
  if (!enabled) {
    reset("sessions");
    void load("sessions");
  }
});
watch(() => props.active, sync);
watch([project, device, period], () => {
  limit.value = 8;
});
// Only acknowledge rows actually visible in the foreground. Preserve the
// current page until the next successful read instead of moving it under the user.
let observer: IntersectionObserver | undefined;
let timer = 0;
const confirmed = new Set<string>();
function watchRows() {
  observer?.disconnect();
  window.clearTimeout(timer);
  if (
    !hasFeed.value || editing.value || typeof IntersectionObserver === "undefined" ||
    !props.active ||
    meterSession.value !== null || view.value !== "journal" ||
    document.hidden ||
    !document.hasFocus()
  )
    return;
  const onScreen = new Set<number>();
  const current = visible.value;
  const bit = mask.value;
  observer = new IntersectionObserver(
    (entries) => {
      for (const e of entries) {
        const i = Number((e.target as HTMLElement).dataset.entry);
        if (e.intersectionRatio >= 0.65) onScreen.add(i);
        else onScreen.delete(i);
      }
      window.clearTimeout(timer);
      timer = window.setTimeout(async () => {
        if (
          !hasFeed.value || editing.value || !props.active ||
            meterSession.value !== null ||
          view.value !== "journal" ||
          document.hidden ||
          !document.hasFocus() ||
          mask.value !== bit ||
          visible.value !== current
        )
          return;
        const tokens = [
          ...new Set(
            [...onScreen].flatMap((i) =>
              current[i]?.unread ? current[i].tokens : [],
            ),
          ),
        ]
          .filter((t) => !confirmed.has(bit + t))
          .slice(0, 64);
        if (!tokens.length) return;
        try {
          await invoke("workspace_viewed", { tokens, mask: bit });
          tokens.forEach((t) => confirmed.add(bit + t));
          readWarning.value = false;
        } catch {
          readWarning.value = true;
        }
      }, 450);
    },
    { root: root.value, threshold: [0.65] },
  );
  root.value
    ?.querySelectorAll("[data-entry]")
    .forEach((n) => observer!.observe(n));
}
watch([visible, view, meterSession, hasFeed, editing, layout, () => props.active], watchRows, { flush: "post" });
onMounted(() => {
  window.addEventListener("keydown", escapeLayout);
  void loadLayout();
  sync();
  clock = window.setInterval(() => {
    now.value = new Date();
  }, 60000);
  document.addEventListener("visibilitychange", sync);
  window.addEventListener("focus", watchRows);
});
onUnmounted(() => {
  window.removeEventListener("keydown", escapeLayout);
  observer?.disconnect();
  window.clearTimeout(timer);
  window.clearInterval(clock);
  document.removeEventListener("visibilitychange", sync);
  window.removeEventListener("focus", watchRows);
  for (const s of sources) generation[s]++;
});
</script>
<template>
  <main ref="root" class="ws-home">
    <div class="ws-width">
      <div class="ws-header">
        <div>
          <h1>{{ embedded ? (locale === 'en-US' ? 'Home' : '工作台') : ui.workspace }}</h1>
          <p>
            {{
              now.toLocaleDateString(locale, {
                month: "long",
                day: "numeric",
                weekday: "short",
              })
            }}
          </p>
        </div>
        <div class="ws-actions">
          <FunctionSearch v-if="!embedded" :active="active" />
          <select :aria-label="ui.scope" v-model="project">
            <option value="">{{ ui.allProjects }}</option>
            <option v-for="p in projects" :key="p" :value="p">{{ projectLabel(p) }}</option>
          </select>
          <button
            class="ws-icon"
            :aria-label="ui.reload"
            :title="ui.reload"
            @click="refresh"
          >
            <RefreshCw :size="16" />
          </button>
          <button v-if="!shown.some(p => p.id === 'decisions')" :aria-expanded="showDecisions" @click="showDecisions = !showDecisions">{{ tr('待处理事项') }}</button>
          <button class="ws-manage" @click="manage()">
            <Boxes :size="16" />{{ ui.manage }}
          </button>
          <button v-if="draftPending && !editing && view === 'journal' && meterSession === null" @click="editLayout">{{ locale === 'en-US' ? 'Resume layout edits' : '继续编辑布局' }}</button>
          <div v-if="view === 'journal' && meterSession === null" class="ws-options" @keydown.esc="moreOpen = false; layoutButton?.focus()" @focusout="!($event.currentTarget as HTMLElement).contains($event.relatedTarget as Node | null) && (moreOpen = false)">
            <button ref="layoutButton" class="ws-icon" :aria-label="tr('更多操作')" :title="tr('更多操作')" :aria-expanded="moreOpen" @click="moreOpen = !moreOpen"><Ellipsis :size="18" /></button>
            <button v-if="moreOpen" class="ws-option" :disabled="saving" @click="editLayout()">{{ editing ? tr('取消') : tr('自定义布局') }}</button>
          </div>
        </div>
      </div>
      <form class="ws-box ws-layout" v-if="editing" @submit.prevent="loadLayout({revision: layout.revision, panels: draft})">
        <h2>{{ tr('自定义布局') }}</h2>
        <div v-for="(panel, i) of draft" :key="panel.id">
          <label><input type="checkbox" :data-tile="panel.id" :checked="!panel.hidden" @change="panel.hidden = !panel.hidden" /> {{ tileLabel(panel.id) }}</label>
          <label><input type="checkbox" v-model="panel.wide" :aria-label="tr('整行') + ' · ' + tileLabel(panel.id)" /> {{ tr('整行') }}</label>
          <button type="button" :disabled="!i" :aria-label="tr('上移 {0}', tileLabel(panel.id))" @click="move(i,-1)">↑</button>
          <button type="button" :disabled="i === draft.length-1" :aria-label="tr('下移 {0}', tileLabel(panel.id))" @click="move(i,1)">↓</button>
        </div>
        <div>
          <button type="button" @click="draft = defaults()">{{ tr('恢复默认布局') }}</button>
          <button type="button" @click="closeLayout">{{ tr('取消') }}</button>
          <button type="submit" class="ws-manage" :disabled="saving">{{ tr('保存布局') }}</button>
        </div>
      </form>
      <DecisionPanel v-if="showDecisions" class="ws-box ws-preview" :data="data" :failures="errors" :loading="busy"
        :project="project" @refresh="refreshDecisions" @manage="emit('manage')" />
      <HomeActions v-if="embedded" :first="loaded && !events.length && !count('sessions') && !count('trees')" @open="emit('open',$event)" />
      <nav v-if="!embedded" class="ws-tabs" :aria-label="ui.workspaceNav">
        <button :aria-pressed="meterSession === null && view === 'journal'" @click="jump('journal')">
          <History :size="16" />{{ ui.recent }}
        </button>
        <button
          v-for="s of sources"
          :key="s"
          :aria-pressed="meterSession === null && view === s"
          @click="jump(s)"
        >
          <component :is="icons[s]" :size="16" />{{ displayMessage(labels[s]) }}
          <b v-if="data[s]">{{ count(s) }}{{ data[s]?.partial ? "+" : "" }}</b>
        </button>
        <button :aria-pressed="meterSession !== null" @click="showMeter()">{{ ui.tokenUsage }}</button>
      </nav>
      <ProjectOverview v-if="!embedded && project && meterSession===null && view==='journal'" :data="data" :project="project"
        @jump="jump" @manage="manage" @board="openBoard" @open="go('workspace_open_pr', {url:$event})" />
      <p v-if="message" role="alert" class="ws-error">{{ displayMessage(message) }}</p>
      <div v-if="meterSession !== null" class="ws-box ws-detail">
        <button ref="meterBack" class="ws-link" @click="closeMeter"><ArrowLeft :size="15" />{{ ui.back.replace('{page}', view === 'journal' ? ui.journal : displayMessage(labels[view])) }}</button>
        <UsageCompare v-if="data.sessions" executions :data="data.sessions as any" :project="project"
          :visible-refs="view==='sessions' ? visibleSessions : undefined" @select="id=>jump('sessions',id)" />
        <TokenMeter :key="project" :budget-request="budgetRequest" :focus-ids="meterIds" :issue-turn="data.sessions?.items.find(r=>r.ref===meterRow && r.usage?.meter===meterSession)?.usage?.issueTurn" :run="data.sessions?.items.find(r=>r.ref===meterRow && r.usage?.meter===meterSession && r.tickets?.length===1 && r.request)" :session="meterSession || undefined" @changed="load('sessions')" />
      </div>
      <div v-show="meterSession === null && view === 'journal'" class="ws-grid">
        <p v-if="!shown.length" class="ws-blank">{{ tr('可在自定义布局中显示组件') }}</p>
        <template v-for="{id: s, wide} in shown" :key="s">
        <div v-if="s === 'journal'" class="ws-feed ws-box" :class="{ 'ws-full': wide, 'ws-lead': !wide && shown[0]?.id === s && !shown.some(p => p.wide) }">
          <div class="ws-row">
            <h2><CalendarDays :size="18" />{{ ui.journal }}</h2>
            <select v-model="device" :aria-label="ui.sourceDevice">
              <option value="">{{ ui.allDevices }}</option>
              <option v-for="d in devices" :key="d" :value="d">{{ d }}</option>
            </select>
          </div>
          <div class="ws-dates">
            <button
              v-for="(label, id) of periods"
              :key="id"
              :aria-pressed="period === id"
              @click="period = id"
            >
              {{ displayMessage(label) }}
            </button>
          </div>
          <p
            role="status"
            v-if="
              readWarning || sources.some((s) => data[s]?.markersUnavailable)
            "
            class="ws-error"
          >{{ tr(' 已看进度暂时不可用，记录仍可浏览。 ') }}</p>
          <div v-if="!visible.length" class="ws-blank">
            <Inbox :size="30" /><strong>{{ sources.some((s) => busy[s]) ? tr('正在核对最近工作…') : period === "new" ? tr('当前范围没有新记录') : tr('这段时间未查到记录') }}</strong>
            <p>{{ tr('仅汇总已读取的项目和来源。') }}</p>
            <button v-if="period !== 'month'" @click="period = 'month'">{{ tr(' 查看近 30 天 ') }}<ChevronRight :size="14" />
            </button>
          </div>
          <template v-for="(row, i) in visible" :key="row.token || row.id">
            <div
              class="ws-day"
              v-if="!i || day(visible[i - 1].time) !== day(row.time)"
            >
              {{ day(row.time) }}
            </div>
            <button
              class="ws-event"
              :data-entry="i"
              :title="row.title"
              @click="
                row.prUrl && !embedded
                  ? go('workspace_open_pr', { url: row.prUrl })
                  : jump(row.source, row.ref)
              "
            >
              <span class="ws-mark" :class="row.source"
                ><component
                  :is="row.prUrl ? GitPullRequest : icons[row.source]"
                  :size="17"
              /></span>
              <span class="ws-event-copy"
                ><strong>{{ row.title }}</strong>
                <span>{{
                  [
                    projectLabel(row.project),
                    row.actor === "未知" ? tr("操作人未知") : row.actor,
                    row.detail,
                    row.origins.length > 1
                      ? row.origins.map((s) => displayMessage(labels[s])).join(" / ")
                      : "",
                  ]
                    .filter(Boolean)
                    .join(" · ")
                }}</span> </span
              ><time>{{ fmt(row.time) }}</time
              ><ChevronRight :size="14" />
            </button>
          </template>
          <button
            v-if="events.length > limit"
            class="ws-more"
            @click="limit += 12"
          >{{ tr(' 再看 {0} 条 ', Math.min(events.length - limit, 12)) }}</button>
        </div>
          <DecisionPanel v-else-if="s === 'decisions'" class="ws-box ws-preview" :class="{ 'ws-full': wide }" :data="data" :failures="errors" :loading="busy"
            :project="project" @refresh="refreshDecisions" @manage="emit('manage')" />
          <div v-else class="ws-box ws-preview" :class="{ 'ws-full': wide }">
            <div class="ws-row">
              <button class="ws-title" @click="jump(s)">
                <component :is="icons[s]" :size="17" />{{ displayMessage(labels[s]) }}<ChevronRight :size="14" />
              </button>
              <button
                v-if="s !== 'pulls' || data.pulls"
                :disabled="busy[s]"
                class="ws-icon"
                :aria-label="ui.refresh.replace('{page}', labels[s])"
                @click="load(s, s === 'sessions' && loadedHub)"
              >
                <RefreshCw :size="14" />
              </button>
            </div>
            <div class="ws-note" v-if="status(s)">{{ displayMessage(status(s)) }}</div>
            <div v-if="errors[s]" class="ws-error" role="status">
              {{ displayMessage(errors[s]) }}
            </div>
            <button
              class="ws-short"
              v-for="r of highlights(s)"
              :key="r.ref || r.id"
              @click="jump(s, r.ref || r.id)"
            >
              <span>{{ preview(s, r) }}{{ s === 'sessions' && r.state === 'running' ? (locale === 'en-US' ? ' · Running' : ' · 运行中') : '' }}</span><ArrowUpRight :size="14" />
            </button>
            <p v-if="data[s] && !count(s)" class="ws-note">
              {{ s === "trees" ? tr('还没有可见的工作树，可到空间管理核对盘点范围。') : s === 'sessions' ? tr('暂无本机会话') : tr('当前范围没有记录') }}
            </p>
            <p v-if="!embedded && s === 'sessions' && count(s)" class="ws-note">{{ tr(' Token 计量覆盖 {0} / {1} 个会话 ', displayMessage(coverage), count(s)) }}</p>
            <p v-if="s === 'sessions' && loadedHub && hubNotice" class="ws-note">
              {{ displayMessage(hubNotice) }}
            </p>
            <button
              v-if="hubConfigured && s === 'sessions' && !loadedHub && count(s)"
              class="ws-link"
              :disabled="busy[s]"
              @click="load('sessions', true)"
            >{{ tr(' 核对 Hub 会话 ') }}<ChevronRight :size="14" />
            </button>
            <template v-if="s === 'pulls' && !data.pulls">
              <p v-if="!errors.pulls" class="ws-note">{{ tr(' 通过本机 GitHub CLI 只读查询当前账号的仓库、发起和待评审的 PR。 ') }}</p>
              <button
                class="ws-link"
                :disabled="busy.pulls"
                @click="load('pulls')"
              >
                {{ errors.pulls ? tr('重新读取') : tr('读取 GitHub') }}
                <ChevronRight :size="14" />
              </button>
            </template>
            <button
              v-if="s === 'trees' && !count(s) && !busy.trees"
              class="ws-link"
              @click="manage()"
            >{{ tr(' 查看盘点 ') }}<ChevronRight :size="14" />
            </button>
          </div>
        </template>
      </div>
      <div v-if="embedded && projects.length" class="ws-actions project-jumps">
        <b>{{ locale === "en-US" ? "Recent projects" : "最近项目" }}</b>
        <button v-for="name in recentProjects" :key="name" @click="emit('open','trees','',name)">{{ projectLabel(name) }} <ArrowUpRight :size="14" /></button>
      </div>
      <!-- Keep filters and the originating row mounted during a usage drill-down. -->
      <div v-if="view !== 'journal'" v-show="meterSession === null" class="ws-box ws-detail">
        <div class="ws-row">
          <button ref="detailBack" class="ws-link" @click="jump('journal')">
            <ArrowLeft :size="15" />{{ ui.backJournal }}
          </button>
          <div class="ws-actions">
            <span class="ws-note">{{ displayMessage(status(view)) }}</span>
            <button
              v-if="view === 'pulls'"
              :disabled="busy.pulls"
              @click="load('pulls', false, !data.pulls?.shared)"
            >
              {{ data.pulls?.shared ? ui.defaultOnly : ui.sharedRepos }}
            </button>
            <button
              v-if="hubConfigured && view === 'sessions'"
              :disabled="busy.sessions"
              @click="load('sessions', !loadedHub)"
            >
              {{ loadedHub ? ui.localOnly : ui.hubSessions }}
            </button>
            <button
              class="ws-link"
              :disabled="busy[view]"
              @click="load(view, view === 'sessions' && loadedHub)"
            >
              <RefreshCw :size="14" />{{
                view === "pulls" && !data.pulls ? ui.loadGitHub : ui.refreshAction
              }}
            </button>
          </div>
        </div>
        <p v-if="errors[view]" role="alert" class="ws-error">
          {{ displayMessage(errors[view]) }}
        </p>
        <p v-if="findingRepeats && view==='sessions'" data-ux="repeat" role="status">
          {{ locale === "en-US" ? "Open a metered session and review repeated actions by turn. Unmetered sessions have no evidence." : "展开已计量会话，按轮次核对重复动作。没有计量记录时无法判断是否重复。" }}
        </p>
        <component
          v-if="data[view]"
          :is="panels[view]"
          :data="data[view] as any"
          :project="project"
          :focus-ref="focusRef"
          :related="data"
          @jump="jump"
          @meter="showMeter"
          @visible-refs="visibleSessions=$event"
          @refresh-handoff="refreshDecisions(data.sessions?.hub ? 'hub' : 'sessions')"
          @board="openBoard"
          @manage="manage"
          @open="go('workspace_open_pr', { url: $event })"
          @task="go('workspace_task', { request: $event })"
        />
        <div v-else-if="!errors[view] && !busy[view]" class="ws-blank">
          <GitPullRequest :size="26" /><strong>{{ tr('跨仓库查看开放 PR') }}</strong>
          <p>{{ tr(' 点击「读取 GitHub」，通过本机 GitHub CLI 查询当前账号，只读访问。 ') }}</p>
        </div>
      </div>
    </div>
  </main>
</template>

<style scoped>
.project-jumps { justify-content:flex-start; margin-top:18px; color:var(--wu-muted); }
.project-jumps button {overflow-wrap:anywhere; color:var(--wu-accent)}
@media(max-width:1020px) {
  .ws-grid {grid-template-columns: minmax(0, 1fr);}
  .ws-header {align-items:flex-start;flex-wrap:wrap}
}

.ws-options { position: relative; }
.ws-options .ws-option { position: absolute; top: calc(100% + 6px); right: 0; z-index: 8; white-space: nowrap; padding: 10px 16px; background: Canvas; color: CanvasText; box-shadow: 0 4px 16px #0002; }
</style>
