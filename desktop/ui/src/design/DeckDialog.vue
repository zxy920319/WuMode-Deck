<script setup lang="ts">
import { onMounted, onBeforeUnmount, ref, useId } from "vue";
import { locale } from "../i18n";
import { X } from "@lucide/vue";
import DeckButton from "./DeckButton.vue";
defineProps<{ title: string; drawer?: boolean }>();
defineEmits<{ dismiss: [] }>();
const id = useId(),
  element = ref<HTMLDialogElement>();
let opener: HTMLElement | null;
function wrapFocus(event: KeyboardEvent) {
  const dialog = element.value;
  if (!dialog || event.key !== "Tab" || event.defaultPrevented || event.isComposing) return;
  if ((event.target as Element).closest("dialog") !== dialog) return;
  const stops = Array.from(dialog.querySelectorAll<HTMLElement>(
    'a[href],button,input,textarea,select,[tabindex],[contenteditable="true"]',
  )).filter(el => el.tabIndex >= 0 && !el.matches(":disabled") &&
    !el.closest("[inert]") && el.checkVisibility({ visibilityProperty: true }) &&
    el.closest("dialog") === dialog);
  const first = stops[0], last = stops.at(-1);
  if (!first || !last) return;
  if (document.activeElement === (event.shiftKey ? first : last)) {
    event.preventDefault();
    (event.shiftKey ? last : first).focus();
  }
}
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
    @keydown="wrapFocus"
    @cancel.prevent="$emit('dismiss')"
  >
    <div class="dk-dialog-title">
      <h2 :id="id">{{ title }}</h2>
      <DeckButton kind="quiet" :aria-label="locale==='en-US'?'Close':'关闭'" @click="$emit('dismiss')"
        ><X
      /></DeckButton>
    </div>
    <div class="dk-dialog-body"><slot /></div>
    <div v-if="$slots.actions" class="dk-actions"><slot name="actions" /></div>
  </dialog>
</template>
