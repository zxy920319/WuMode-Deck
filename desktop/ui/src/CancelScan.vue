<script setup lang="ts">
import { ref, watch, nextTick } from "vue";
import { Square } from "@lucide/vue";
import { useInventory } from "./inventory";
import { language, tr } from "./messages";
const store = useInventory();
const confirming = ref<number>();
const button = ref<HTMLButtonElement>();
const keep = ref<HTMLButtonElement>();
watch(()=>store.state.scan_generation, () => { confirming.value = undefined; });
async function ask() {
  confirming.value = store.state.scan_generation ?? undefined;
  await nextTick();
  keep.value?.focus();
}
async function resume() {
  confirming.value = undefined;
  await nextTick();
  button.value?.focus();
}
function cancel() {
  if (confirming.value && confirming.value === store.state.scan_generation && !store.stale) void store.cancel();
  confirming.value = undefined;
}
</script>
<template>
  <button v-if="!confirming" ref="button" class="outline" :disabled="store.stale || !store.state.scan_generation" @click="ask">
    <Square :size="16" />{{ store.state.scan_generation ? tr("取消扫描") : tr("正在取消") }}
  </button>
  <div v-else role="group" data-scan-confirm @keydown.esc.stop.prevent="resume">
    <button ref="keep" class="outline" @click="resume">{{ language()==="en-US" ? "Keep scanning" : "继续扫描" }}</button>
    <button data-confirm-cancel class="outline" :disabled="store.stale" @click="cancel">{{ language()==="en-US" ? "Confirm cancellation" : "确认取消扫描" }}</button>
  </div>
</template>
