<script setup lang="ts">
import { invoke } from "@tauri-apps/api/core";
import { ref, watch } from "vue";
import { tr } from "./messages";

type Bucket = {date:string;ids:string[];covered:string[];input:number;cached:number;uncached:number;rate:number|null};
type Trend = {summary:Bucket;groups:Bucket[];missingTime:number;opening:number;unknown:number};
const props = defineProps<{session:string;version:number;models:string[]}>();
defineEmits<{focus:[ids:string[]]}>();
const open = ref(false), period = ref("day"), model = ref(""), offset = ref(-new Date().getTimezoneOffset());
const trend = ref<Trend>(), failed = ref(false);
let serial = 0;
const rate = (b:Bucket) => b.rate == null ? "—" : Number(b.rate.toFixed(2)) + "%";
watch([open,period,model,offset,()=>props.version], async () => {
  const request = ++serial;
  trend.value = undefined;
  failed.value = false;
  if (!open.value) return;
  try {
    const data = await invoke<Trend>("token_meter",{request:{
      action:"cache_trend",harness:"codex",session:props.session,version:props.version,
      model:model.value,period:period.value,offset:offset.value
    }});
    if (serial === request) trend.value = data;
  } catch {
    if (serial === request) failed.value = true;
  }
});
</script>
<template>
  <details class="tm-trend" @toggle="open = ($event.target as HTMLDetailsElement).open">
    <summary>{{ tr("输入缓存命中率") }} · Codex <b v-if="trend">{{ rate(trend.summary) }}</b></summary>
    <div v-if="open" class="tm-actions">
      <select v-model="period" :aria-label="tr('时间分组')">
        <option value="day">{{ tr('按日') }}</option><option value="week">{{ tr('按周') }}</option>
      </select>
      <select v-model.number="offset" :aria-label="tr('时区偏移')">
        <option v-for="i in 105" :key="i" :value="(i - 49)*15">UTC{{ i >= 49 ? '+' : '' }}{{ (i-49)/4 }}</option>
      </select>
      <select v-model="model" :aria-label="tr('筛选模型')">
        <option value="">{{ tr('全部模型') }}</option>
        <option v-for="m of models.filter(Boolean)" :key="m" :value="m">{{ m }}</option>
      </select>
    </div>
    <p v-if="failed" role="alert">{{ tr("会话已更新或移除，请重新读取。") }}</p>
    <template v-if="trend">
      <p>{{ tr('读取 {0} / 可比输入 {1} · 非缓存输入 {2} · 覆盖 {3}/{4}',trend.summary.cached,trend.summary.input,trend.summary.uncached,trend.summary.covered.length,trend.summary.ids.length) }}</p>
      <p>{{ tr('缺少时间 {0} · 期初累计 {1} · 字段缺失或口径未知 {2}。旧记录可重新导入核对。',trend.missingTime,trend.opening,trend.unknown) }}</p>
      <div v-for="b in trend.groups" :key="b.date">
        <button @click="$emit('focus',b.ids)">{{ b.date || tr("时间未知") }} · {{ rate(b) }} · {{ b.cached }}/{{ b.input }} · {{ tr('非缓存输入') }} {{ b.uncached }}</button>
        <button :disabled="!b.covered.length" @click="$emit('focus',b.covered)">{{ tr('可比响应 {0}/{1}',b.covered.length,b.ids.length) }}</button>
      </div>
    </template>
  </details>
</template>
<style scoped>
.tm-trend { padding-block: 12px; }
.tm-trend summary { cursor:pointer; font-weight:600; }
.tm-trend div { display:flex; flex-wrap:wrap; gap:6px; margin-block:8px; }
.tm-trend button, .tm-trend select { max-width:100%; overflow-wrap:anywhere; white-space:normal; }
</style>
