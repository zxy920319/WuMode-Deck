<script setup lang="ts">
import SessionPulse, { type Pulse } from "./SessionPulse.vue";
import ExecutionBudget from "./ExecutionBudget.vue";
import { useFeatureAccess } from "./catalogue";
const { allowed } = useFeatureAccess();
import { tr, displayMessage, language } from "./messages";
import RunExpectations, { type BoundRun,type Rules } from "./RunExpectations.vue";
import RepeatReview, { type Repeats } from "./RepeatReview.vue";
import TurnReview, { type Review } from "./TurnReview.vue";
import CacheTrend from "./CacheTrend.vue";
import { computed, nextTick, ref, onBeforeUnmount, watch } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { ChevronRight, FilePlus2, MonitorCog, ShieldCheck } from "@lucide/vue";
type Metrics = Record<
  "input" | "cached" | "uncached" | "output" | "reasoning" | "total" | "net",
  number | null
>;
type Row = Metrics & {
  id: string;
  turn: number;
  at: string;
  model: string;
  tools: string[];
  failures: number;
  issue: string;
  category: string;
  manual: boolean;
  advice?: string;
  basis?: string;
  confidence?: number;
};
type Tracking = {
  active: boolean;
  disconnected?: boolean;
  session: string;
  version: number;
  grant: number;
  started: number;
  checked: number;
  updated: number;
  event?: string;
  from: number;
  pending: boolean;
  responses: number;
  added: number | null;
  tests: number;
  testTokens: number | null;
  failedTurns: number[];
};
type SourceInfo = { version?:string;at?:string;responses:number;cumulative:number;timed:number;models:{model:string;rows:number;known:number;total:number|null}[] };
type Capability = {tool:string;version?:string;status:string;checked:number};
const capabilities=ref<Capability[]>([]);
type DshSnapshot = Pick<SourceInfo,"models"|"responses"> & {
  known:number; unattributed:number; atMs:number|null;
  totals:{input:number|null;output:number|null;total:number|null};
};
const dsh = ref<DshSnapshot>();
const readingDsh = ref(false);
const dshFailed = ref(false);
let selection = 0;
function dismissDsh(){
  selection++;
  dsh.value = undefined;
  dshFailed.value = false;
  readingDsh.value = false;
}
async function inspectDsh(){
  if (readingDsh.value) return;
  dismissDsh();
  const ticket = selection;
  readingDsh.value = true;
  try {
    const row = await request<DshSnapshot | null>("dsh_snapshot");
    if (ticket === selection && row) dsh.value = row;
  } catch {
    if (ticket === selection) dshFailed.value = true;
  } finally {
    if (ticket === selection) readingDsh.value = false;
  }
}
function hiddenDsh(){
  if (document.hidden) dismissDsh();
}
document.addEventListener("visibilitychange",hiddenDsh);
onBeforeUnmount(()=>{
  dismissDsh();
  document.removeEventListener("visibilitychange",hiddenDsh);
});
const inspecting=ref(false);
async function inspectSources(){
  capabilities.value=[]; inspecting.value=true;
  try {capabilities.value=await request<Capability[]>("sources");}
  catch {error.value="无法核对来源";}finally{inspecting.value=false;}
}
type Report = {
  pulse?: Pulse;
  sourceInfo?: SourceInfo;
  turnReview?: Review;
  repeats?: Repeats;
  tracking?: Tracking;
  session: string;
  version: number;
  rows: Row[];
  totals: Metrics;
  warnings: string[];
  complete: boolean;
  preview: string[];
};
type Item = {
  session: string;
  at: string;
  model: string;
  total: number | null;
};
const props = defineProps<{ session?: string; focusIds?:string[]; issueTurn?: number; run?: BoundRun; budgetRequest?: string; repository?: string }>();
const rules=ref<Rules>();
const emit = defineEmits<{ changed: [session: string] }>();
const data = ref<Report | null>(null),
  sessions = ref<Item[]>([]),
  busy = ref(""),
  message = ref(""),
  error = ref("");
const filter = ref<{ kind: "issue" | "category"; name: string }>(),
  expanded = ref(""),
  limit = ref(20),
  turn = ref("");
const issue = ref(""),
  category = ref(""),
  confirmForget = ref(false),
  consent = ref(false),
  previewIndex = ref(0);
const route = ref("ollama:11434"),
  model = ref("");
const categories = ["开发", "修复", "测试", "环境", "协作", "重试", "未归类"];
const metrics: [keyof Metrics, string][] = [
  ["input", "输入"],
  ["cached", "其中缓存"],
  ["uncached", "非缓存输入"],
  ["output", "输出"],
  ["reasoning", "其中推理"],
  ["net", "非缓存输入 + 输出"],
];
const tools: Record<string, string> = {
  shell: "命令",
  edit: "编辑",
  search: "搜索",
  read: "读取",
  agent: "委托",
  mcp: "MCP",
  other: "其他",
};
const fmt = (n: number | bigint | null | undefined) =>
  n == null ? "未知" : n.toLocaleString(language());
const stamp = (time?: string) =>
  !time
    ? "时间未知"
    : Number.isNaN(Date.parse(time))
      ? time
      : new Date(time).toLocaleString(language());
const rows = computed(() => data.value?.rows ?? []);
const tracking = ref<Tracking>();
const live = computed(() =>
  tracking.value?.active && tracking.value.session === data.value?.session
    ? tracking.value
    : undefined,
);
const recent = ref<"new" | "failed" | "">("");
const detail = ref<HTMLElement>();
const subset = ref<Set<string>>();
function focusResponses(ids: string[]) {
  clear();
  const verified=ids.filter(id=>rows.value.some(r=>r.id===id && r.turn));
  if (!verified.length) {
    message.value="缺少可核实的轮次，无法定位或分摊单次费用。";
    return;
  }
  subset.value = new Set(verified);
  if (verified.length===1) {
    select(visible.value[0]);
    void nextTick(()=>detail.value?.closest(".token-meter")?.querySelector<HTMLElement>('.tm-toggle[aria-expanded="true"]')?.focus());
  } else detail.value?.scrollIntoView?.({ block: "start" });
}
const clock = (ms: number) => new Date(ms).toLocaleTimeString(language());
function drill(which: "new" | "failed") {
  clear();
  recent.value = which;
  detail.value?.scrollIntoView?.({ block: "start" });
}
function groups(key: "issue" | "category") {
  const map = new Map<
    string,
    { name: string; known: bigint; count: number; missing: number }
  >();
  for (const r of rows.value) {
    const name = r[key] || "未归类";
    const item = map.get(name) ?? { name, known: 0n, count: 0, missing: 0 };
    item.count++;
    if (r.total == null) item.missing++;
    else item.known += BigInt(r.total);
    map.set(name, item);
  }
  return [...map.values()].sort((a, b) => Number(b.known - a.known));
}
const issues = computed(() => groups("issue")),
  activities = computed(() => groups("category"));
const unclassified = computed(() =>
  issues.value.find((i) => i.name === "未归类"),
);
const charts = computed(() => [
  {
    title: "问题 Top 10",
    key: "issue" as const,
    items: issues.value.slice(0, 10),
  },
  { title: "活动分布", key: "category" as const, items: activities.value },
]);
const balanced = computed(
  () =>
    data.value?.totals.total != null &&
    [issues.value, activities.value].every(
      (list) =>
        list.every((g) => !g.missing) &&
        list.reduce((sum, g) => sum + g.known, 0n) ===
          BigInt(data.value!.totals.total!),
    ),
);
const visible = computed(() =>
  rows.value.filter(
    (r, index) =>
      (!subset.value || subset.value.has(r.id)) &&
      (!recent.value ||
        !live.value ||
        (index >= live.value.from &&
          (recent.value === "new" || r.failures > 0))) &&
      (!filter.value ||
        (r[filter.value.kind] || "未归类") === filter.value.name) &&
      (!turn.value || String(r.turn) === turn.value),
  ),
);
const turns = computed(() => [...new Set(rows.value.map((r) => r.turn))]);
const endpoint = computed(() => {
  const [protocol, port] = route.value.split(":");
  return { protocol, port: Number(port) };
});
watch([route, model], () => (consent.value = false));
function clear() {
  subset.value = undefined;
  recent.value = "";
  expanded.value = turn.value = "";
  filter.value = undefined;
  limit.value = 20;
  previewIndex.value = 0;
  consent.value = confirmForget.value = false;
}
function pick(kind: "issue" | "category", name: string) {
  clear();
  filter.value = { kind, name };
}
function select(r: Row) {
  expanded.value = expanded.value === r.id ? "" : r.id;
  issue.value = r.issue || "未归类";
  category.value = r.category || "未归类";
}
const validIssue = computed(
  () => issue.value.trim().length > 0 && [...issue.value.trim()].length <= 48,
);
const request = <T,>(action: string, fields: object = {}) =>
  invoke<T>("token_meter", { request: { action, ...fields } });
let generation = 0,
  disposed = false;
let polling = false;
const timer = setInterval(async () => {
  if (
    disposed ||
    polling ||
    busy.value ||
    !tracking.value?.active ||
    document.hidden
  )
    return;
  polling = true;
  const seq = generation;
  try {
    const state = await request<Tracking>("track_status");
    if (disposed || generation !== seq) return;
    if (
      state.active &&
      state.session === data.value?.session &&
      state.version !== data.value.version
    ) {
      const report = await request<Report | null>("read", {
        session: state.session,
      });
      if (disposed || generation !== seq) return;
      data.value = report;
      tracking.value = report?.tracking;
      consent.value = confirmForget.value = false;
      previewIndex.value = 0;
    } else {
      tracking.value = state;
      if (!state.active) recent.value = "";
    }
  } catch {
    if (generation === seq && !disposed)
      error.value = "未能确认跟踪状态，请重读本机统计。";
  } finally {
    polling = false;
  }
}, 2000);
async function stopTracking() {
  if (!tracking.value?.active || busy.value) return;
  const seq = ++generation;
  busy.value = "track_stop";
  try {
    const current = live.value?.session;
    const result = await request<Tracking>("track_stop", {
      grant: tracking.value.grant,
    });
    if (disposed || seq !== generation) return;
    tracking.value = result;
    recent.value = "";
    message.value = "已停止跟踪，已保存的用量仍可查看。";
    error.value = "";
    // The worker may have committed between the last UI poll and stop.
    if (current) {
      try {
        const saved = await request<Report | null>("read", {
          session: current,
        });
        if (!disposed && generation === seq) {
          data.value = saved;
          clear();
        }
      } catch {
        if (!disposed && generation === seq)
          error.value = "已停止跟踪，未能刷新最后一份统计。";
      }
    }
  } catch {
    if (!disposed && seq === generation)
      error.value = "未能确认停止，请重读本机统计。";
  } finally {
    if (seq === generation) busy.value = "";
  }
}
async function cancel() {
  if (busy.value !== "analyze" || !data.value) return;
  const snapshot = data.value.session;
  busy.value = "cancel";
  try {
    await request("cancel", { session: snapshot });
  } catch {
    if (!disposed && snapshot === data.value?.session)
      error.value = "未能确认取消，请重新读取记录核对。";
  }
}
async function load(action: string, params: object = {}) {
  if (busy.value && action !== "read") return;
  const seq = ++generation;
  const previous = data.value;
  const fields =
    previous && ["correct", "forget", "analyze"].includes(action)
      ? { session: previous.session, version: previous.version }
      : {};
  busy.value = action;
  message.value = error.value = "";
  consent.value = false;
  if (action === "read") {
    data.value = null;
    clear();
  }
  try {
    const result = await request<Report | null>(action, {
      ...fields,
      ...params,
    });
    if (disposed || generation !== seq) return;
    if (action === "forget") {
      if (live.value) tracking.value = undefined;
      data.value = null;
      message.value = "已移除这份本机统计。";
      clear();
    } else if (result) {
      data.value = result;
      tracking.value = result.tracking;
      clear();
      if (action === "read" && props.focusIds?.length && result.session===props.session) {
        focusResponses(props.focusIds);
      } else if (action === "read" && props.issueTurn && result.session === props.session) {
        const match = [...result.rows].reverse().find(r =>
          r.turn === props.issueTurn && r.issue?.trim() && r.issue !== "未归类");
        if (match) {
          turn.value = String(match.turn);
          limit.value = Math.max(limit.value, visible.value.findIndex(r=>r.id===match.id) + 1);
          select(match);
          await nextTick();
          if (disposed || generation !== seq) return;
          detail.value?.closest(".token-meter")?.querySelector<HTMLElement>('.tm-toggle[aria-expanded="true"]')?.focus();
        } else message.value = "原问题或轮次已变化，请核对最新记录。";
      }
      if (action === "correct") message.value = "已保存修正。";
      if (action === "analyze")
        message.value = "已更新问题归类，保留所有人工修正。";
    } else if (action !== "read") message.value = "未更改原统计。";
    if (action !== "read" && (result || action === "forget"))
      emit("changed", result?.session ?? previous?.session ?? "");
  } catch (e) {
    if (generation !== seq || disposed) return;
    error.value =
      typeof e === "string" && e.length < 180
        ? e
        : "操作未完成，请核对来源和本机授权。";
  } finally {
    if (generation === seq && !disposed) {
      busy.value = "";
      try {
        const items = await request<Item[]>("list");
        if (generation === seq && !disposed)
          sessions.value = Array.isArray(items) ? items : [];
      } catch {
        if (generation === seq && !disposed) sessions.value = [];
      }
    }
  }
}
watch(()=>props.focusIds,ids=>{
  if(ids?.length && props.session && data.value?.session===props.session)focusResponses(ids);
});
watch(
  () => props.session,
  (s) => {
    dismissDsh();
    if (busy.value === "analyze") void cancel();
    void load("read", s ? { session: s } : {});
  },
  { immediate: true },
);
onBeforeUnmount(() => {
  clearInterval(timer);
  disposed = true;
  generation++;
  if (busy.value === "analyze") void cancel();
});
const analyze = () => {
  if (consent.value && model.value.trim() && data.value?.preview.length)
    void load("analyze", {
      previewConfirmed: true,
      endpoint: endpoint.value,
      model: model.value.trim(),
    });
};
</script>
<template>
  <div class="token-meter">
    <div class="tm-line tm-title">
      <div>
        <h2>{{ tr('Token 用量') }}</h2>
        <p>{{ tr('开始跟踪会自动统计本机最近更新的一个 Codex 会话。关窗后继续，停止或退出后结束。') }}</p>
      </div>
      <div class="tm-actions">
        <select
          v-if="sessions.length"
          :aria-label="tr('本机用量记录')"
          :value="data?.session ?? ''"
          :disabled="!!busy"
          @change="
            load('read', {
              session: ($event.target as HTMLSelectElement).value,
            })
          "
        >
          <option value="" disabled>{{ tr('选择已导入记录') }}</option>
          <option v-for="s in sessions" :key="s.session" :value="s.session">
            {{ displayMessage(stamp(s.at)) }} · {{ s.model || tr('模型未知') }} ·
            {{ fmt(s.total) }} · {{ s.session.slice(0, 8) }}
          </option>
        </select>
        <button
          v-if="!tracking?.active"
          :disabled="!!busy"
          @click="load('import')"
        >
          <FilePlus2 />{{ tr('选择或更新文件 ') }}</button>
        <button
          v-if="!tracking?.active"
          class="primary"
          :disabled="!!busy"
          @click="load('track_start', { latest: true })"
        >{{ tr(' 开始跟踪 ') }}</button>
        <button v-else :disabled="!!busy" @click="stopTracking">{{ tr(' 停止跟踪 ') }}</button>
      </div>
    </div>
    <details class="tm-sources" @toggle="!($event.target as HTMLDetailsElement).open && dismissDsh()">
      <summary>{{tr('计量来源与限制')}}</summary>
      <button v-if="!tracking?.active" :disabled="!!busy" @click="load('track_start')">{{tr('手动选择其他会话跟踪')}}</button>
      <p>{{tr('本机命令只用于核对安装。活动、心跳和时长不提供 Token，也不授予暂停权限。请到工具实例核对受管执行。')}}</p>
      <button type="button" :disabled="inspecting" @click="inspectSources">{{tr('核对本机工具')}}</button>
      <p v-for="s in capabilities" :key="s.tool">{{s.tool}} · {{s.version || tr('版本未知')}} · {{tr(s.status)}} · {{new Date(s.checked*1000).toLocaleString(language())}}</p>
      <p>{{tr('Codex 支持跟踪。DSH 仅读取所选 v4 文件的已记录响应，关闭此栏即清除快照。')}}</p>
      <button type="button" data-dsh-select :disabled="readingDsh || !!busy" @click="inspectDsh">
        {{ tr('选择 DSH 用量快照') }}
      </button>
      <button v-if="dsh || readingDsh" type="button" data-dsh-dismiss @click="dismissDsh">{{ tr('清除快照') }}</button>
      <p v-if="dshFailed" role="alert">{{ tr('请重新选择完整的本机 session.v4.jsonl.zstd 文件。') }}</p>
      <section v-if="dsh" data-dsh-summary aria-live="polite">
        <b>DSH · session.v4 · {{ dsh.atMs ? new Date(dsh.atMs).toLocaleString(language()) : tr('未知') }}</b>
        <p>{{tr('已计量 {0} / {1} 个响应 · 无法归属 {2}', dsh.known,dsh.responses,dsh.unattributed)}}</p>
        <p v-for="m in dsh.models" :key="m.model">{{m.model}} · {{m.known}} / {{m.rows}} · {{fmt(m.total)}} Token</p>
        <p>{{tr('输入 {0} · 输出 {1} · 合计 {2} Token',fmt(dsh.totals.input),fmt(dsh.totals.output),fmt(dsh.totals.total))}}</p>
        <p>{{tr('缓存与父子关系未知。仅限本机，不与 Codex 合并，不代表实时状态或控制权限。')}}</p>
      </section>
      <template v-if="data?.sourceInfo">
        <b>Codex {{data.sourceInfo.version || tr('版本未知')}} · token_count · {{live ? tr('跟踪中') : tr('已保存快照')}}</b>
        <p>{{tr('仅所选文件。新增原生事件后更新，输入已含缓存读取。缓存写入、父子包含关系和控制能力未核实。')}}</p>
        <p>{{tr('单次计数 {0} · 累计位置 {1} · 有时间戳 {2}',data.sourceInfo.responses,data.sourceInfo.cumulative,data.sourceInfo.timed)}} · {{data.sourceInfo.at ? stamp(data.sourceInfo.at) : '—'}}</p>
        <p v-for="m in data.sourceInfo.models" :key="m.model">{{m.model}} · {{m.known}} / {{m.rows}} · {{fmt(m.total)}} Token</p>
      </template>
    </details>
    <ExecutionBudget v-if="allowed('budget')" :key="JSON.stringify([repository,budgetRequest,run?.request])" :repository="repository" :request="budgetRequest || run?.request" :reveal="budgetRequest !== undefined" />
    <p v-if="error" class="tm-error" role="alert">{{ displayMessage(error) }}</p>
    <p v-if="tracking?.disconnected" class="tm-warning">{{ tr(' 跟踪已中断，仅显示上次保存的记录。请核对来源并重新选择文件。 ') }}</p>
    <div v-if="tracking?.active && !live" class="tm-line tm-warning">{{ tr(' 正在跟踪另一会话 · ') }}{{ tracking.session.slice(0, 8) }}
      <button
        :disabled="!!busy"
        @click="load('read', { session: tracking.session })"
      >{{ tr(' 查看跟踪 ') }}</button>
    </div>
    <p v-if="busy || message" role="status">
      {{ busy === "analyze" ? tr('正在本机分析，统计仍可查看…') : busy === "cancel" ? tr('正在取消分析…') : busy ? tr('正在读取…') : displayMessage(message) }}
    </p>
    <p v-if="!data && !busy" class="tm-empty">{{ tr(' 点击「开始跟踪」查看用量和每轮明细，无需启动模型。 ') }}</p>
    <template v-if="data">
      <section v-if="live" class="tm-live" :aria-label="tr('本次跟踪')">
        <div class="tm-line">
          <strong>{{ tr('跟踪中 · 自 {0} 起', clock(live.started)) }}</strong>
          <small
            >{{ tr('上次检查 {0} · 数据更新 {1}', clock(live.checked), clock(live.updated)) }}</small
          >
        </div>
        <div class="tm-actions">
          <button
            :disabled="!live.responses"
            :aria-pressed="recent === 'new'"
            @click="drill('new')"
          >{{ tr(' 新增 {0} · {1} 个响应 ', live.responses ? fmt(live.added) + " Token" : tr('待计量'), live.responses) }}</button>
          <button
            :disabled="!live.failedTurns.length"
            :aria-pressed="recent === 'failed'"
            @click="drill('failed')"
          >{{ tr(' 明确失败 · {0} 轮 ', live.failedTurns.length) }}</button>
          <span
            >{{ tr('已标测试相关 · {0}', live.tests ? fmt(live.testTokens) + " Token" : tr('尚未识别')) }}</span
          >
        </div>
        <p>{{ tr(' 最后事件 {0} · {1}关窗后继续，退出应用后结束。 ', displayMessage(stamp(live.event)), live.pending ? tr('有新活动或未完整记录，等待计量。') : "") }}</p>
      </section>
      <div class="tm-report">
        <div class="tm-amount">
          <p>{{ tr('总量 · 含缓存') }}</p>
          <strong>{{ fmt(data.totals.total) }}</strong>
          <p>{{ tr('{0} 个响应 · {1} 轮', rows.length, turns.length) }}</p>
        </div>
        <dl>
          <div v-for="[key, name] in metrics" :key="key">
            <dt>{{ tr(name) }}</dt>
            <dd>{{ fmt(data.totals[key]) }}</dd>
          </div>
        </dl>
      </div>
      <p class="tm-meta" data-accounting>
        {{ tr('输入 {0} 已含缓存读取 {1}，加输出 {2} 共 {3} Token。',fmt(data.totals.input),fmt(data.totals.cached),fmt(data.totals.output),fmt(data.totals.total)) }}
        {{ tr('非缓存输入加输出为 {0}，用于观察未复用的用量。缓存另列的来源需先统一口径。没有可核实的价格，无法确定账单。',fmt(data.totals.net)) }}
      </p>
      <RunExpectations v-if="run && session===data.session" :run="run" @update="rules=$event"/>
      <SessionPulse v-if="data.pulse" :pulse="data.pulse" :key="data.session" drill @focus="focusResponses" />
      <RepeatReview :restricted="!!run && session===data.session && (!rules?.rules.allowsLocal || rules.effective.test?.value==='full')" v-if="data.repeats" :key="data.session" :review="data.repeats" :subset="subset" @focus="focusResponses" />
      <TurnReview v-if="data.turnReview" :review="data.turnReview" :subset="subset" @focus="focusResponses" />
      <CacheTrend :key="data.session" :session="data.session" :version="data.version" :models="[...new Set(rows.map(r => r.model))]" @focus="focusResponses" />
      <p class="tm-meta">
        {{ tr('{0} — {1} · 本机记录 {2} · {3} · {4}', displayMessage(stamp(rows[0]?.at)), displayMessage(stamp(rows.at(-1)?.at)), data.session.slice(0, 12), data.complete ? tr('计量完整') : tr('部分计量'), balanced ? tr('两维度与总量一致') : tr('部分数据未知或尚未对账')) }}
      </p>
      <details v-if="data.warnings.length" class="tm-warning" open>
        <summary>{{ tr('{0} 条数据提示', data.warnings.length) }}</summary>
        <p v-for="(w, i) in data.warnings.slice(0, 10)" :key="i">{{ displayMessage(w) }}</p>
        <details v-if="data.warnings.length > 10">
          <summary>{{ tr('其余提示') }}</summary>
          <p v-for="(w, i) in data.warnings.slice(10)" :key="i">{{ displayMessage(w) }}</p>
        </details>
      </details>
      <div class="tm-charts">
        <div v-for="chart in charts" :key="chart.key" class="tm-chart">
          <h3>{{ displayMessage(chart.title) }}</h3>
          <button
            v-for="g in chart.items"
            :key="g.name"
            class="tm-bar"
            :aria-pressed="
              filter?.kind === chart.key && filter?.name === g.name
            "
            @click="pick(chart.key, g.name)"
          >
            <span
              >{{ chart.key === 'category' || g.name === '未归类' ? displayMessage(g.name) : g.name }} <small>{{ tr('{0} 个响应', g.count) }}</small></span
            ><b>{{ g.missing === g.count ? tr('未知') : fmt(g.known) + (g.missing ? tr(' · 部分') : "") }}</b>
            <i
              :style="{
                width:
                  (100 * Number(g.known)) /
                    Math.max(1, Number(chart.items[0].known)) +
                  '%',
              }"
            ></i>
          </button>
          <p v-if="!chart.items.length">{{ tr('暂时没有可归类的响应。') }}</p>
        </div>
      </div>
      <details v-if="!tracking?.active" class="tm-model">
        <summary>
          <MonitorCog />{{ tr('本地模型分析 ') }}<small>{{ tr('可选 · 只发送脱敏摘要') }}</small>
        </summary>
        <p>{{ tr(' 按匿名序号、轮次、工具计数和 Token 分段推断。模型看不到对话或问题名称，跨段归类请人工复核。仅连接下面的本机地址，请确认服务不会转发请求。 ') }}</p>
        <div class="tm-actions">
          <select :aria-label="tr('本机模型服务')" v-model="route" :disabled="!!busy">
            <option value="ollama:11434">Ollama · 127.0.0.1:11434</option>
            <option
              v-for="p in [1234, 8080, 11434]"
              :key="p"
              :value="'compatible:' + p"
            >{{ tr(' 兼容接口 · 127.0.0.1:{0}', p) }}
            </option>
          </select>
          <input
            v-model="model"
            :disabled="!!busy"
            :aria-label="tr('本机模型名称')"
            :placeholder="tr('已安装的本机模型名称')"
            maxlength="200"
            autocomplete="off"
          />
        </div>
        <template v-if="data.preview.length">
          <div class="tm-line">
            <b>{{ tr('发送预览 · {0} / {1}', previewIndex + 1, data.preview.length) }}</b>
            <div class="tm-actions">
              <button :disabled="previewIndex === 0" @click="previewIndex--">{{ tr(' 上一段') }}</button
              ><button
                :disabled="previewIndex + 1 >= data.preview.length"
                @click="previewIndex++"
              >{{ tr(' 下一段 ') }}</button>
            </div>
          </div>
          <pre>{{ data.preview[previewIndex] }}</pre>
          <div class="tm-line">
            <label
              ><input
                type="checkbox"
                v-model="consent"
                :disabled="!!busy"
              />{{ tr('仅本次允许发送以上 ') }}{{ data.preview.length }}{{ tr(' 段摘要给所选本机模型') }}</label
            >
            <button
              v-if="busy === 'analyze' || busy === 'cancel'"
              class="outline"
              :disabled="busy === 'cancel'"
              @click="cancel"
            >{{ tr(' 取消分析 ') }}</button>
            <button
              v-else
              class="primary"
              :disabled="
                !!busy || !!tracking?.active || !consent || !model.trim()
              "
              @click="analyze"
            >
              <ShieldCheck />{{ tr('开始本机分析 ') }}</button>
          </div>
        </template>
        <p v-else>{{ tr('没有可供分析的响应。') }}</p>
      </details>
      <div class="tm-line">
        <h3 ref="detail">{{ tr('响应明细 · {0}', visible.length) }}</h3>
        <div class="tm-actions">
          <button v-if="unclassified" @click="pick('issue', '未归类')">{{ tr(' 未归类 {0}', unclassified.count) }}
          </button>
          <select
            v-model="turn"
            :aria-label="tr('查看轮次')"
            @change="
              limit = 20;
              expanded = '';
            "
          >
            <option value="">{{ tr('全部轮次') }}</option>
            <option v-for="t in turns" :key="t" :value="String(t)">{{ tr(' 第 {0} 轮 ', t) }}</option>
          </select>
          <button v-if="filter || turn || recent || subset" @click="clear">{{ tr(' 清除筛选{0} {1}', filter ? " · " + (filter.kind === "category" || filter.name === "未归类" ? displayMessage(filter.name) : filter.name) : "", recent === "failed" ? tr(' · 新增失败响应') : recent ? tr(' · 本次新增') : "") }}
          </button>
        </div>
      </div>
      <div v-for="r in visible.slice(0, limit)" :key="r.id" class="tm-row">
        <button
          class="tm-toggle"
          :aria-expanded="expanded === r.id"
          @click="select(r)"
        >
          <ChevronRight /><span
            >{{ tr('第 {0} 轮 · {1}', r.turn, r.issue && r.issue !== '未归类' ? r.issue : tr('未归类')) }}<small
              >{{ displayMessage(stamp(r.at)) }} · {{ r.model || tr('模型未知') }} ·
              {{ displayMessage(r.category) || tr('未归类') }}{{ r.manual ? tr(' · 已修正') : "" }}</small
            ><small v-if="r.failures" class="tm-error"
              >{{ tr('失败 {0} 次', fmt(r.failures)) }}</small
            ></span
          ><b>{{ fmt(r.total) }} Token</b>
        </button>
        <div v-if="expanded === r.id" class="tm-detail">
          <p>{{ tr(' 响应 {0} · 失败 {1} 次 · {2}', r.id, fmt(r.failures), r.tools.map((t) => displayMessage(tools[t] ?? "其他")).join("、") || tr('无工具记录')) }}
          </p>
          <p>
            {{
              metrics.map(([k, label]) => displayMessage(label) + " " + fmt(r[k])).join(" · ")
            }}
          </p>
          <div v-if="subset" class="tm-evidence">
            <p>{{ tr('响应缓存读取 {0} / 输入 {1}。用量不能分摊到单次操作。',fmt(r.cached),fmt(r.input)) }}</p>
            <template v-for="delta in data.turnReview?.items.filter(t=>t.ids.includes(r.id))" :key="delta.metric">
              <p>{{ tr('本轮{0} {1} · 同模型基线 {2} · 增量 {3}',tr(delta.metric==='uncached'?'非缓存输入':'输出'),fmt(delta.current),fmt(delta.baseline),fmt(delta.delta)) }}</p>
            </template>
            <p v-if="!data.turnReview?.items.some(t=>t.ids.includes(r.id))">{{ tr('缺少同模型可比轮次，无法核对增量。') }}</p>
          </div>
          <p v-if="r.basis">
            {{ displayMessage(r.basis) }}<template v-if="r.confidence != null">{{ tr(' · 置信度 {0}%', Math.round(r.confidence * 100)) }}</template
            >
          </p>
          <p v-if="r.advice">{{ displayMessage(r.advice) }}</p>
          <div class="tm-actions">
            <input
              v-model="issue"
              maxlength="48"
              :aria-label="tr('修正问题')"
              :placeholder="tr('输入问题名称')"
              :disabled="!!busy"
            />
            <select :aria-label="tr('修正活动')" v-model="category" :disabled="!!busy">
              <option :value="c" v-for="c in categories" :key="c">{{ displayMessage(c) }}</option>
            </select>
            <button
              class="outline"
              :disabled="!!busy || !validIssue"
              @click="
                load('correct', { id: r.id, issue: issue.trim(), category })
              "
            >{{ tr(' 保存修正 ') }}</button>
          </div>
          <details v-if="r.advice" class="tm-handoff">
            <summary>{{ tr('预览复盘建议') }}</summary>
            <p>{{ tr('核对后可手动带到 Idea 或 Memory。不会自动发送或保存。') }}</p>
            <textarea
              :aria-label="tr('脱敏复盘建议')"
              readonly
              rows="3"
              :value="[r.basis, r.advice].filter(Boolean).join('\n')"
              @focus="($event.target as HTMLTextAreaElement).select()"
            />
          </details>
        </div>
      </div>
      <button v-if="limit < visible.length" @click="limit += 20">{{ tr(' 再显示 20 个响应 ') }}</button>
      <p v-if="!visible.length">{{ tr('当前筛选没有响应。') }}</p>
      <div class="tm-actions tm-footer">
        <button
          :disabled="!!busy"
          @click="load('read', { session: data.session })"
        >{{ tr(' 重读本机统计 ') }}</button>
        <button
          :disabled="!!busy || !!tracking?.active"
          @click="load('rebuild')"
        >{{ tr(' 重新选文件并重建 ') }}</button>
        <button
          v-if="!confirmForget"
          :disabled="!!busy"
          @click="confirmForget = true"
        >{{ tr(' 移除本机记录 ') }}</button>
        <template v-else>
          <p>{{ tr('将移除本机统计和修正，源文件保留。') }}</p>
          <button class="tm-error" :disabled="!!busy" @click="load('forget')">{{ tr(' 确认移除 ') }}</button>
          <button :disabled="!!busy" @click="confirmForget = false">{{ tr(' 取消 ') }}</button>
        </template>
      </div>
    </template>
  </div>
</template>
<style scoped>
.token-meter {
  min-width: 0;
  line-height: 1.55;
  font-size: 14px;
  overflow-wrap: anywhere;
  --border: 1px solid var(--wu-divider, #e4dfed);
}
.tm-title {
  margin-bottom: 16px;
}
.token-meter h3 {
  margin: 0 0 9px;
  font-size: 15px;
}
.token-meter p {
  margin: 5px 0;
  color: var(--wu-muted);
  font-size: 13px;
}
.token-meter small {
  display: block;
  color: var(--wu-muted);
  padding: 0;
  font-weight: 400;
  font-size: 12px;
}
.token-meter button {
  font-size: 13px;
  padding: 7px 10px;
}
.token-meter select,
.token-meter input:not([type="checkbox"]),
.token-meter textarea {
  padding: 7px 9px;
  min-width: 0;
  max-width: 100%;
  border: var(--border);
  border-radius: 8px;
  color: inherit;
  background: white;
  font-size: 13px;
}
.token-meter select {
  max-width: min(100%, 360px);
}
.token-meter summary {
  cursor: pointer;
  color: #543a87;
  font-weight: 600;
}
.tm-line,
.tm-actions {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
}
.tm-line {
  justify-content: space-between;
}
.tm-live {
  margin: 0 0 12px;
  padding: 14px 18px;
  border: 1px solid #b5d7cf;
  border-radius: 12px;
  background: #f4faf8;
  font-variant-numeric: tabular-nums;
}
.tm-live strong {
  color: #18584e;
}
.tm-live .tm-actions {
  margin: 8px 0;
}
.tm-live button[aria-pressed="true"] {
  background: #d6eee7;
}
.tm-report {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 16px;
  background: #f4f1fb;
  padding: 16px 20px;
  border-radius: 12px;
  font-variant-numeric: tabular-nums;
}
.tm-amount {
  flex: 1 1 175px;
}
.tm-amount strong {
  font-size: 28px;
  letter-spacing: -0.03em;
  color: #49307f;
  line-height: 1.2;
}
.tm-report dl {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  flex: 3 1 420px;
  min-width: 0;
  overflow-wrap: anywhere;
  gap: 10px;
  margin: 0;
}
.tm-report dl > div {
  display: flex;
  flex-direction: column;
  justify-content: space-between;
}
.tm-report dt {
  font-size: 12px;
  color: #665780;
}
.tm-report dd {
  font-weight: 600;
  margin: 0;
  font-size: 16px;
}
.token-meter p.tm-meta {
  margin: 10px 0 16px;
}
.tm-empty,
.tm-warning,
.tm-model,
.tm-chart {
  border: var(--border);
  border-radius: 10px;
  padding: 14px;
}
.tm-model,
.tm-warning {
  margin: 14px 0;
}
.tm-warning {
  background: #fffaef;
}
.token-meter .tm-error {
  color: #a03936;
}
.tm-charts {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(min(100%, 320px), 1fr));
  gap: 12px;
}
.tm-bar {
  position: relative;
  display: flex;
  width: 100%;
  justify-content: space-between;
  text-align: left;
  overflow: hidden;
  margin-top: 3px;
}
.tm-bar[aria-pressed="true"] {
  background: #efe8ff;
}
.tm-bar span {
  min-width: 0;
  color: #332949;
}
.tm-bar i {
  position: absolute;
  height: 3px;
  background: #8d72c7;
  left: 0;
  bottom: 0;
}
.tm-bar b,
.tm-toggle b {
  flex-shrink: 0;
  font-variant-numeric: tabular-nums;
}
.tm-model > summary {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
}
.tm-model[open] > summary {
  margin-bottom: 8px;
}
.tm-model label {
  margin: 0;
  flex: 1 1 240px;
  font-size: 13px;
}
.tm-model .tm-actions {
  margin: 8px 0;
}
.tm-model pre {
  white-space: pre-wrap;
  overflow-wrap: anywhere;
  max-height: 160px;
  overflow: auto;
  line-height: 1.6;
  font-size: 12px;
  background: #f6f5f9;
  padding: 10px;
  border-radius: 8px;
  margin: 0 0 10px;
}
.tm-row {
  border-top: var(--border);
}
.token-meter .tm-toggle {
  display: grid;
  grid-template-columns: 18px minmax(0, 1fr) auto;
  gap: 10px;
  width: 100%;
  text-align: left;
  padding: 11px 6px;
}
.tm-toggle[aria-expanded="true"] svg {
  transform: rotate(90deg);
}
.tm-toggle span {
  color: #292437;
}
.tm-detail {
  margin: 0 0 15px 32px;
  border-left: 3px solid #e6def5;
  padding: 0 12px;
}
.tm-detail .tm-actions,
.tm-handoff {
  margin-top: 10px;
}
.tm-handoff textarea {
  width: 100%;
  resize: vertical;
}
.tm-footer {
  margin: 16px 0;
  padding-top: 10px;
  border-top: var(--border);
}
</style>
