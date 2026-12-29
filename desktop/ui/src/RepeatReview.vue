<script setup lang="ts">
import { ref, computed } from "vue";
import { tr, language } from "./messages";
type Event = {
  id: string;
  turn: number;
  at: string;
  result: string;
  manual: boolean;
};
type Sequence = {
  events: Event[];
  kind: string;
  sameError: boolean;
  recovered: boolean;
  failures: number;
  afterChange: boolean;
};
export type Repeats = {
  sequences: Sequence[];
  testTurns: number;
  turns: number;
  tokens: number | null;
};
const props = defineProps<{ review: Repeats; restricted?: boolean; subset?: Set<string>; evidence?: boolean }>();
defineEmits<{ focus: [ids: string[]] }>();
const policy = ref("unknown");
const labels: Record<string, string> = {
  read: "重复读取",
  build: "重复构建",
  test: "重复测试",
  full: "重复全量测试",
  ok: "成功",
  failed: "失败",
  unknown: "未知",
};
const visible = computed(() =>
  props.review.sequences.filter(
    (s) => !props.subset || s.events.some((e) => props.subset?.has(e.id)),
  ),
);
</script>
<template>
  <details class="repeat-review" data-ux="repeat">
    <summary>{{ evidence ? (language()==="en-US" ? "View action evidence" : "查看动作依据") : tr("重复操作核对") }} · {{ visible.length }}</summary>
    <p>
      {{
        tr(
          "全程测试相关轮次 {0}/{1} · 相关响应合计 {2} Token",
          review.testTurns,
          review.turns,
          review.tokens ?? "—",
        )
      }}
    </p>
    <p>
      {{
        tr(
          "同一目标和参数，按响应去重。用量不能分摊给单个操作。可打开明细修正活动。",
        )
      }}
    </p>
    <p v-if="!visible.length">
      {{ tr("当前范围缺少可比较的操作序列。仅凭命令类别或失败数无法判断。") }}
    </p>
    <label v-if="visible.some((s) => s.kind === 'full')"
      >{{ tr("本次验证要求") }}
      <select v-model="policy">
        <option value="unknown">{{ tr("尚未核实") }}</option>
        <option :disabled="restricted" value="local">{{ tr("已核实为小改动且允许局部验证") }}</option>
        <option value="required">
          {{ tr("规定全测、稳定性验证或交付回归") }}
        </option>
      </select>
    </label>
    <article v-for="(s, i) in visible" :key="i">
      <strong>{{ tr(labels[s.kind]) }}</strong>
      <span v-if="evidence"> · {{ s.events.length }} {{ language()==="en-US" ? "events on the same target" : "次 · 同一对象与参数" }}</span>
      <span v-if="s.sameError"> · {{ tr("相同错误码") }}</span>
      <span v-else-if="s.failures > 1"> · {{ tr("错误原因未核实") }}</span>
      <span v-if="s.recovered"> · {{ tr("重试后成功") }}</span>
      <p v-if="s.sameError && !s.recovered">
        {{ tr("建议核对阻塞和已试方法") }}
      </p>
      <p v-if="s.kind === 'full' && policy === 'local' && s.afterChange && !restricted">
        {{ tr("可先运行相关测试，交付前再做完整验证。") }}
      </p>
      <p v-if="s.events.some(e=>!e.id || !e.turn)">{{ tr('缺少可核实的轮次，无法定位或分摊单次费用。') }}</p>
      <button
        v-for="(e, j) in s.events"
        :key="j"
        :disabled="!e.id || !e.turn"
        @click="$emit('focus', [e.id])"
      >
        {{ tr("第 {0} 轮", e.turn) }} · {{ tr(labels[e.result]) }}
        {{ e.at ? new Date(e.at).toLocaleString(language()) : "—" }}
        {{ e.manual ? tr("已修正") : "" }}
      </button>
    </article>
  </details>
</template>
<style scoped>
.repeat-review {
  margin-top: 1rem;
  overflow-wrap: anywhere;
}
summary {
  font-weight: 600;
  cursor: pointer;
}
article {
  padding-block: 8px;
  border-block-start: 1px solid var(--wu-divider);
}
article button {
  display: block;
  margin-block: 4px;
  white-space: normal;
  max-width: 100%;
}
select {
  max-width: 100%;
}
</style>
