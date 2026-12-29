<script setup lang="ts">
import { onMounted, onBeforeUnmount, ref, useId } from "vue";
import { X } from "@lucide/vue";
import DeckButton from "./DeckButton.vue";
defineProps<{ title: string; drawer?: boolean }>();
defineEmits<{ dismiss: [] }>();
const id = useId(),
  element = ref<HTMLDialogElement>();
let opener: HTMLElement | null;
onMounted(() => {
  opener =
    document.activeElement instanceof HTMLElement
      ? document.activeElement
      : null;
  element.value?.showModal();
  element.value?.querySelector<HTMLElement>("[data-initial]")?.focus();
});
onBeforeUnmount(() => {
  element.value?.close();
  if (opener?.isConnected) opener.focus();
});
</script>
<template>
  <dialog
    ref="element"
    class="dk-dialog"
    :class="{ 'dk-drawer': drawer }"
    :aria-labelledby="id"
    @cancel.prevent="$emit('dismiss')"
  >
    <div class="dk-dialog-title">
      <h2 :id="id">{{ title }}</h2>
      <DeckButton kind="quiet" aria-label="关闭" @click="$emit('dismiss')"
        ><X
      /></DeckButton>
    </div>
    <div class="dk-dialog-body"><slot /></div>
    <div v-if="$slots.actions" class="dk-actions"><slot name="actions" /></div>
  </dialog>
</template>
