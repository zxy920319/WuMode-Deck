<script setup lang="ts">
import { computed } from "vue";
import { group, reason, type Review } from "./delegationReview";
import { tr, language } from "./messages";
import ExecutionContext from "./ExecutionContext.vue";
type Row = {
  cursor: number[];
  phase: string;
  pending: number;
  request: string;
  ticket: string;
  tool: string;
  started: number;
  review?: Review;
};
const props = defineProps<{
  rows: Row[];
  labels: Record<string, string>;
  loading: boolean;
  failed: boolean;
}>();
const groups = computed(() =>
  ["待核对", "观察中", "无需续跑"].map((label, i) => ({
    label,
    rows: props.rows.filter((row) => group(row.review) === i),
  })),
);
</script>
<template>
  <section class="wu-panel delegated" :aria-label="tr('委托核对')" :aria-busy="loading">
    <p class="meta">{{ tr("最近 100 条本机委托 · 只读核对，不启动工具。") }}</p>
    <p role="status" v-if="loading || failed || !rows.length">
      {{
        tr(
          loading
            ? "正在读取本机记录…"
            : failed
              ? "无法核对本机记录，请刷新重试。"
              : "暂无本机受托任务",
        )
      }}
    </p>
    <template v-else>
      <details
        v-for="(g, i) in groups"
        :key="g.label"
        :open="i === 0 && g.rows.length > 0"
      >
        <summary>{{ tr(g.label) }} · {{ g.rows.length }}</summary>
        <article
          v-for="row in g.rows"
          :key="row.cursor.join('-') + '-' + row.review?.epoch"
        >
          <b>{{ row.tool.toUpperCase() }} · {{ tr(reason(row.review)) }}</b>
          <p class="meta">
            {{ tr("工单 {0}", row.ticket) }} ·
            {{
              new Date(
                (row.review?.last_at ?? row.started) * 1000,
              ).toLocaleString(language())
            }}
          </p>
          <p class="meta">
            {{
              tr("请求 {0} · 第 {1} 代", row.request, row.review?.epoch ?? "—")
            }}
          </p>
          <ExecutionContext
            :cursor="row.cursor"
            :phase="row.phase"
            :pending="row.pending"
            :labels="labels"
            :expected="{
              request: row.request,
              epoch: row.review?.epoch,
              review: row.review,
            }"
          />
        </article>
      </details>
    </template>
  </section>
</template>
<style scoped>
.delegated {
  overflow-wrap: anywhere;
  padding: 14px 20px;
}
.delegated details + details { border-top: 1px solid var(--wu-divider); }
.delegated summary:focus-visible { outline-offset: 2px; }
.delegated .meta { padding: 0; font-variant-numeric: tabular-nums; }
.delegated summary {
  padding: 10px 0;
  cursor: pointer;
  font-weight: 600;
}
.delegated article {
  padding: 12px 0;
  border-top: 1px solid var(--wu-border, #ded9e9);
}
.delegated p {
  margin-block: 5px;
}
</style>
