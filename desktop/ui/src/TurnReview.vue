<script setup lang="ts">
import { computed, nextTick, ref } from "vue";
import { tr, language } from "./messages";
type Item = {
  metric: string;
  turn: number;
  model: string;
  ids: string[];
  covered: number;
  current: number | null;
  baseline: number | null;
  delta: number | null;
  multiple: number | null;
  reason: string;
  refs: { turn: number; value: number }[];
};
export type Review = {
  items: Item[];
  progress: number | null;
  activity: number | null;
  after: number | null;
  elapsed: number | null;
  afterIds: string[];
  unassigned: number;
};
const props = defineProps<{ review: Review; subset?: Set<string> }>();
defineEmits<{ focus: [ids: string[]] }>();
const metric = ref("uncached"),
  limit = ref(10);
const list = ref<HTMLDetailsElement>();
function showMore() {
  const firstNew = limit.value;
  limit.value += 20;
  void nextTick(() => list.value?.querySelectorAll<HTMLButtonElement>(":scope > div > button")[firstNew]?.focus());
}
const stamp = (t: number | null) =>
  t == null ? tr("未知") : new Date(t).toLocaleString(language());
const rows = computed(() =>
  props.review.items.filter(
    (r) =>
      r.metric === metric.value &&
      (!props.subset || r.ids.some((id) => props.subset?.has(id))),
  ),
);
</script>
<template>
  <details ref="list" class="turn-review">
    <summary>{{ tr("轮次增量与最近进展") }}</summary>
    <p>
      {{
        tr(
          "最近活动 {0} · 最近确认的修改 {1}",
          stamp(review.activity),
          stamp(review.progress),
        )
      }}
    </p>
    <p v-if="review.progress != null">
      {{
        tr(
          "至最近活动 {0} 秒 · 可归属 {1} Token · 未分配 {2} 个响应",
          review.elapsed ?? "—",
          review.after ?? "—",
          review.unassigned,
        )
      }}
      <button
        :disabled="!review.afterIds.length"
        @click="$emit('focus', review.afterIds)"
      >
        {{ tr("查看相关响应") }}
      </button>
    </p>
    <p>
      {{
        tr(
          "仅用已确认的修改作为进展依据。运行和等待时段未知，用量或耗时不能证明停滞。",
        )
      }}
    </p>
    <select :aria-label="tr('比较指标')" v-model="metric">
      <option value="uncached">{{ tr("非缓存输入") }}</option>
      <option value="output">{{ tr("输出") }}</option>
    </select>
    <p>
      {{
        tr(
          "按增量排序，基线取同模型此前三个可比轮次的中位数。筛选后比较所涉及的完整轮次。",
        )
      }}
    </p>
    <p v-if="!rows.length" role="status">{{ tr('没有匹配的记录') }}</p>
    <div v-for="r of rows.slice(0, limit)" :key="r.turn + r.model">
      <button @click="$emit('focus', r.ids)">
        {{ tr("第 {0} 轮", r.turn) }} · {{ r.model }} · {{ r.current ?? "—" }}
      </button>
      {{
        tr(
          "覆盖 {0}/{1} · 基线 {2}",
          r.covered,
          r.ids.length,
          r.baseline ?? "—",
        )
      }}
      <b v-if="r.delta != null"
        >{{ r.delta > 0 ? "+" : "" }}{{ r.delta }}
        {{ r.multiple == null ? "" : Number(r.multiple.toFixed(2)) + "×" }}</b
      >
      {{ tr(r.reason) }}
      <small v-for="item in r.refs" :key="item.turn">
        · {{ tr("第 {0} 轮", item.turn) }} {{ item.value }}</small
      >
    </div>
    <button v-if="rows.length > limit" @click="showMore">
      {{ tr("查看更多") }}
    </button>
  </details>
</template>
<style scoped>
.turn-review {
  margin-top: 1rem;
  overflow-wrap: anywhere;
}
.turn-review summary {
  cursor: pointer;
  font-weight: 600;
}
.turn-review div {
  padding-block: 6px;
  border-bottom: 1px solid var(--wu-divider);
}
</style>
