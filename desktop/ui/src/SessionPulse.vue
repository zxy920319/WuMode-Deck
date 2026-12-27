<script setup lang="ts">
import { ref, computed } from "vue";
import { language, tr } from "./messages";
export type WindowStats = {
  start: number | null;
  end: number | null;
  count: number;
  known: number;
  total: number | null;
  groups: Record<string, number>;
  failed: number;
  untimed: number;
};
export type Pulse = {
  all: WindowStats;
  recent?: WindowStats;
  phase?: WindowStats;
  last?: number;
  progress?: number;
  elapsed?: number;
  after?: number;
  unassigned: number;
  sequences: number;
  signals: {
    kind: string;
    at: number;
    failures: number;
    events: { id: string; result: string; turn: number; manual: boolean }[];
  }[];
};
const props = defineProps<{ pulse: Pulse; drill?: boolean }>();
const emit = defineEmits<{ focus: [ids: string[]] }>();
const selected = ref<"all" | "recent" | "phase">("all");
const view = computed(() => props.pulse[selected.value] || props.pulse.all);
const date = (v?: number | null) =>
  v ? new Date(v).toLocaleString(language()) : "—";
const tabs = {
  all: "全程",
  recent: "最近 15 分钟",
  phase: "确认修改后",
} as const;
const fmt = (n: number | null | undefined) =>
  n == null ? "—" : n.toLocaleString(language());
</script>
<template>
  <section v-if="view" class="pulse">
    <div class="windows">
      <template v-for="(label, k) in tabs" :key="k">
        <button
          type="button"
          v-if="pulse[k]"
          @click="selected = k"
          :aria-pressed="view === pulse[k]"
        >
          {{ tr(label) }}
        </button>
      </template>
    </div>
    <p>{{ date(view.start) }} – {{ date(view.end) }}</p>
    <strong>{{ fmt(view.total) }} Token</strong> ·
    {{ tr("可计量响应 {0}/{1}", view.known, view.count) }}
    <div class="allocation" v-for="(n, k) in view.groups" :key="k">
      <span>{{ tr(k) }}</span><meter
        :min="0"
        :max="view.total || 1"
        :value="n"
      ></meter
      ><span>{{ fmt(n) }}</span>
    </div>
    <p>
      {{
        tr(
          "失败响应 {0} · 全程重复序列 {1}，不重复计量。",
          view.failed,
          pulse.sequences,
        )
      }}
    </p>
    <p v-if="view.untimed">
      {{ tr("全程有 {0} 条记录没有时间戳，不纳入限时窗口。", view.untimed) }}
    </p>
    <p v-if="pulse.progress">
      {{
        tr(
          "上次确认修改 {0} · 至最近活动 {1} 秒 · 此后可归属 {2} Token · 未归属 {3} 条",
          date(pulse.progress),
          fmt(pulse.elapsed),
          fmt(pulse.after),
          pulse.unassigned,
        )
      }}
    </p>
    <p v-else>{{ tr("未确认最近进展。心跳不能证明工作已停滞。") }}</p>
    <template v-if="pulse.signals.length">
      <p>
        {{
          tr(
            pulse.signals[0].kind === "failure"
              ? "建议核对阻塞和已试方法"
              : "核对全测要求、稳定性验证和交付阶段。",
          )
        }}
      </p>
      <div v-if="drill" class="windows">
        <button
          type="button"
          v-for="(e, i) in pulse.signals[0].events"
          :key="i"
          @click="emit('focus', [e.id])"
        >
          {{ tr("第 {0} 轮", e.turn) }} ·
          {{
            tr(
              e.result === "ok"
                ? "成功"
                : e.result === "failed"
                  ? "失败"
                  : "未知",
            )
          }}
        </button>
      </div>
    </template>
  </section>
</template>
<style scoped>
.pulse {
  margin-block: 12px;
  padding: 12px;
  border: 1px solid #8794ab55;
  border-radius: 8px;
  overflow-wrap: anywhere;
  line-height: 1.55;
  font-variant-numeric: tabular-nums;
}
.windows {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
}
button {
  white-space: normal;
  max-width: 100%;
  padding: 5px 8px;
}
button[aria-pressed="true"] {
  box-shadow: inset 0 -2px currentColor;
  font-weight: 650;
}
.allocation {
  display: grid;
  grid-template-columns: 5em 1fr auto;
  align-items: center;
  gap: 8px;
  margin-block: 6px;
}
meter {
  width: 100%;
  min-width: 0;
}
p {
  margin: 6px 0;
}
</style>
