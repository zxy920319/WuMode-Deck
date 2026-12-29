<script setup lang="ts">
import { info } from "./catalogue";
import { tr } from "./messages";
defineProps<{ protectionOnly?: boolean }>();
function go(id: string) {
  window.dispatchEvent(new CustomEvent("deck-go", { detail: id }));
}
</script>
<template>
  <div class="storage-related" :aria-label="tr('相关功能')" role="group">
    <button
      type="button"
      class="outline"
      v-for="id in protectionOnly ? ['policies'] : ['policies', 'restore']"
      :key="id"
      :data-review-link="id"
      @click="go(id)"
    >
      <component :is="info(id).icon" />{{ info(id).title }}
    </button>
  </div>
</template>
<style scoped>
.storage-related {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
  margin: 10px 0 14px;
}
.storage-related button {
  display: inline-flex;
  align-items: center;
  gap: 7px;
  min-height: 34px;
  padding: 5px 10px;
}
.storage-related svg {
  width: 16px;
  height: 16px;
}
</style>
