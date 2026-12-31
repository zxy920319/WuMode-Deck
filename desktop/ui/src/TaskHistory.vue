<script setup lang="ts">
import { tr, displayMessage, language } from "./messages";
import { inject,type Ref,ref, shallowRef, computed, nextTick, onMounted, onActivated, onDeactivated, watch } from "vue";
import Feedback from "./Feedback.vue";
import DevelopmentRun from "./DevelopmentRun.vue";
import { useDevelopment, runTool, toolNames } from "./development";
const dev = useDevelopment();
import AutoFinish, { type Choice } from "./AutoFinish.vue";
import CheckoutRemoval from "./CheckoutRemoval.vue";
import ExecutionContext from "./ExecutionContext.vue";
import DelegationReview from "./DelegationReview.vue";
import type { Review } from "./delegationReview";
import { needs, useTaskCounts } from "./taskCounts";
import { useTaskClock } from "./taskSnapshot";
import { restoreFocus } from "./focus";
import InstallCheck from "./InstallCheck.vue";
import Batch from "./Batch.vue";
import ExternalIndex from "./ExternalIndex.vue";
import ExplainScan from "./ExplainScan.vue";
import TicketReview from "./TicketReview.vue";
import LocalTask from "./LocalTask.vue";
import RelatedFeatures from "./RelatedFeatures.vue";
import { t, time as taskTime, useDiscovery } from "./discoveryState";
const local = useDiscovery();
const expanded = ref(false);
const localRowsShown = computed(() => expanded.value ? local.state.tasks : local.state.tasks.slice(0, 3));
function refreshLocal() {
  if (!local.state.loading && !local.state.busy) void local.load();
}
let suspended = false;
onDeactivated(() => { suspended = true; });
onActivated(() => {
  if (!suspended) return;
  suspended = false;
  refreshPage();
});
onMounted(refreshLocal);
function beginGitTask() {
  window.dispatchEvent(new CustomEvent("deck-go",{detail:"new-task"}));
}
import Schedule from "./Schedule.vue";
import { useInventory } from "./inventory";
const inventory = useInventory();
import { invoke } from "@tauri-apps/api/core";
import { receiptTrail } from "./receiptTrail";
import { ChevronRight, RefreshCw, Search } from "@lucide/vue";
defineProps<{ connected?: boolean }>();
const emit = defineEmits<{ settings: []; open: [cursor: number[]] }>();
const checkNames = {
  diff: "差异检查",
  build: "编译",
  unit: "单元测试",
  integration: "集成测试",
};
import { useFollowUps } from "./followUps";
const followUps = useFollowUps();
type Task = {
  review?: Review;
  completion?: Choice;
  change?: boolean;
  checks?: Record<keyof typeof checkNames, "NotRun" | "Passed"> | null;
  cursor: number[];
  project: string;
  ticket: string;
  request: string;
  tool: string;
  phase: string;
  checkout?: "reserved" | "released" | null;
  started: number;
  pending: number;
  events: [string, number, boolean][];
  text: boolean;
};
function sourceTrail(t:Task) {
  const r=receiptTrail(t);
  const en=language()==="en-US";
  return [
    r.received && (en?"Request recorded":"已登记请求"),
    r.started && (en?"Tool launched":"工具已启动"),
    r.finished && (en?"Turn ended":"本轮已结束"),
    r.hubConfirmed && (en?"Hub confirmed delivery":"Hub 已确认交付"),
    en?"Check acceptance on the original Hub ticket":"验收请查看 Hub 原工单",
  ].filter(Boolean).join(" · ");
}
function uncertain(t: Task) {
  return t.change && !t.checks && !["unknown", "cancelled"].includes(t.phase);
}
const checks = {
  diff: "已核对差异",
  build: "构建通过",
  unit: "单测通过",
  merged: "已合并",
};
const events: Record<string, string> = {
  ...checks,
  intent: "登记请求",
  approved: "批准执行",
  launch: "启动工具",
  result: "接收结果",
  exit_ok: "正常退出",
  apply_intent: "批准变更",
  verified_change: "验证变更",
  integration: "集成测试通过",
  acceptance: "本机验收",
  commit: "提交",
  pr: "已登记 PR",
  hub_confirmed: "Hub 已确认交付",
  stopped: "停止执行",
  uncertain: "状态待核实",
};
const phases: Record<string, string> = {
  ...checks,
  tested: "集成通过",
  accepted: "本机验收已记录",
  committed: "已提交",
  review: "待评审",
  intent: "已登记",
  approved: "已批准",
  started: "已启动",
  result: "已收到输出",
  proposed: "已生成结果",
  applying: "已登记变更",
  applied: "已应用",
  cancelled: "已取消",
  complete: "本机完成",
  unknown: "状态待核实",
};
const tasks = shallowRef<Task[]>([]),
  query = ref(""),
  tool = ref(""),
  filter = ref(""),
  page = ref(0);
const loading = ref(false),
  failed = ref(false);
const grants=inject<Ref<{hub:boolean}>|undefined>("deckGrants",undefined);
const online=computed(()=>hubConfigured.value&&(grants?.value.hub??true));
import { taskBreakdown } from "./attention";
const mobile = computed(() => !online.value ? [] : view.value === 0 ? dev.pending : dev.active);
const breakdown = computed(() => taskBreakdown(current.value ?? undefined,
  online.value && dev.checkedAt && !dev.error && !dev.busy ? dev.pending : undefined));
const historySearch = ref<HTMLInputElement>();
const previous = ref<HTMLButtonElement>();
const next = ref<HTMLButtonElement>();
function changePage(step: -1 | 1) {
  page.value += step;
  void restoreFocus(() => step > 0 ? previous.value : next.value);
}
const developmentError = computed(() => dev.rows.length
  ? tr('开发任务暂时无法核对，显示上次记录。请检查设备连接后刷新。')
  : tr('无法读取开发任务。请检查设备连接后刷新。'),
);
const historyPanel = ref<HTMLElement>();
const exactRequest = ref("");
const focusedRequest = ref("");
function showSessions() {
  window.dispatchEvent(new CustomEvent("deck-go",{detail:"sessions"}));
}
watch(query, value=>{ if (value!==exactRequest.value) exactRequest.value=""; });
const searchTerm = computed(() => query.value.trim().toLowerCase());
const hasFilters = computed(() => !!(searchTerm.value || tool.value || filter.value));
const includesTerm = (s?: string) => s?.toLowerCase().includes(searchTerm.value);
function resetHistory() {
  query.value = tool.value = filter.value = "";
  historySearch.value?.focus();
}
const matches = computed(() =>
  (online.value ? dev.rows : []).filter(
    (r) =>
      (!exactRequest.value || r.request===exactRequest.value) &&
      (!tool.value || tool.value === runTool(r)) &&
      (!filter.value ||
        (filter.value === "changes" && !!r.changes) ||
        (filter.value === "pending" && r.phase === "pending") ||
        (filter.value === "unknown" &&
          ["unknown", "failed"].includes(r.phase))) &&
      [
        r.title,
        r.key,
        r.ticket,
        r.branch,
        r.request,
        r.project,
        r.execution,
      ].some(includesTerm),
  ),
);
const filtered = computed(() =>
  tasks.value.filter(
    (t) =>
      (!exactRequest.value || t.request===exactRequest.value) &&
      (!tool.value || tool.value === t.tool.toLowerCase()) &&
      (!filter.value ||
        (filter.value === "changes"
          ? t.change
          : filter.value === "unknown"
            ? t.phase === "unknown" || uncertain(t)
            : filter.value === "pending"
              ? t.pending > 0
              : filter.value === "text"
                ? t.text
                : t.phase === filter.value)) &&
      [t.ticket, t.project, t.request].some(includesTerm),
  ),
);
watch([query, tool, filter], () => (page.value = 0));
let generation = 0;
async function refresh() {
  if (suspended) return;
  const turn = ++generation;
  loading.value = true;
  tasks.value = [];
  failed.value = false;
  page.value = 0;
  try {
    const rows = await invoke<Task[]>("recent_tasks");
    if (generation === turn) {
      tasks.value = rows;
      followUps.receipts = rows.filter(r=>r.request && r.events?.length).slice(0,10).map(r=>({
        request:r.request,tool:r.tool,delivered:!uncertain(r) && receiptTrail(r).delivered
      }));
    }
  } catch {
    if (generation === turn) failed.value = true;
  } finally {
    if (generation === turn) loading.value = false;
  }
}
watch(
  () =>
    [
      inventory.state.proposal?.phase,
      ...(inventory.state.batch ?? []).map((t) => t.card?.phase),
    ].join(","),
  () => void refresh(),
);
onMounted(refresh);
onMounted(() => { if (online.value) void dev.refresh(); else dev.clear(); });
const view = ref(0);
const historyHidden = () => view.value !== 2;
watch(view, (next) => {
  if (next === 3) void refresh();
});
function refreshPage() {
  if (view.value === 0) refreshLocal();
  if (view.value !== 3) {
    inventory.refresh(true);
    if (online.value) dev.refresh(true);
  }
  void refresh();
}
const localTask = ref<InstanceType<typeof LocalTask>>();
defineExpose({
  newTask(projectRoot?:number[]) { localTask.value?.start(projectRoot); },
  showView(index: 0 | 1) { view.value = index; },
  locate(request: string) {
    view.value = 2;
    tool.value = filter.value = "";
    page.value = 0;
    focusedRequest.value="";
    exactRequest.value = query.value = request;
  },
});
watch(
  () => dev.active.length,
  (count, old) => {
    if (
      view.value === 1 &&
      old > 0 &&
      !count &&
      dev.pending.length &&
      !visible.value?.length
    )
      view.value = 0;
  },
);
let ticks = 0;
const clock = useTaskClock(1000, undefined, () => {
  if (!suspended && online.value && ++ticks % 3 === 0 && view.value !== 3) void dev.refresh();
});
const { hubConfigured, current, localRows, label: sourceLabel, last, known } = useTaskCounts(clock);
const visible = computed(() => localRows(view.value === 0));
watch(online,enabled=>{
  if(!enabled){dev.clear(); if(view.value===3)view.value=2;}
  else { void inventory.refresh(true);void dev.refresh(true); }
});
watch([exactRequest, matches, filtered, loading, focusedRequest, ()=>dev.busy], async()=>{
  const id=exactRequest.value;
  if (!id || focusedRequest.value===id || view.value!==2 || loading.value || dev.busy) return;
  await nextTick();
  if (id!==exactRequest.value || view.value!==2) return;
  const rows = Array.from(historyPanel.value?.querySelectorAll<HTMLElement>("[data-run-request]") ?? [])
    .filter(r=>r.dataset.runRequest===id);
  if (rows.length!==1) return;
  const row=rows[0];
  const details=row.querySelector("details");
  if (details) details.open=true;
  row.focus();
  row.scrollIntoView?.({block:"center"});
  focusedRequest.value=id;
});
function locate(id: string) {
  const target = Array.from(
    document.querySelectorAll<HTMLElement>("[data-proposal-request]"),
  ).find((el) => el.dataset.proposalRequest === id);
  target?.scrollIntoView?.({ block: "center" });
  target?.focus();
}
</script>
<template>
  <main class="wu-page" data-ux="tasks">
    <div class="wu-wrap">
      <header>
        <div>
          <h1>{{ language()==="en-US" ? "Sessions and tasks" : "会话与任务" }}</h1>
          <span v-if="view === 2"
            >{{ hubConfigured ? tr('本机开发和受托任务各最近 100 条 · 回执送达不代表工单验收通过') : tr('本机历史记录 · 最近 100 条') }}</span
          >
        </div>
        <button class="primary" @click="beginGitTask">{{ language()==="en-US" ? "New task from Git" : "从 Git 仓库建任务" }}</button>
        <button
          class="outline"
          :disabled="loading || (view!==3 && dev.busy)"
          @click="refreshPage"
        >
          <RefreshCw />{{ loading || (view!==3 && dev.busy) ? tr('核对中…') : tr('刷新') }}
        </button>
      </header>
      <section v-if="view === 0" class="wu-panel local-copies" aria-labelledby="local-copies-title">
        <h2 id="local-copies-title">{{ t("本机任务", "Local tasks") }}</h2>
        <div v-if="local.state.readError" role="alert" class="wu-row">
          {{ local.state.readError }}
          <button class="wu-link" :disabled="local.state.loading" @click="refreshLocal">{{ t("重试", "Retry") }}</button>
        </div>
        <p v-else-if="!local.state.ready" class="wu-row" role="status">{{ t("正在读取本机任务…", "Loading local tasks…") }}</p>
        <p v-else-if="!localRowsShown.length" class="wu-row">{{ t("还没有从 Git 仓库创建任务。", "No tasks created from Git yet.") }}</p>
        <template v-else>
          <button v-for="row in localRowsShown" :key="row.branch" class="wu-row local-copy"
            :data-local-branch="row.branch" @click="local.showTask(row)">
            <span class="wu-grow"><strong>{{ row.title }}</strong>
              <small>{{ local.projectName(row) }} · {{ local.tool(row) }} · {{ taskTime(row.updated) }}</small>
            </span>
            <span>{{ local.status(row) }}</span><ChevronRight :size="16" />
          </button>
          <button v-if="local.state.tasks.length > 3" class="wu-link" :aria-expanded="expanded" @click="expanded = !expanded">
            {{ expanded ? t("收起列表", "Show fewer") : t("查看全部本机任务", "Show all local tasks") }}
          </button>
        </template>
      </section>
      <LocalTask ref="localTask" class="wu-sheet" :answers="tasks.filter((t) => t.text && !t.pending)" />
      <div class="wu-tabs" role="group" :aria-label="tr('任务状态')">
        <button
          v-for="(label, i) in online ? ['需处理', '进行中', '历史记录','委托核对'] : ['需处理', '进行中', '历史记录']"
          :key="i"
          :aria-pressed="view === i"
          @click="view = i"
        >
          {{ displayMessage(label) }}
          <span v-if="i < 2" class="source-count">{{ sourceLabel(i === 0) }}</span>
        </button>
      </div>
      <small v-if="view === 0" data-task-breakdown>
        {{ t("可在此处理","Review here") }} {{ breakdown.here }}
        <template v-if="online"> · {{ t("需回 Hub 答复","Reply in Hub") }} {{ breakdown.replies }}</template>
        · {{ t("同一请求也可能出现在会话和待办中，按请求核对一次。","Sessions and decisions may show the same request. Count it once.") }}
      </small>
      <div v-if="last || (view < 2 && !current) || (online && dev.error)" class="source-retry" role="status">
        <span>{{ last }}</span>
        <button v-if="view < 2 && !current" class="wu-link" @click="inventory.refresh(true)">{{ tr('重新读取本机记录') }}</button>
        <button v-if="online && dev.error" class="wu-link" :disabled="dev.busy" @click="dev.refresh(true)">{{ tr('仅重试 Hub 任务') }}</button>
      </div>
      <DelegationReview v-if="online && view===3" :rows="tasks" :labels="phases" :loading="loading" :failed="failed" />
      <p v-else-if="hubConfigured&&!online" role="status">{{language()==='en-US'?'Hub offline. Local tasks are still available.':'Hub 已离线，本机任务仍可使用。'}}</p>
      <Feedback v-else-if="hubConfigured && view !== 2 && (!connected || inventory.state.paused)"
        class="task-feedback" tone="warning"
        :title="inventory.state.paused ? tr('已暂停接收新任务') : tr('尚未确认 Hub 连接')"
        :detail="dev.error ? developmentError : tr('这里只显示本机任务。请在设备连接页核对接收状态。')">
        <button @click="emit('settings')">{{ tr('检查设备连接') }}</button>
      </Feedback>
      <Feedback v-else-if="online && dev.error" class="task-feedback" tone="info"
        :title="developmentError" />
      <div v-if="view < 2" class="wu-panel task-list">
        <DevelopmentRun v-for="r in mobile" :key="r.request" :run="r" />
        <div v-if="view === 0 && dev.active.length" class="wu-row">
          <button class="wu-link" @click="view = 1">{{ tr(' 查看正在执行的 {0} 项开发任务 → ', dev.active.length) }}</button>
        </div>

        <div v-if="!current" class="wu-row">{{ tr(' 本机任务记录暂时无法核对，请点击「刷新」。 ') }}</div>
        <div
          v-else-if="
            !visible?.length &&
            !mobile.length &&
            !dev.active.length &&
            (!online || known)
          "
          class="wu-row"
        >
          {{ view ? tr('当前没有正在进行的本机任务') : tr('当前没有需要处理的本机任务') }}
        </div>
        <div
          v-if="
            view === 0 &&
            !mobile.length &&
            !dev.active.length &&
            dev.rows.some((r) => r.phase === 'done')
          "
          class="wu-row"
        >
          <button class="wu-link" @click="view = 2">{{ tr(' 查看已关票的开发任务 → ') }}</button>
        </div>
        <div v-for="[id, phase] in visible" :key="id" class="wu-row">
          <div class="wu-grow">
            <b>{{ phase === "change_review" ? tr('检查文件变更') : phase === "review" ? tr('核对本机请求') : needs(phase) ? tr('核对执行状态') : tr('正在处理') }}</b>
            <p>{{ id }}</p>
          </div>
          <button class="wu-link" @click="locate(id)">{{ tr('查看任务') }}</button>
        </div>
      </div>
      <Batch v-if="online&&inventory.state.batch?.length" />
      <details class="wu-sheet">
        <summary>{{ tr('更多任务工具') }}</summary>
        <InstallCheck />
        <Schedule v-if="!inventory.state.batch?.length" />
      </details>
      <ExternalIndex />
      <ExplainScan data-review-settings review />
      <TicketReview />
      <section v-show="view === 2" ref="historyPanel" class="history">
        <button class="wu-link" @click="showSessions">{{ tr('查看本机执行与外部观察') }}</button>
        <div class="tools">
          <div class="search">
            <Search /><input
              ref="historySearch"
              data-filter
              type="search"
              :aria-label="tr('搜索开发和受托任务')"
              v-model="query"
              :placeholder="tr('标题、工单号或请求 ID')"
            />
          </div>
          <select :aria-label="tr('工具')" v-model="tool">
            <option value="">{{ tr('全部工具') }}</option>
            <option v-for="(label, id) in toolNames" :key="id" :value="id">
              {{ label }}
            </option>
          </select>
          <select :aria-label="tr('记录筛选')" v-model="filter">
            <option value="">{{ tr('全部记录') }}</option>
            <option value="changes">{{ tr('受托变更') }}</option>
            <option value="pending">{{ tr('回执待同步') }}</option>
            <option value="text">{{ tr('有文本结果') }}</option>
            <option value="cancelled">{{ tr('已取消') }}</option>
            <option value="unknown">{{ tr('状态待核实') }}</option>
          </select>
          <button v-if="hasFilters" data-reset-history class="wu-link" @click="resetHistory">{{ tr('清除筛选') }}</button>
          <span v-if="!loading && !failed && (!online || known)" role="status">{{ tr('共 {0} 条', filtered.length + matches.length) }}</span>
        </div>
        <p
          class="meta"
          role="status"
          v-if="loading || failed || ((!online || known) && !filtered.length && !matches.length)"
        >
          {{ loading ? tr('正在读取本机记录…') : failed ? tr('无法读取受托任务，请刷新重试。') : hasFilters ? tr('没有匹配的记录') : tr('暂无本机任务记录') }}
        </p>
        <DevelopmentRun v-for="r in matches" :key="r.request" v-memo="[r]" :run="r" />
        <article
          v-for="t in filtered.slice(page * 10, page * 10 + 10)"
          tabindex="-1" :data-run-request="t.request"
          :key="t.cursor.join('-')"
          v-memo="[t, language(), hubConfigured]"
        >
          <div>
            <b
              >{{ t.tool.toUpperCase() }} ·
              {{ uncertain(t) ? tr('回执不一致，待核实') : displayMessage(phases[t.phase]) || tr('状态待核实') }}</b
            >
            <span
              >{{ new Date(t.started * 1000).toLocaleString(language()) }} ·
              {{ uncertain(t) ? tr('送达状态待核实') : t.pending ? tr('{0} 条回执待同步', displayMessage(t.pending)) : receiptTrail(t).delivered ? tr('回执已送达') : tr('送达状态待核实') }}</span
            >
            <AutoFinish
              v-if="t.completion"
              :cursor="t.cursor"
              :initial="t.completion"
              :phase="t.phase"
            />
            <div
              class="checks"
              v-if="t.change && t.checks"
              :aria-label="tr('本机验证')"
            >
              <span
                v-for="(label, id) in checkNames"
                :key="id"
                :class="{ passed: t.checks[id] === 'Passed' }"
                >{{ displayMessage(label) }} ·
                {{ t.checks[id] === "Passed" ? tr('通过') : t.checks[id] === "NotRun" ? tr('未运行') : tr('待核实') }}</span
              >
            </div>
            <details>
              <summary>{{ tr('工单 {0}', t.ticket) }}</summary>
              <p v-if="t.checkout">
                {{ t.checkout === "released" ? tr('已释放受托占用。没有可核验的清理登记时保留工作树') : tr('工作树已登记，待核对回执与租约，禁止回收') }}
              </p>{{ tr(' 项目 ') }}{{ t.project }}<br />{{ tr('请求 ') }}{{ t.request }}
              <p v-if="t.change">{{ tr(' 验证状态仅依据本机执行回执，送达状态单独记录。 ') }}</p>
              <p v-if="!uncertain(t)" data-receipt-source>{{ sourceTrail(t) }}</p>
              <button type="button" class="wu-link" :disabled="loading" @click="refresh">{{ language()==="en-US" ? "Recheck local receipts" : "核对本机回执" }}</button>
              <ol v-if="!uncertain(t)">
                <li v-for="[kind, at, ack] in receiptTrail(t).events" :key="kind + at">
                  {{ new Date(at * 1000).toLocaleString(language()) }} ·
                  {{ displayMessage(events[kind]) }} · {{ ack ? tr('已送达') : tr('待同步') }}
                </li>
              </ol>
            </details>
            <ExecutionContext :expected="t.review ? {request:t.request,epoch:t.review.epoch,review:t.review}:undefined" :cursor="t.cursor" :phase="t.phase" :pending="t.pending" :labels="phases" />
            <CheckoutRemoval
              v-if="t.checkout === 'released'"
              :hidden="historyHidden"
              :cursor="t.cursor"
            />
          </div>
          <button
            v-if="t.text"
            class="outline"
            data-open-answer
            @click="emit('open', t.cursor)"
          >{{ tr(' 查看结果 ') }}</button>
        </article>
        <footer v-if="filtered.length > 10">
          <button ref="previous" :disabled="!page" @click="changePage(-1)">{{ tr('上一页') }}</button>
          <span role="status">{{ tr('第 ') }}{{ page + 1 }}{{ tr(' 页') }}</span>
          <button ref="next"
            :disabled="(page + 1) * 10 >= filtered.length"
            @click="changePage(1)"
          >{{ tr(' 下一页 ') }}</button>
        </footer>
      </section>
      <RelatedFeatures page="tasks" />
    </div>
  </main>
</template>
<style scoped>
.source-count { display: block; font-size: 12px; font-weight: 400; }
.local-copies { margin: 16px 0; padding: 0; }
.local-copies h2 { font-size: 16px; margin: 16px 20px 4px; }
.local-copies > .wu-link { margin: 6px 22px 14px; }
.local-copies .local-copy { padding: 14px 20px; width: 100%; text-align: left; background: transparent; color: inherit; border-radius: 0; height: auto; white-space: normal; }
.local-copies .local-copy:hover { background: var(--deck-selected); }
.local-copies .local-copy:focus-visible { outline-offset: -3px; }
.local-copy strong { font-size: 15px; color: var(--wu-ink); }
.local-copies .local-copy small { max-width: none; display: block; font-size: 13px; color: var(--wu-muted); margin-top: 4px; }
.local-copy > svg { display: block; background: transparent; padding: 0; width: 16px; height: 16px; }
.source-retry { display: flex; align-items: center; flex-wrap: wrap; gap: 8px; padding: 6px 0; font-size: 13px; }
.wu-tabs button:has(.source-count) { flex-direction: column; gap: 2px; height: auto; }
.history { margin-top: 12px; }
.history .tools { padding: 0 0 16px; justify-content: flex-start; }
.history .tools > span { margin-left: auto; }
.history .search { flex: 1 1 285px; min-width: 0; padding: 0 0 0 10px; gap: 4px; }
.history .search input { flex: 1; width: auto; border: 0; padding-left: 6px; }
.history .meta { padding: 0; }
.task-feedback { margin-bottom: 12px; }
.task-list:not(:has(> *)) { display: none; }
.checks {
  display: flex;
  flex-wrap: wrap;
  gap: 4px 12px;
  color: #625a73;
  font-size: 13px;
}
.checks .passed {
  color: #216442;
  font-weight: 600;
}
article {
  border-top: 1px solid #eeeaf5;
  padding: 18px 22px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
}
article button {
  flex-shrink: 0;
}
article span {
  display: block;
  margin: 4px 0;
}
details {
  font-size: 13px;
  color: #625a73;
  overflow-wrap: anywhere;
}
summary {
  cursor: pointer;
}
select {
  font: inherit;
  border: 1px solid #ded9e9;
  padding: 7px;
  border-radius: 8px;
  color: inherit;
  background: white;
}
</style>
