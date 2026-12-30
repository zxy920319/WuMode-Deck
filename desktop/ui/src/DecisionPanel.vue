<script setup lang="ts">
import ReviewHandoff from "./ReviewHandoff.vue";
import { decisionKey } from "./attention";
import { tr, displayMessage, language } from "./messages";
import { inject, type Ref, computed, nextTick, ref, onMounted, onUnmounted } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { ListChecks, ArrowUpRight, RefreshCw, Clock3 } from "@lucide/vue";
type Source = "sessions" | "hub" | "pulls" | "pulls_shared" | "trees";
type Flags = { seen: boolean; later: number };
type Target = { request?: string; ref?: string; device?: string; agent?: string; ticket?: string; project: string; label: string; id: string };
type Entry = Flags & {
  preview?: string;
  token: string;
  expiry: number;
  source: Source;
  rank: number;
  reason: string;
  targets: Target[];
};
type Slice = {
  fetchedAt?: number;
  decisions?: Entry[];
  partial?: boolean;
  decisionsUnavailable?: boolean;
  hub?: boolean;
  shared?: boolean;
};
type Sources = Partial<Record<"sessions" | "pulls" | "trees", Slice>>;
const props = defineProps<{
  data?: Sources;
  project?: string;
  failures?: Record<string, string | undefined>;
  loading?: Record<string, boolean | undefined>;
}>();
const emit = defineEmits<{
  refresh: [source: Source];
  manage: [];
  close: [];
}>();
const hubConfigured = inject<Ref<boolean>>("hubConfigured", ref(true));
const local = ref<Sources>({});
const snapshots = computed(() => props.data ?? local.value);
const flags = ref<Record<string, Flags>>({});
const expected = ref(new Set<string>());
const expanded = ref("");
const pending = ref("");
const message = ref("");
const showLater = ref(false);
const clock = ref(Math.floor(Date.now() / 1000));
const unavailable = ref<Record<string, boolean>>({});
const busy = ref<Record<string, boolean>>({});
const visible = ref(!document.hidden);
const names = { sessions: "会话", pulls: "GitHub", trees: "缓存" };
const loading = computed(() =>
  Object.values(props.loading ?? busy.value).some(Boolean),
);
const missing = computed(() =>
  Object.entries(names)
    .filter(([id]) => {
      const slice = snapshots.value[id as keyof Sources];
      return (
        props.failures?.[id] ||
        unavailable.value[id] ||
        slice?.decisionsUnavailable ||
        slice?.partial
      );
    })
    .map(([id]) => id as keyof Sources),
);
const issues = computed(() => missing.value.map(id => names[id]));
const coverage = computed(() => Object.entries(names).flatMap(([key, name]) => {
  const snapshot = snapshots.value[key as keyof Sources];
  if (!snapshot?.decisions) return [];
  const scope = snapshot.hub ? tr("含 Hub") : displayMessage(name);
  return [snapshot.fetchedAt ? tr("已核对 {0} · {1}", scope, new Date(snapshot.fetchedAt * 1000).toLocaleTimeString(language())) : scope];
}));
const entries = computed(() => {
  const rows = new Map<string, Entry>();
  if (!visible.value) return [];
  for (const src of Object.values(snapshots.value)) {
    if (src?.hub && !hubConfigured.value) continue;
    for (const entry of src?.decisions ?? []) {
      if (
        expected.value.has(entry.token) || entry.expiry <= clock.value ||
        (props.project &&
          !entry.targets.some((t) => t.project === props.project))
      )
        continue;
      const key = decisionKey(entry);
      if ((rows.get(key)?.expiry ?? 0) <= entry.expiry)
        rows.set(key, { ...entry, ...flags.value[entry.token] });
    }
  }
  return [...rows.values()].sort(
    (a, b) => a.rank - b.rank || a.token.localeCompare(b.token),
  );
});
const expired = computed(() =>
  Object.values(snapshots.value).some((src) =>
    src?.decisions?.some((row) => row.expiry <= clock.value),
  ),
);
const active = computed(() =>
  entries.value.filter((row) => row.later <= clock.value),
);
const deferred = computed(() =>
  entries.value.filter((row) => row.later > clock.value),
);
const shown = computed(() => (showLater.value ? deferred.value : active.value));
const count = ref(4);
let generation = 0;
let timer = 0;
async function load(src: Source) {
  if (!hubConfigured.value && src === "hub") return;
  if (props.data) {
    emit("refresh", src);
    return;
  }
  if (document.hidden) return;
  const id =
    src === "hub" ? "sessions" : src === "pulls_shared" ? "pulls" : src;
  if (busy.value[id]) return;
  lastSource[id] = src;
  const current = generation;
  delete local.value[id];
  unavailable.value[id] = false;
  busy.value[id] = true;
  try {
    const value = await invoke<Slice>("decision_read", { source: src });
    if (current !== generation) return;
    if (!Array.isArray(value?.decisions)) throw Error();
    local.value[id] = {
      ...value,
      fetchedAt: value.fetchedAt ?? Math.floor(Date.now()/1000),
      hub: src === "hub",
      shared: src === "pulls_shared",
    };
  } catch {
    if (generation === current) unavailable.value[id] = true;
  } finally {
    if (generation === current) busy.value[id] = false;
  }
}
const lastSource: Partial<Record<keyof Sources, Source>> = {};
function retryMissing() {
  for (const key of missing.value) {
    const source = snapshots.value[key];
    void load(source?.hub ? "hub" : source?.shared ? "pulls_shared" : lastSource[key] ?? key);
  }
}
function refresh() {
  message.value = "";
  void load(snapshots.value.sessions?.hub ? "hub" : "sessions");
  void load("trees");
  if (snapshots.value.pulls)
    void load(snapshots.value.pulls.shared ? "pulls_shared" : "pulls");
}
const panel = ref<HTMLElement>();
async function mark(entry: Entry, action: string, event: MouseEvent) {
  if (pending.value) return;
  message.value = "";
  const trigger = event.currentTarget as HTMLButtonElement;
  const row = trigger.closest(".decision-row");
  const index = shown.value.findIndex((item) => item.token === entry.token);
  const hadFocus = document.activeElement === trigger;
  pending.value = entry.token;
  try {
    const state = await invoke<Flags>("decision_mark", {
      token: entry.token,
      action,
    });
    if (!state) throw Error();
    flags.value[entry.token] = state;
    if (action === "decision_restore") showLater.value = false;
  } catch {
    message.value = "无法保存显示偏好，请重试。";
  } finally {
    pending.value = "";
    await nextTick();
    if (hadFocus && panel.value && document.activeElement === document.body) {
      // Prefer the same decision, then the next row, then the deferred switch.
      const rows = panel.value.querySelectorAll<HTMLElement>(".decision-row");
      const current = row?.isConnected ? row : rows[Math.min(index, rows.length - 1)];
      const target = trigger.isConnected
        ? trigger
        : current?.querySelector<HTMLButtonElement>(".decision-head button") ??
          panel.value.querySelector<HTMLButtonElement>(".decision-head button[aria-pressed], .decision-head button[aria-label]:not(.decision-total)");
      target?.focus();
    }
  }
}
async function open(entry: Entry, target: Target) {
  if (pending.value) return;
  pending.value = entry.token;
  message.value = "正在回源核对…";
  try {
    const route = await invoke<string>("decision_open", {
      source: entry.source,
      token: entry.token,
      target: target.id,
    });
    if (!route) throw Error();
    message.value = "";
    if (route === "budget") {
      if (props.data) emit("manage");
      else await invoke("worktree_manager", { action: "window", values: [] });
    }
    emit("close");
  } catch {
    message.value = "事项或授权已变化，未能定位。已重新核对该来源。";
    await load(entry.source);
  } finally {
    pending.value = "";
  }
}
function preference(e: Event) {
  const payload = (e as CustomEvent).detail;
  if (payload?.token && entries.value.some((r) => r.token === payload.token))
    flags.value[payload.token] = payload.flags;
}
function visibility() {
  visible.value = !document.hidden;
  generation++;
  local.value = {};
  busy.value = {};
  unavailable.value = {};
  if (visible.value && !props.data) refresh();
}
onMounted(() => {
  if (!props.data) refresh();
  timer = window.setInterval(() => {
    clock.value = Math.floor(Date.now() / 1000);
  }, 1000);
  window.addEventListener("wumode-decision", preference);
  document.addEventListener("visibilitychange", visibility);
});
onUnmounted(() => {
  generation++;
  window.clearInterval(timer);
  window.removeEventListener("wumode-decision", preference);
  document.removeEventListener("visibilitychange", visibility);
});
</script>
<template>
  <section ref="panel" class="decisions" :aria-label="tr('需要你处理')">
    <div class="decision-head">
      <button class="decision-total" :aria-label="tr('显示全部待处理')" @click="showLater = false; count = active.length || 4">
        <ListChecks />{{ tr('需要你处理 ') }}<span data-decision-count>{{ !active.length && (loading || issues.length || expired || !coverage.length) ? '—' : active.length }}</span>
      </button>
      <button
        v-if="deferred.length || showLater"
        @click="showLater = !showLater"
        :aria-pressed="showLater"
      >
        <Clock3 />{{ showLater ? tr('返回待处理') : tr('暂缓 {0}', deferred.length) }}
      </button>
      <button
        :disabled="loading"
        :title="tr('刷新已读取的待处理来源')"
        :aria-label="tr('刷新待处理')"
        @click="refresh"
      >
        <RefreshCw />
      </button>
    </div>
    <div class="decision-controls">
      <button
        v-if="hubConfigured && !data && !snapshots.sessions?.hub"
        :disabled="!!(loading || pending)"
        @click="load('hub')"
      >{{ tr(' 核对 Hub ') }}</button>
      <button
        v-if="!data && !snapshots.pulls"
        :disabled="!!(loading || pending)"
        @click="load('pulls')"
      >{{ tr(' 核对 GitHub ') }}</button>
      <button
        v-if="!data && snapshots.pulls"
        :disabled="!!(loading || pending)"
        @click="load(snapshots.pulls.shared ? 'pulls' : 'pulls_shared')"
      >
        {{ snapshots.pulls.shared ? tr('仅默认范围') : tr('含协作仓库') }}
      </button>
      <span v-if="coverage.length" :aria-label="tr('已核对的决定来源')">{{ project ? project + " · " : "" }}{{ coverage.join(" / ") }}</span>
      <button v-if="issues.length" :disabled="loading" @click="retryMissing">{{ tr('仅重试未核对来源') }}</button>
      <span v-if="loading">{{ tr('正在核对…') }}</span>
      <span v-else-if="!shown.length && coverage.length && !issues.length && !expired">{{ showLater ? tr('暂无暂缓项') : data ? tr('已读取的记录中暂无待处理事项') : tr('已核对范围暂无待办') }}</span>
      <span v-if="expired || issues.length" class="decision-warning" role="status"
        >{{ data && issues.length ? tr("决定来源未核对") + " · " + issues.map(displayMessage).join(" / ") : issues.length ? tr('{0} 部分不可用。', issues.map((item) => displayMessage(item)).join(language() === "en-US" ? ", " : "、")) : "" }}{{ expired ? tr('部分证据过期，请刷新。') : "" }}</span
      >
    </div>
    <div v-if="message" role="status">{{ displayMessage(message) }}</div>
    <div class="decision-row" v-for="r in shown.slice(0, count)" :key="r.token">
      <div class="decision-head">
        <b>{{ displayMessage(r.reason) }}</b><span v-if="r.seen">{{ tr('已读') }}</span>
        <span v-if="showLater"
          >{{ tr('至 {0}', new Date(r.later * 1000).toLocaleTimeString(language(), {
              hour: "2-digit",
              minute: "2-digit",
            })) }}</span
        >
        <button
          v-if="!r.seen"
          :disabled="!!pending"
          @click="mark(r, 'decision_seen', $event)"
        >{{ tr(' 标为已读 ') }}</button>
        <button
          :disabled="!!pending"
          @click="mark(r, showLater ? 'decision_restore' : 'decision_later', $event)"
        >
          {{ showLater ? tr('恢复显示') : tr('暂缓 1 小时') }}
        </button>
      </div>
      <ReviewHandoff v-if="r.preview" :entry="r" @expected="expected.add($event)" @refresh="load(r.source)" />
      <button
        v-if="r.targets.length > 1"
        :aria-expanded="expanded === r.token"
        @click="expanded = expanded === r.token ? '' : r.token"
      >{{ tr(' 影响 {0} 项 · {1}', r.targets.length, [...new Set(r.targets.map((t) => t.project))].join("、")) }}
      </button>
      <template v-if="r.targets.length === 1 || expanded === r.token">
        <button
          class="decision-link"
          v-for="t in r.targets"
          :key="t.id"
          :disabled="!!pending"
          @click="open(r, t)"
        >
          <span>{{ [t.project,t.device,t.agent,t.label].filter(Boolean).join(" · ") }}</span
          ><ArrowUpRight />
        </button>
      </template>
    </div>
    <button v-if="shown.length > count" @click="count += 6">{{ tr(' 还有 {0} 项 ', shown.length - count) }}</button>
  </section>
</template>
<style scoped>
.decisions {
  font-size: 13px;
  color: var(--wu-muted);
  overflow-wrap: anywhere;
  min-width: 0;
}
.decision-head,
.decision-controls,
.decision-head .decision-total {
  display: flex;
  align-items: center;
  gap: 4px 8px;
  flex-wrap: wrap;
}
.decision-head .decision-total,
.decision-head b {
  color: var(--wu-ink);
  margin-right: auto;
}
.decision-head .decision-total {
  font-size: 15px;
}
.decision-head .decision-total span {
  color: var(--wu-accent);
}
.decision-controls,
.decision-row {
  margin-top: 7px;
}
.decision-row {
  padding-top: 8px;
  border-top: 1px solid var(--wu-divider);
}
.decision-warning {
  flex-basis: 100%;
  color: #85420b;
  line-height: 1.5;
}
.decisions button {
  min-height: 28px;
  color: var(--wu-accent);
  padding: 3px 4px;
  gap: 5px;
  font-size: 13px;
  text-align: left;
  max-width: 100%;
}
.decisions button span {
  min-width: 0;
}
.decisions svg {
  width: 15px;
  height: 15px;
}
.decision-link {
  font-weight: 500;
}
</style>
