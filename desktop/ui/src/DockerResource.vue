<script setup lang="ts">
import { computed } from "vue";
import type { Report } from "./dockerSession";
import { displayMessage, tr } from "./messages";
const props = defineProps<{
  report: Report;
  index?: number;
  days: number;
  source: string;
  stale?: boolean;
}>();
const rows = computed(() => props.report[1].rows);
const row = computed(() => props.index == null ? undefined : rows.value[props.index]);
const linked = computed(() => {
  const item = row.value;
  if (!item) return [];
  if (item.kind === "container")
    return rows.value.filter(r => r.references?.some(id => item.id.startsWith(id))).map(r => r.name + " · " + r.id);
  return (item.references || []).map(id => {
    const matches = rows.value.filter(r => r.kind === "container" && r.id.startsWith(id));
    return matches.length === 1 ? matches[0].name + " · " + matches[0].id : id;
  });
});
const duplicate = computed(() => !!row.value && rows.value.some((r,i) =>
  i !== props.index && r.kind === row.value!.kind && r.id === row.value!.id));
</script>
<template>
  <details data-docker-detail class="resource">
    <summary>{{ tr('引用与移除影响') }}</summary>
    <p>{{ source }} · {{ tr('快照 {0}', report[0]) }}</p>
    <p v-if="stale">{{ tr('历史快照，操作前需重新读取。') }}</p>
    <template v-if="row">
      <b>{{ row.name }}</b>
      <code>{{ row.id }}</code>
      <p v-if="row.kind === 'container'">{{ tr('快照中可核实的镜像和卷，包含上游镜像。容器默认保护，运行中不可移除。') }}</p>
      <p v-else-if="!row.references">{{ tr('引用关系未核实。') }}</p>
      <p v-else-if="linked.length">{{ tr('以下容器存在关联，包含已停止容器。不可移除。') }}</p>
      <p v-else>{{ tr('快照中未发现容器引用。') }}</p>
      <ul v-if="linked.length"><li v-for="name in linked" :key="name">{{ name }}</li></ul>
      <p v-if="duplicate">{{ tr('同一标识有多个名称，不能单独移除。') }}</p>
      <p v-else-if="row.protected || !row.eligible">{{ tr('已保护或不满足移除条件。') }} {{ displayMessage(row.state) }}</p>
      <p v-else>{{ tr('移除前会复核标识、引用和保护状态。') }}</p>
    </template>
    <p>{{ tr('仅构建缓存按超过 {0} 天未使用筛选，镜像和卷按引用核对。移除不会进入隔离区。', days) }}</p>
  </details>
</template>
<style scoped>
.resource {font-size:14px; margin-block:6px; overflow-wrap:anywhere; white-space:normal}
.resource summary {cursor:pointer;color:var(--wu-accent)}
.resource code {display:block; user-select:all}
.resource p {margin-block:5px}
.resource ul {padding-inline-start:18px}
</style>
