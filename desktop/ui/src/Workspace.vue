<script setup lang="ts">
import { nextTick, onMounted, onUnmounted, ref } from "vue";
import Worktrees from "./Worktrees.vue";
import WorkspaceOverview from "./WorkspaceOverview.vue";

import { provideHub } from "./hubPresence";
import { invoke } from "@tauri-apps/api/core";
import { useNavigation, type Destination } from "./deckNavigation";
import { locale } from "./i18n";
const {refresh: refreshHub}=provideHub();
const unavailable = ref(false);
let navigation = 0;
const go = useNavigation(true, async (d:Destination) => {
  const revision = ++navigation;
  unavailable.value = false;
  if (d.page === "cache" || d.page === "appdata" || d.page === "automation") {
    if (!overview.value && manager.value && !manager.value.canLeave()) {
      unavailable.value=true;
      return false;
    }
    if (d.projectRoot || d.project) {
      await showOverview();
      if (revision !== navigation || !overview.value) return false;
      await home.value?.verifyProject();
      if (revision !== navigation) return false;
      if (!home.value || home.value.navigate({...d,page:"overview"}) === false) return false;
    } else if (overview.value && home.value?.project) await home.value.verifyProject();
    else await home.value?.projectsReady();
    if (revision !== navigation) return false;
    await manage();
    if (revision !== navigation || overview.value) return false;
    return manager.value?.revealFeature(d.page, home.value?.projectPath);
  }
  if (d.page === "workspaces" || d.page==="trees" && d.path) return manage(d.path);
  await showOverview();
  // A native deep link may arrive ahead of the first local project inventory
  // and permission read. Resolve both before picking an execution budget.
  if(d.projectRoot && overview.value) await home.value?.verifyProject();
  if (d.page==="budget") await Promise.all([refreshHub(),home.value?.projectsReady()]);
  if (revision !== navigation) return false;
  if (overview.value) return home.value?.navigate(d);
  else {unavailable.value=true;return false;}
},()=>unavailable.value=true);
async function route(e?:Event) {
  const request = ++navigation;
  try {
    const target=await invoke("deck_destination");
    if (request!==navigation) return;
    if (target) return go(target);
  } catch { if(request!==navigation)return; if (e) {unavailable.value=true;return;} }
  if(e) await go({page:"overview"});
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
function back(e:KeyboardEvent) {
  if (e.key!=="Escape" || e.isComposing || e.defaultPrevented || e.repeat ||
      document.querySelector("dialog[open], [role=dialog][aria-modal=true]") || (e.target instanceof HTMLElement && e.target.matches("input,textarea,select,[contenteditable=true]"))) return;
  if (!overview.value && manager.value?.canLeave()) {
    e.preventDefault();
    void showOverview();
  } else if (overview.value && home.value) {
    e.preventDefault();
    if (!home.value.goBack()) void home.value.returnToMain();
  }
}
onMounted(() => {
  window.addEventListener("keydown", back);
  void route();
  window.addEventListener("wumode-overview", route);
  window.addEventListener("wumode-pending", showPending);
  window.addEventListener("wumode-manage", showManage);
});
onUnmounted(() => {
  navigation++;
  window.removeEventListener("keydown", back);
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
    @scope-change="navigation++"
  />
  <Worktrees management
    v-if="opened && !overview"
    :project-path="home?.projectPath" :scope-unavailable="home?.scopeUnavailable"
    ref="manager" :search-active="!overview"
    v-show="!overview"
    @overview="showOverview"
  />
</template>
