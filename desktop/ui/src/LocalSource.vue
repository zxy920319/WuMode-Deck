<script setup lang="ts">
import { computed, onMounted, onBeforeUnmount, ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { tr } from "./messages";

type Config = { name: string; endpoint: { port: number; protocol: string } };
type Menu = { config: Config; models: { id: string; name: string }[] };
const props = defineProps<{
  purpose: "inventory" | "review";
  current?: Config;
  busy: boolean;
}>();
const choice = defineModel<string>({ required: true });
const emit = defineEmits<{ ready: [ready: boolean] }>();
const menu = ref<Menu>();
const activeName = computed(() =>
  choice.value
    ? menu.value?.models.find((model) => model.id === choice.value)?.name
    : menu.value?.config.name,
);
const loading = ref(false);
const message = ref("");
let generation = 0;
async function load(refresh: boolean) {
  const turn = ++generation;
  emit("ready", false);
  choice.value = "";
  message.value = "";
  loading.value = true;
  menu.value = undefined;
  try {
    const data = await invoke<Menu | null>("local_analysis_sources", {
      purpose: props.purpose,
      refresh,
    });
    if (turn !== generation) return;
    if (!data) {
      message.value = "请先单独设置本机模型。";
      return;
    }
    const before = props.current;
    if (
      before &&
      (before.name !== data.config.name ||
        before.endpoint.port !== data.config.endpoint.port ||
        before.endpoint.protocol !== data.config.endpoint.protocol)
    ) {
      message.value = "设置已更改，请重新打开。";
      return;
    }
    menu.value = data;
    emit("ready", true);
    if (refresh && !data.models.length)
      message.value = "没有其他可用的本机模型。";
  } catch {
    if (turn === generation)
      message.value = "未取得模型列表，请确认授权和本机服务。";
  } finally {
    if (turn === generation) loading.value = false;
  }
}
onMounted(() => {
  if (props.current) {
    menu.value = { config: props.current, models: [] };
    emit("ready", true);
  } else void load(false);
});
onBeforeUnmount(() => {
  ++generation;
});
</script>
<template>
  <div class="local-source">
    <span v-if="menu"
      >{{ tr("回环服务，可能转发") }} · 127.0.0.1:{{
        menu.config.endpoint.port
      }}
      · {{ activeName }}</span
    >
    <button
      class="outline"
      type="button"
      :disabled="busy || loading"
      @click="load(!!menu)"
    >
      {{ tr(menu ? "查看本次可选模型" : "重新读取设置") }}
    </button>
    <select
      v-if="menu?.models.length"
      :aria-label="tr('仅本次使用')"
      v-model="choice"
      :disabled="busy || loading"
    >
      <option value="">{{ tr("已保存 · {0}", menu.config.name) }}</option>
      <option v-for="m in menu.models" :key="m.id" :value="m.id">
        {{ tr("仅本次 · {0}", m.name) }}
      </option>
    </select>
    <small v-if="choice && purpose === 'inventory'">{{
      tr("本次不带入或保存历史问答。")
    }}</small>
    <small v-if="message" role="status">{{ tr(message) }}</small>
  </div>
</template>
<style scoped>
.local-source {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px;
  margin: 8px 0;
  overflow-wrap: anywhere;
}
select {
  min-width: 0;
  max-width: 100%;
}
</style>
