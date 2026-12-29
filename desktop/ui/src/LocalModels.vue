<script setup lang="ts">
import { tr, displayMessage, language } from "./messages";
import { ref, computed, watch, onBeforeUnmount } from "vue";
import { useOllamaNames } from "./ollamaSession";
import { invoke } from "@tauri-apps/api/core";
import ModelStatus from "./ModelStatus.vue";
const emit = defineEmits<{locate:[]}>();
let active = true;
onBeforeUnmount(() => active = false);
const props = defineProps<{ generation: number; now: number }>();
type Result = { names: string[]; at_ms: number };
const result = useOllamaNames();
const busy = ref(false);
const message = ref("未连接模型服务");
const expired = ref(false);
watch(
  result,
  (r, _, cleanup) => {
    const left = (r?.at_ms ?? 0) + 15000 - Date.now();
    expired.value = left <= 0;
    if (left > 0) {
      const timer = setTimeout(() => {
        expired.value = true;
      }, left);
      cleanup(() => clearTimeout(timer));
    }
  },
  { immediate: true },
);
async function query() {
  if (busy.value) return;
  busy.value = true;

  message.value = "等待本机确认与查询";
  try {
    const r = await invoke<Result>("local_residents", {
      generation: props.generation,
    });
    if (!active || (result.value && result.value.at_ms > r.at_ms)) return;
    const left = r.at_ms + 15000 - Date.now();
    if (left <= 0 || left > 15000) throw Error();
    result.value = r;
    message.value = "";
  } catch (e) {
    message.value =
      e === "denied"
        ? "本次未授权读取"
        : e === "busy"
          ? "已有模型请求进行中"
          : "无法核实本机 Ollama 状态";
  } finally {
    busy.value = false;
  }
}
const readings = computed(() => {
  const r = result.value;
  if (!r) return [];
  const signal = { at_ms: r.at_ms, ttl_ms: 15000, value: true };
  return (r.names.length ? r.names : ["无驻留模型"]).map((model) => ({
    device: "本机",
    source: "Ollama /api/ps",
    model,
    generation: props.generation,
    health: signal,
    resident: { ...signal, value: !!r.names.length },
  }));
});
</script>
<template>
  <button class="outline" :disabled="busy" @click="query">
    {{
      result ? tr("重新读取本机 Ollama 状态") : tr("读取一次本机 Ollama 状态")
    }}
  </button>
  <button v-if="result" class="wu-link" @click="emit('locate')">{{ language() === 'en-US' ? 'Open local Ollama card' : '定位到本机 Ollama 卡片' }}</button>
  <p v-if="result && message && message !== '未连接模型服务'" role="status">
    {{ displayMessage(message) }}
  </p>
  <ModelStatus
    v-if="!result && message === '未连接模型服务'"
    connection="unconfigured"
    :now="now"
  />
  <p v-else-if="!result" role="status">{{ displayMessage(message) }}</p>
  <p v-else-if="expired || now - result.at_ms >= 15000">
    {{ tr("上次查询 {0}", new Date(result.at_ms).toLocaleTimeString()) }} ·
    {{ result.names.join("、") || tr("无驻留模型") }} ·
    {{ tr(" 本次模型状态已过期，请重新读取。 ") }}
  </p>
  <template v-else>
    <ModelStatus
      v-for="r in readings"
      :key="r.model"
      connection="connected"
      :target="r"
      :device-label="tr('本机')"
      :model-label="result.names.length ? undefined : tr('无驻留模型')"
      :reading="r"
      :now="Math.max(now, r.health.at_ms)"
    />
  </template>
</template>
