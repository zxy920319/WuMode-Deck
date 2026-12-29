<script setup lang="ts">
import { LoaderCircle } from "@lucide/vue";
withDefaults(
  defineProps<{
    kind?: "primary" | "secondary" | "quiet" | "danger" | "destructive";
    busy?: boolean;
    disabled?: boolean;
    type?: "button" | "submit";
  }>(),
  { kind: "secondary", type: "button" },
);
</script>
<template>
  <button
    :type="type"
    class="dk-button"
    :class="'dk-' + kind"
    :disabled="disabled || busy"
    :aria-busy="busy || undefined"
  >
    <LoaderCircle v-if="busy" class="dk-spin" /><slot />
  </button>
</template>
