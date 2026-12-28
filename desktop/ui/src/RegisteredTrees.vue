<script setup lang="ts">
import { computed, ref, onMounted } from "vue";
import StatusToast from "./StatusToast.vue";
import {
  FolderOpen,
  Trash2,
  GitBranch,
  Search,
  ChevronDown,
} from "@lucide/vue";
import { invoke, Channel } from "@tauri-apps/api/core";
import { tr } from "./messages";
type Fact = { merged?: boolean | null; time?: number; head?: string };
type Row = [string, string, boolean, Fact?, boolean?, boolean?];
const props = defineProps<{
  project?: string;
  catalog?: [number, number];
  items?: unknown[];
  archived?: boolean;
  details?: {
    path: string;
    state?: string;
    localChanges?: boolean;
    disk?: { logical: number };
    bytes?: number;
    kind?: string;
  }[];
  size: (n: number) => string;
}>();
const rows = ref<Row[]>((props.items ?? []) as Row[]);
const busy = ref(false),
  message = ref(""),
  selected = ref<string[]>([]),
  removed = ref<string[]>([]);
const norm = (s: string) => s.replaceAll("/", "\\").toLowerCase();
const byPath = computed(
  () => new Map(props.details?.map((t) => [norm(t.path), t])),
);
const detail = (p: string) => byPath.value.get(norm(p));
const space = (p: string) => {
  const t = detail(p);
  const n = t?.disk?.logical ?? (t?.kind === "projects" ? t.bytes : undefined);
  return n == null ? tr("大小未统计") : tr("盘点大小 {0}", props.size(n));
};
function age(time?: number) {
  if (!time) return tr("最后提交未知");
  const days = Math.floor((Date.now() / 1000 - time) / 86400);
  return tr(
    "最后提交 {0}",
    days < 0
      ? new Date(time * 1000).toLocaleDateString()
      : days === 0
        ? tr("今天")
        : tr("{0} 天前", days),
  );
}
function block([p, b, l, f, available]: Row) {
  if (available === false) return tr("目录缺失或不可访问 · 仅登记");
  if (p === rows.value[0]?.[0]) return tr("主工作目录");
  if (l) return tr("已锁定");
  const t = detail(p);
  if (
    t?.state &&
    ["失效登记", "在用", "已保护", "授权范围外，仅登记"].includes(t.state)
  )
    return tr(t.state);
  if (!f?.head) return tr("分支未知，请重新查看登记");
  return "";
}
const scroller = ref<HTMLElement>();
const mode = ref<"work" | "stale" | "blocked">("work");
const query = ref(""),
  progress = ref(""),
  tone = ref<"info" | "success" | "warning">("info");
const failures = ref<Record<string, string>>({});
const groups = computed(() => {
  const items = rows.value
    .map((row, i) => ({ row, i }))
    .filter(({ row }) => !removed.value.includes(row[0]));
  return {
    work: items.filter(({ row }) => row[4] !== false),
    stale: items.filter(
      ({ row, i }) => i > 0 && row[4] === false && row[5] && !row[2],
    ),
    blocked: items.filter(
      ({ row, i }) => row[4] === false && (!row[5] || row[2] || !i),
    ),
  };
});
const tabs = computed(
  () =>
    [
      { key: "work", title: "工作树" },
      { key: "stale", title: "失效登记" },
      { key: "blocked", title: "暂不可用" },
    ] as const,
);
const stale = computed(() => mode.value === "stale");
const visible = computed(() =>
  groups.value[mode.value].filter(({ row }) =>
    norm(row[0] + " " + row[1]).includes(norm(query.value.trim())),
  ),
);
const eligible = computed(() =>
  visible.value
    .filter(({ row }) => stale.value || !block(row))
    .map(({ row }) => row[0]),
);
const mergedOnly=computed(()=>visible.value.filter(({row})=>row[3]?.merged===true&&!block(row)).map(({row})=>row[0]).slice(0,20));
function switchTo(next: typeof mode.value) {
  if (scroller.value) scroller.value.scrollTop = 0;
  mode.value = next;
  selected.value = [];
  query.value = "";
}
function notify(text: string, kind: typeof tone.value) {
  message.value = text;
  tone.value = kind;
}
async function act(action: string, paths: string[] = []) {
  if (busy.value) return;
  busy.value = true;
  message.value = "";
  progress.value =
    action === "facts"
      ? "正在读取本地登记…"
      : action === "open"
        ? "正在打开文件夹…"
        : action === "retire"
          ? "正在准备清理…"
          : "正在准备删除…";
  try {
    const channel =
      action === "delete" ? new Channel<[number, number, string]>() : undefined;
    if (channel)
      channel.onmessage = ([i, n, name]) => {
        if (busy.value) progress.value = tr("{2}（{0}/{1}）", i, n, name);
      };
    const result = await invoke<
      Row[] | string[] | { done: string[]; failures: [string, string][] } | null
    >("registered_action", {
      ...(channel ? { progress: channel } : {}),
      request: {
        action,
        project: props.project,
        catalog: props.catalog,
        rows: rows.value
          .filter((r) => paths.includes(r[0]))
          .map(([p, b, , f]) => [p, b, f?.head ?? ""]),
      },
    });
    if (action === "facts" && Array.isArray(result))
      rows.value = result as Row[];
    if (action === "delete" || action === "retire") {
      const retiring = action === "retire";
      if (result == null) {
        notify(
          retiring ? "已取消，未移出登记。" : "已取消，未删除任何文件。",
          "info",
        );
        return;
      }
      const done = Array.isArray(result) ? (result as string[]) : result.done;
      const reasons = Array.isArray(result)
        ? {}
        : Object.fromEntries(result.failures);
      const rest = paths.filter((p) => !done.includes(p));
      failures.value = Object.fromEntries(
        rest.map((p) => [p, reasons[p] ?? "未完成，请刷新后核对"]),
      );
      removed.value.push(...done);
      selected.value = selected.value.filter((p) => !done.includes(p));
      const summary = retiring
        ? tr("已清理 {0} 条失效登记，分支和登记备份已保留。", done.length)
        : tr("已删除 {0} 个工作树，分支已保留。", done.length);
      notify(
        summary +
          (rest.length
            ? tr("另有 {0} 项未完成，原因见对应行。", rest.length)
            : ""),
        rest.length ? "warning" : "success",
      );
    }
  } catch (e) {
    notify(String(e), "warning");
  } finally {
    busy.value = false;
    progress.value = "";
  }
}
onMounted(() => {
  if (props.project) void act("facts");
});
</script>
<template>
  <section class="registered">
    <StatusToast
      v-if="message"
      :message="message"
      :tone="tone"
      persistent
      @dismiss="message = ''"
    />
    <div v-if="rows.length" class="head">
      <div class="filters">
        <div class="segments" role="group" aria-label="登记类别">
          <button
            type="button"
            v-for="tab in tabs"
            :key="tab.key"
            :aria-pressed="mode === tab.key"
            :disabled="busy"
            @click="switchTo(tab.key)"
          >
            {{ tr(tab.title) }} <b>{{ groups[tab.key].length }}</b>
          </button>
        </div>
        <label class="find"
          ><Search /><input
            type="search"
            v-model="query"
            @input="selected = []"
            :disabled="busy"
            placeholder="查找分支或路径"
            aria-label="查找分支或路径"
        /></label>
      </div>
      <div class="bar" v-if="!archived && eligible.length">
        <button
          type="button"
          class="select"
          :disabled="busy"
          @click="
            selected = selected.length
              ? []
              : eligible.slice(0, stale ? 256 : 20)
          "
        >
          {{
            selected.length
              ? tr("取消选择")
              : stale
                ? tr("全选失效登记")
                : tr("全选本批 {0} 项", Math.min(20, eligible.length))
          }}
        </button>
        <button type="button" class="select" v-if="!stale && !selected.length && mergedOnly.length && mergedOnly.length<eligible.length" :disabled="busy" @click="selected=[...mergedOnly]">{{tr("只选已合并（{0}）",mergedOnly.length)}}</button>
        <span>{{ tr("已选 {0} 项", selected.length) }}</span>
        <button
          class="submit"
          :class="{ danger: !stale }"
          type="button"
          :disabled="busy || !selected.length"
          @click="act(stale ? 'retire' : 'delete', selected)"
        >
          {{ stale ? tr("清理所选登记") : tr("永久删除所选") }}
        </button>
      </div>
      <p class="hint">
        {{
          stale
            ? tr(
                "只移出目录已不存在的 Git 登记。保留分支和登记备份，不删除项目文件。",
              )
            : mode === "blocked"
              ? tr("目录无法访问、已锁定或无法确认失效。暂时保留这些登记。")
              : tr("删除工作树会保留分支，未提交的改动会一起删除。")
        }}
      </p>
    </div>
    <div v-if="busy" class="pending" role="status">
      {{ progress }}<progress />
    </div>
    <div class="tree-list" ref="scroller">
      <p v-if="rows.length && !visible.length" class="empty">
        {{
          query
            ? tr("没有匹配的分支或路径")
            : stale
              ? tr("没有可清理的失效登记")
              : tr("没有此类记录")
        }}
      </p>
      <div
        class="line"
        v-for="{ row, i } in visible"
        :key="row[0]"
        :class="{ chosen: selected.includes(row[0]) }"
      >
        <input
          v-if="!archived && (stale || !block(row))"
          type="checkbox"
          v-model="selected"
          :value="row[0]"
          :aria-label="row[0]"
          :disabled="
            busy ||
            (!stale && selected.length >= 20 && !selected.includes(row[0]))
          "
        />
        <GitBranch v-else class="branch" />
        <div class="content">
          <div class="identity">
            <strong>{{ row[1] }}</strong>
            <span
              class="status"
              :class="{ merged: i && row[3]?.merged && mode === 'work' }"
              >{{
                stale
                  ? tr("目录已不存在")
                  : row[2]
                    ? tr("已锁定")
                    : mode === "blocked"
                      ? tr("无法核实")
                      : !i
                        ? tr("主工作目录")
                        : row[3]?.merged === true
                          ? tr("已合并")
                          : row[3]?.merged === false
                            ? tr("未合并")
                            : tr("合并状态未知")
              }}</span
            >
          </div>
          <small v-if="mode === 'work' && detail(row[0])?.localChanges">{{
            tr("本地有改动")
          }}</small>
          <div class="path" :title="row[0]">{{ row[0] }}</div>
          <small v-if="i && mode === 'work' && block(row) && !row[2]">{{
            block(row)
          }}</small>
          <small class="failure" v-if="failures[row[0]]">{{
            tr(failures[row[0]])
          }}</small>
          <details v-if="$slots.context">
            <summary><ChevronDown />{{ tr("登记详情") }}</summary>
            <slot name="context" :path="row[0]" />
          </details>
        </div>
        <div class="metrics">
          <b v-if="mode === 'work'">{{ space(row[0]) }}</b><span
            :title="
              row[3]?.time ? new Date(row[3].time * 1000).toLocaleString() : ''
            "
            >{{ age(row[3]?.time) }}</span
          >
        </div>
        <div class="icons">
          <button
            v-if="row[4] !== false"
            type="button"
            :aria-label="tr('打开文件夹')"
            :title="tr('打开文件夹')"
            :disabled="busy"
            @click="act('open', [row[0]])"
          >
            <FolderOpen /><span class="sr">打开文件夹</span>
          </button>
          <slot :index="i" :path="row[0]" />
          <button
            v-if="!archived && (stale || !block(row))"
            type="button"
            class="remove"
            :disabled="busy"
            :aria-label="stale ? '清理登记' : '永久删除'"
            :title="stale ? '清理登记' : '永久删除'"
            @click="act(stale ? 'retire' : 'delete', [row[0]])"
          >
            <Trash2 />
          </button>
        </div>
      </div>
      <div v-if="mode === 'work' && !query && !busy">
        <slot name="extra" :listed="rows.map((r) => norm(r[0]))" />
      </div>
    </div>
  </section>
</template>
<style scoped>
.tree-list {
  max-height: clamp(210px, calc(85vh - 300px), 640px);
  overflow: auto;
  overscroll-behavior: contain;
}
.registered {
  border: none;
  padding: 0;
  overflow: visible;
  border-radius: 0;
  container-type: inline-size;
  min-width: 0;
  font:
    13px/1.5 "Segoe UI",
    "Microsoft YaHei",
    sans-serif;
  color: #292339;
  --violet: #6341ac;
  --sub: #6b6478;
  --rule: #e8e5ee;
  overflow-wrap: anywhere;
}
.registered .filters {
  margin: 0;
  padding: 0;
}
.registered button {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
  min-height: 32px;
  padding: 5px 10px;
  border: 0;
  border-radius: 7px;
  box-shadow: none;
  background: transparent;
  color: var(--sub);
  font: inherit;
  cursor: pointer;
}
.registered button:hover:not(:disabled) {
  background: #f2eff9;
  color: var(--violet);
}
.registered button:disabled {
  opacity: 0.52;
  cursor: default;
}
.registered :is(button, input, summary):focus-visible {
  outline: 2px solid #8061ca;
  outline-offset: 2px;
}
.head {
  background: white;
  border-bottom: 1px solid var(--rule);
  padding: 4px 0 10px;
}
.filters,
.bar,
.segments,
.find,
.icons,
.identity,
.pending {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
}
.filters {
  justify-content: space-between;
}
.segments {
  padding: 3px;
  border-radius: 10px;
  background: #f3f1f7;
  gap: 2px;
}
.segments button[aria-pressed="true"] {
  color: var(--violet);
  background: white;
  box-shadow: 0 1px 4px #27124f20;
  font-weight: 600;
}
.segments b {
  font-size: 12px;
  font-variant-numeric: tabular-nums;
}
.find {
  margin: 0;
  flex-wrap: nowrap;
  min-width: 0;
  border: 1px solid #dad5e4;
  border-radius: 8px;
  padding: 0 10px;
  color: var(--sub);
  height: 34px;
}
.find input {
  width: 152px;
  min-width: 0;
  border: none;
  background: none;
  box-shadow: none;
  font: inherit;
  padding: 0;
  color: inherit;
}
.bar {
  margin: 12px 0 6px;
  color: var(--sub);
  font-size: 12px;
}
.bar .select {
  color: var(--violet);
  font-size: 13px;
  background: #f4f0fe;
}
.bar .submit {
  margin-left: auto;
  background: var(--violet);
  color: white;
  font-size: 13px;
  padding: 6px 14px;
}
.bar .danger {
  background: #a13748;
}
.bar .submit:hover:not(:disabled) {
  color: white;
  background: #47298c;
}
.bar .danger:hover:not(:disabled) {
  background: #83283a;
}
.hint,
.line small,
.metrics,
.path {
  color: var(--sub);
  font-size: 12px;
}
.hint {
  margin: 8px 0 0;
}
.line {
  display: grid;
  grid-template-columns: 18px minmax(0, 1fr) max-content auto;
  gap: 12px;
  align-items: center;
  padding: 14px 6px;
  border-bottom: 1px solid var(--rule);
}
.line:hover {
  background: #faf9fd;
}
.line.chosen {
  background: #f7f4ff;
}
.line input {
  width: 16px;
  height: 16px;
  accent-color: var(--violet);
  margin: 0;
}
.identity strong {
  font-size: 14px;
  font-weight: 600;
}
.status {
  color: var(--sub);
  font-size: 12px;
}
.merged {
  color: #17664e;
}
.path {
  margin-top: 3px;
  user-select: text;
  word-break: break-all;
}
.metrics {
  display: grid;
  text-align: right;
  font-variant-numeric: tabular-nums;
  gap: 3px;
}
.metrics b {
  color: #443e55;
  font-weight: 500;
}
.icons {
  gap: 2px;
  justify-content: end;
  min-width: 96px;
}
.icons button {
  padding: 5px;
  width: 32px;
}
.icons .remove:hover:not(:disabled),
.line .failure {
  color: #ad283e;
  background: #fff0f2;
}
.registered svg {
  width: 16px;
  height: 16px;
  flex-shrink: 0;
}
.branch {
  color: #817792;
}
.empty {
  text-align: center;
  padding: 30px;
  color: var(--sub);
}
.pending {
  position: fixed;
  bottom: 22px;
  right: 22px;
  z-index: 38;
  background: #2a223b;
  color: white;
  padding: 12px 16px;
  border-radius: 10px;
  max-width: min(420px, 80vw);
}
.pending progress {
  width: 100%;
  height: 4px;
  accent-color: #bb9bff;
}
.sr {
  position: absolute;
  width: 1px;
  height: 1px;
  overflow: hidden;
  clip-path: inset(50%);
}
.line details {
  padding: 0;
  margin: 4px 0 0;
  border: 0;
  font-size: 12px;
}
.line summary {
  display: flex;
  align-items: center;
  color: var(--violet);
  cursor: pointer;
}
.line details[open] svg {
  transform: rotate(180deg);
}
@container (max-width:620px) {
  .line {
    grid-template-columns: 18px minmax(0, 1fr) auto;
    gap: 5px 9px;
  }
  .metrics {
    grid-column: 2;
    display: flex;
    gap: 10px;
    flex-wrap: wrap;
    text-align: left;
  }
  .icons {
    grid-column: 3;
    grid-row: 1/3;
    min-width: 32px;
    max-width: 68px;
  }
  .find {
    flex: 1;
  }
  .find input {
    width: 100%;
  }
  .segments button {
    padding: 5px 6px;
  }
}
@container (max-width:390px) {
  .segments {
    width: 100%;
  }
  .segments button {
    flex: 1;
    font-size: 12px;
    padding: 3px;
  }
  .icons {
    max-width: 34px;
  }
  .bar {
    gap: 5px;
  }
  .bar .submit {
    padding: 6px 9px;
  }
}
</style>
