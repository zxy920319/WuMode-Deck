<script setup lang="ts">
import { computed, ref, watch, onBeforeUnmount } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { tr, language } from "./messages";
export type UsageEvidence = {
  issues: { index: number; tokens: number }[];
  tests: number;
  turns: number;
  recoveries: number;
  after?: number;
  sequences: number;
};
type Item = {
  ref: string;
  observation?:string;
  agent?:string;
  time?:number;
  projectId?: string;
  project: string;
  tickets: string[];
  key?: string;
  execution?: string;
  meterState?: string;
  ticketLabels?: string[];
  usage?: {
    start?: number;
    end?: number;
    evidence?: UsageEvidence;
  };
};
type Side = {
  done: boolean;
  measured: number;
  attempts: number;
  agents: string[];
  members: string[];
  models: string[];
  unassigned: number;
  total: number | null;
  input: number | null;
  cached: number | null;
  uncached: number | null;
  output: number | null;
};
type Result = {
  a: Side;
  b: Side;
  reason: string;
  delta: number | null;
  percent: number | null;
};
const props = defineProps<{
  data: { items: Item[]; scope?: string; hub?: boolean };
  project: string;
  executions?:boolean;
  visibleRefs?:string[];
}>();
defineEmits<{ select: [id: string] }>();
const single = ref(props.executions),
  wider = ref(false),
  left = ref(""),
  right = ref(""),
  a = ref(""),
  b = ref(""),
  error = ref(false),
  busy = ref(false),
  result = ref<Result>();
const items = computed(() =>
  props.data.items.filter((r) => (!props.project || r.project === props.project)
    && (wider.value || !props.visibleRefs || props.visibleRefs.includes(r.ref))),
);
const unassigned = computed(
  () =>
    items.value.filter(
      (r) => r.tickets?.length !== 1 || r.meterState === "shared",
    ).length,
);
const choices = computed(() => {
  const seen = new Set<string>();
  return items.value.filter((r) => {
    if (r.observation) return single.value && !!r.usage;
    if (
      !r.projectId ||
      r.tickets?.length !== 1 ||
      r.meterState === "shared" ||
      (single.value && !r.execution)
    )
      return false;
    const key = [
      r.projectId,
      r.tickets[0],
      single.value ? r.execution : "",
    ].join("/");
    if (seen.has(key)) return false;
    seen.add(key);
    return true;
  });
});
const label = (r: Item) =>
  [
    r.project || tr("未关联项目"),
    r.key || r.ticketLabels?.[0] || r.tickets[0]?.slice(0, 8) || r.observation?.slice(0,8),
    single.value ? r.execution?.slice(0, 8) : "",
    r.agent,
    date(r.usage?.start || r.time),
  ].join(" ");
const date = (v?: number) =>
  v ? new Date(v * 1000).toLocaleString(language()) : "—";
const members = (s: Side) =>
  props.data.items.filter((r) => s.members.includes(r.ref));
let generation = 0,
  timer: ReturnType<typeof setTimeout>;
function clear() {
  generation++;
  clearTimeout(timer);
  busy.value = false;
  error.value = false;
  result.value = undefined;
}
watch([()=>props.project,()=>props.data.scope],()=>{wider.value=false;});
watch([single, wider, () => props.data, () => props.project, ()=>props.visibleRefs?.join("|")], () => {
  clear();
  a.value = b.value = "";
});
watch([a, b], () => {
  left.value = right.value = "";
  clear();
});
watch([left, right], clear);
onBeforeUnmount(clear);
async function compare() {
  clear();
  const id = generation;
  busy.value = true;
  try {
    const value = await invoke<Result>("token_meter", {
      request: {
        action: "compare",
        a: a.value,
        b: b.value,
        left: left.value,
        right: right.value,
        single: single.value,
        hub: !!props.data.hub,
        scope: props.data.scope,
      },
    });
    if (id === generation) {
      result.value = value;
      timer = setTimeout(clear, 30000);
    }
  } catch {
    if (generation === id) error.value = true;
  } finally {
    if (generation === id) busy.value = false;
  }
}
</script>
<template>
  <details class="compare">
    <summary>{{ tr("工单用量对比") }}</summary>
    <p>
      {{
        tr(
          "只核对当前可见会话。未分配 {0} 条，验证要求可手动核对。",
          unassigned,
        )
      }}
    </p>
    <label
      ><input type="checkbox" v-model="single" />
      {{ tr("比较单次执行") }}</label
    >
    <p v-if="items.some(r=>r.meterState==='shared')">{{ tr('同一会话被多个执行共用，无法拆分，已排除。') }}</p>
    <p v-if="choices.length<2">{{ tr('至少需要两项。可放宽会话日期或工具筛选，切换到全部项目，或授权另一份本机记录。') }}</p>
    <label v-if="visibleRefs && visibleRefs.length<data.items.length">
      <input type="checkbox" v-model="wider" />{{ tr('扩大对比范围，保留原列表筛选') }}
    </label>
    <div class="pair">
      <div v-for="k in ['A', 'B']" :key="k">
        <label
          >{{ k }}
          <select
            :value="k === 'A' ? a : b"
            @change="
              k === 'A'
                ? (a = ($event.target as HTMLSelectElement).value)
                : (b = ($event.target as HTMLSelectElement).value)
            "
          >
            <option value="">{{ tr("选择对比对象") }}</option>
            <option v-for="r in choices" :key="r.ref" :value="r.ref"
              :disabled="(k==='A'? b : a)===r.ref">
              {{ label(r) }}
            </option>
          </select></label
        >
        <select
          :aria-label="k + ' ' + tr('验证范围')"
          :value="k === 'A' ? left : right"
          @change="
            k === 'A'
              ? (left = ($event.target as HTMLSelectElement).value)
              : (right = ($event.target as HTMLSelectElement).value)
          "
        >
          <option value="">{{ tr("验证范围未知") }}</option>
          <option value="full">{{ tr("完整回归") }}</option>
          <option value="local">{{ tr("局部验证") }}</option>
        </select>
      </div>
    </div>
    <button :disabled="busy || !a || !b || a === b" @click="compare">
      {{ tr("对比用量") }}
    </button>
    <p v-if="error">
      {{ tr("会话范围已变化，请刷新后选择同一项目的两个对象。") }}
    </p>
    <template v-if="result">
      <p role="status">
        {{
          result.reason
            ? tr(result.reason)
            : "A − B · " +
              (result.delta ?? "—") +
              " Token · " +
              (result.percent === null ? "—" : result.percent.toFixed(1) + "%")
        }}
      </p>
      <p>
        {{
          tr(
            "仅比较用量，不评价策略。交付、介入时间和未核实的测试范围均为未知。",
          )
        }}
      </p>
      <div class="pair">
        <section v-for="(s, i) in [result.a, result.b]" :key="i">
          <b>{{ i ? "B" : "A" }} · {{ s.total ?? "—" }} Token</b>
          <p>
            {{ s.done ? tr("执行已完成") : tr("结果待核对") }} ·
            {{
              tr(
                "尝试 {0} · 覆盖 {1}/{2} · 未分配 {3}",
                s.attempts,
                s.measured,
                s.members.length,
                s.unassigned,
              )
            }}
          </p>
          <p>{{ s.agents.join(" / ") }} · {{ s.models.join(" / ") }}</p>
          <p>
            {{
              tr(
                "输入 {0} · 缓存 {1} · 非缓存 {2} · 输出 {3}",
                s.input ?? "—",
                s.cached ?? "—",
                s.uncached ?? "—",
                s.output ?? "—",
              )
            }}
          </p>
          <div v-for="r in members(s)" :key="r.ref">
            <button @click="$emit('select', r.ref)">
              {{ label(r) }} · {{ tr("查看会话") }}
            </button>
            <p>{{ date(r.usage?.start) }} – {{ date(r.usage?.end) }}</p>
            <template v-if="r.usage?.evidence">
              <p>
                {{
                  tr(
                    "测试轮次 {0}/{1} · 重复序列 {2} · 恢复 {3} · 进展后 {4} Token",
                    r.usage.evidence.tests,
                    r.usage.evidence.turns,
                    r.usage.evidence.sequences,
                    r.usage.evidence.recoveries,
                    r.usage.evidence.after ?? "—",
                  )
                }}
              </p>
              <span v-for="g in r.usage.evidence.issues" :key="g.index"
                >{{ g.index ? tr("问题 {0}", g.index) : tr("未归类") }} ·
                {{ g.tokens }}
              </span>
            </template>
          </div>
        </section>
      </div></template
    >
  </details>
</template>
<style scoped>
.compare {
  margin-block: 12px;
  overflow-wrap: anywhere;
}
summary {
  cursor: pointer;
  font-weight: 600;
}
.pair {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(min(100%, 210px), 1fr));
  gap: 12px;
  margin-block: 8px;
}
select,
button {
  display: block;
  width: 100%;
  max-width: 100%;
  white-space: normal;
  margin-block: 4px;
}
section {
  padding: 10px;
  border: 1px solid #8794ab55;
  border-radius: 8px;
}
</style>
