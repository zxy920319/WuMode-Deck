<script setup lang="ts">
defineProps<{ label: string; options: readonly string[] }>();
const current = defineModel<number>({ required: true });
</script>
<template>
  <div class="dk-choice" role="group" :aria-label="label">
    <button
      v-for="(item, i) in options"
      :key="item"
      type="button"
      :aria-pressed="current === i"
      @click="current = i"
    >
      {{ item }}
    </button>
  </div>
</template>
