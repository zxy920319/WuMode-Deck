<script setup lang="ts">
import { inject, ref, watch, onBeforeUnmount, type Ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { language, tr } from "./messages";
const t = (zh: string, en: string) => (language() === "en-US" ? en : zh);
defineProps<{ processCount?: number | null; services?: string[] }>();
const hub = inject<Ref<boolean>>("hubConfigured", ref(true));
type Instance = {
  project: string;
  request: string;
  agent: string;
  ticket: string | null;
  key: string | null;
};
type Tree = { id: string; project: string; branch?: string; tree_unverified?: boolean };
const trees = ref<Tree[]>([]),
  items = ref<Instance[]>([]);
const busy = ref(false),
  issue = ref(""),
  loaded = ref(false);
let turn = 0,
  timer = 0;
function reset() {
  ++turn;
  clearTimeout(timer);
  trees.value = [];
  items.value = [];
  issue.value = "";
  busy.value = loaded.value = false;
}
watch(hub, reset);
function hide() {
  if (document.hidden) reset();
}
document.addEventListener("visibilitychange", hide);
onBeforeUnmount(() => {
  reset();
  document.removeEventListener("visibilitychange", hide);
});
async function read() {
  if (busy.value) return;
  reset();
  busy.value = true;
  const id = turn;
  const [inventory, bindings] = await Promise.allSettled([
    invoke<{ items: Tree[]; partial?: boolean }>("workspace_read", {
      source: "trees",
    }),
    hub.value
      ? invoke<{ items: Instance[] } | null>("tool_instances", {
          refresh: false,
        })
      : Promise.resolve(null),
  ]);
  if (id !== turn) return;
  if (inventory.status === "fulfilled" && Array.isArray(inventory.value?.items))
    trees.value = inventory.value.items.filter(
      (r) => r.id && r.project && !r.tree_unverified,
    );
  if (bindings.status === "fulfilled" && Array.isArray(bindings.value?.items))
    items.value = bindings.value.items.filter(
      (r) => r.project && r.request && r.agent,
    );
  if (
    inventory.status === "rejected" ||
    !Array.isArray(inventory.value?.items) ||
    inventory.value.partial ||
    bindings.status === "rejected" ||
    (hub.value && !Array.isArray(bindings.value?.items))
  )
    issue.value = t(
      "部分来源未能核对，请重新读取。",
      "Some sources were unavailable. Try again.",
    );
  busy.value = false;
  loaded.value = true;
  timer = window.setTimeout(() => {
    reset();
    issue.value = t(
      "关联记录已过期，请重新读取。",
      "Links expired. Refresh to check again.",
    );
  }, 15000);
}
function go(detail: string | { page: string; id?: string; request?: string }) {
  window.dispatchEvent(new CustomEvent("deck-go", { detail }));
}
</script>
<template>
  <section data-monitor-sources>
    <h2>{{ t("项目与资源归属", "Project and resource links") }}</h2>
    <button class="outline" :disabled="busy" @click="read">
      {{ busy ? tr("正在读取…") : t("核对本机登记", "Check local records") }}
    </button>
    <p v-if="issue" role="status">{{ issue }}</p>
    <p v-if="loaded && !trees.length && !items.length">
      {{
        t(
          "暂无可核实的项目关联。请先盘点工作树。",
          "No verified project links. Scan worktrees first.",
        )
      }}
    </p>
    <ul v-if="loaded">
      <li v-for="r in trees" :key="r.id">
        <button class="wu-link" @click="go({ page: 'trees', id: r.id })">
          {{ r.project }} · {{ r.branch || t("工作树", "Worktree") }} ·
          {{ t("查看工作树", "View worktree") }}
        </button>
      </li>
      <li v-for="r in items" :key="r.request">
        <button
          class="wu-link"
          @click="go({ page: 'tasks', request: r.request })"
        >
          {{ r.project }} · {{ r.agent }} ·
          {{ r.key || r.ticket || r.request }} ·
          {{ t("查看任务", "View task") }}
        </button>
      </li>
    </ul>
    <h3>{{ t("未归属的资源", "Unattributed resources") }}</h3>
    <p v-if="processCount != null">{{ t("全机进程总数，未按项目分摊","System process total, not assigned to projects") }} · {{ processCount }}</p>
    <p v-if="services?.length">{{ t("未核实项目归属的系统服务","System services with no verified project link") }} · {{ services.join(" · ") }}</p>
    <p>
      {{
        t(
          "系统采样与端口监听不能证明项目归属。请在项目与资源中按程序路径、任务登记和进程创建时间核对。",
          "System samples and listening ports alone cannot identify a project. Check program paths, task records and process start times under Project resources.",
        )
      }}
    </p>
    <button class="outline" @click="go('processes')">
      {{ tr("查看本机进程") }}
    </button>
    <button class="outline" @click="go('trees')">{{ tr("项目与资源") }}</button>
  </section>
</template>
<style scoped>
section {
  padding: 16px;
  border: 1px solid #8794ab55;
  border-radius: 12px;
  overflow-wrap: anywhere;
}
button {
  margin: 0 6px 6px 0;
  max-width: 100%;
  overflow-wrap: anywhere;
}
ul {
  max-height: 210px;
  overflow: auto;
}
</style>
