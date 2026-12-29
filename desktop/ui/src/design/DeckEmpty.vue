<script setup lang="ts">
defineProps<{ title: string; detail: string }>();
</script>
<template>
  <div class="dk-empty">
    <slot name="icon" />
    <h2>{{ title }}</h2>
    <p>{{ detail }}</p>
    <slot />
  </div>
</template>
