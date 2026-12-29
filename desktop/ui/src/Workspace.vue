<script setup lang="ts">
import { nextTick, onMounted, onUnmounted, ref } from "vue";
import Worktrees from "./Worktrees.vue";
import WorkspaceOverview from "./WorkspaceOverview.vue";

import { provideHub } from "./hubPresence";
provideHub();
const overview = ref(new URLSearchParams(location.search).has("overview"));
const home = ref<InstanceType<typeof WorkspaceOverview>>();
const manager = ref<InstanceType<typeof Worktrees>>();
const opened = ref(!overview.value);
const visited = ref(overview.value);
async function manage(path = "") {
  const switching = overview.value;
  opened.value = true;
  overview.value = false;
  await nextTick();
  if (switching && !overview.value) manager.value?.focusPage();
  if (path && !overview.value) await manager.value?.reveal(path);
}
async function showOverview() {
  if (overview.value || (manager.value && !manager.value.canLeave())) return;
  visited.value = true;
  overview.value = true;
  await nextTick();
  if (overview.value) home.value?.restoreFocus();
}
async function showPending() {
  await manage();
  await manager.value?.revealPending();
}
const showManage = () => void manage();
onMounted(() => {
  window.addEventListener("wumode-overview", showOverview);
  window.addEventListener("wumode-pending", showPending);
  window.addEventListener("wumode-manage", showManage);
});
onUnmounted(() => {
  window.removeEventListener("wumode-overview", showOverview);
  window.removeEventListener("wumode-pending", showPending);
  window.removeEventListener("wumode-manage", showManage);
});
</script>
<template>
  <WorkspaceOverview
    v-if="visited"
    ref="home"
    v-show="overview"
    :active="overview"
    @manage="manage"
  />
  <Worktrees
    v-if="opened"
    ref="manager"
    v-show="!overview"
    @overview="showOverview"
  />
</template>
