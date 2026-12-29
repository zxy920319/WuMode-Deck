<script setup lang="ts">
import { nextTick, onMounted, onUnmounted, ref } from "vue";
import Worktrees from "./Worktrees.vue";
import WorkspaceOverview from "./WorkspaceOverview.vue";

import { provideHub } from "./hubPresence";
import { invoke } from "@tauri-apps/api/core";
import { useNavigation, type Destination } from "./deckNavigation";
import { locale } from "./i18n";
provideHub();
const unavailable = ref(false);
const go = useNavigation(true, async (d:Destination) => {
  unavailable.value = false;
  if (d.page === "workspaces" || d.page==="trees" && d.path) return manage(d.path);
  await showOverview();
  if (overview.value) home.value?.navigate(d);
  else unavailable.value=true;
},()=>unavailable.value=true);
async function route(e?:Event) {
  try {
    const target=await invoke("deck_destination");
    if (target) return go(target);
  } catch { /* Older shells can still show the overview. */ }
  if(e) await showOverview();
}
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
  void route();
  window.addEventListener("wumode-overview", route);
  window.addEventListener("wumode-pending", showPending);
  window.addEventListener("wumode-manage", showManage);
});
onUnmounted(() => {
  window.removeEventListener("wumode-overview", route);
  window.removeEventListener("wumode-pending", showPending);
  window.removeEventListener("wumode-manage", showManage);
});
</script>
<template>
  <div v-if="unavailable" role="alert">{{ locale === "en-US" ? "Finish editing or retry opening the window." : "请先完成编辑，或重试打开窗口。" }} <button @click="unavailable=false">×</button></div>
  <WorkspaceOverview
    v-if="visited"
    ref="home"
    v-show="overview"
    :active="overview"
    @manage="manage"
  />
  <Worktrees
    v-if="opened"
    ref="manager" :search-active="!overview"
    v-show="!overview"
    @overview="showOverview"
  />
</template>
