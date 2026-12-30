<script setup lang="ts">
import { computed, ref } from "vue";
import WazaPicker, { type Row } from "../WazaPicker.vue";
const samples: Row[] = [
  {
    id: "1",
    version: 1,
    title: "评审项目",
    snippet: "先核对项目的目标，再列出三个关键风险。",
    effect: true,
  },
  {
    id: "2",
    version: 1,
    title: "整理待办",
    snippet: "将以下会议记录整理成任务清单。",
    effect: false,
  },
];
const pins = ref<string[]>(["1"]),
  query = ref(""),
  result = ref("");
const rows = computed(() =>
  samples.filter((r) => (r.title + r.snippet).includes(query.value)),
);
function toggle(row: Row) {
  pins.value = pins.value.includes(row.id)
    ? pins.value.filter((i) => i !== row.id)
    : [row.id, ...pins.value];
}
</script>
<template>
  <WazaPicker
    v-model="query"
    :rows="rows"
    :pins="pins"
    :recent="['2']"
    :busy="false"
    :retry="false"
    note=""
    @pin="toggle"
    @select="result = '模拟复制 ' + $event.title"
    @cancel="result = '已取消'"
  >
    <template #actions="{ row }"
      ><button v-if="row.effect" @click="result = '模拟缓存 ' + row.title">
        缓存
      </button></template
    >
  </WazaPicker>
  <p aria-live="polite">{{ result }}</p>
</template>
