<script setup lang="ts">
import { Info, CircleCheck, TriangleAlert, CircleAlert } from "@lucide/vue";
withDefaults(
  defineProps<{ tone?: "info" | "success" | "warning" | "error" }>(),
  { tone: "info" },
);
const icons = {
  info: Info,
  success: CircleCheck,
  warning: TriangleAlert,
  error: CircleAlert,
};
</script>
<template>
  <div
    :role="tone === 'error' ? 'alert' : 'status'"
    class="dk-notice"
    :class="'dk-' + tone"
  >
    <component :is="icons[tone]" />
    <div><slot /></div>
  </div>
</template>
