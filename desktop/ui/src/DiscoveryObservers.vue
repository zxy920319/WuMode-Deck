<script setup lang="ts">
import { ref, onMounted, onBeforeUnmount } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { MessagesSquare, ChevronRight } from "@lucide/vue";
import { t, time, useRelativeTime } from "./discoveryState";
defineProps<{ empty: boolean }>();
type Summary = {
  ref: string;
  title?: string;
  project?: string;
  state?: string;
  agent?: string;
  time?: number;
};
const ago = useRelativeTime();
const rows = ref<Summary[]>([]),
  error = ref(false),
  loading = ref(false);
let serial = 0;
async function read() {
  if (loading.value || document.hidden) return;
  loading.value = true;
  const token = ++serial;
  try {
    // Native main-window summaries omit prompts, file paths and usage details.
    const result = await invoke<{ items: Summary[]; partial?: boolean }>(
      "workspace_read",
      { source: "sessions" },
    );
    if (token !== serial) return;
    if (!Array.isArray(result?.items)) throw Error();
    error.value = !!result.partial;
    rows.value = result.items.filter((r) => !!r.ref).slice(0, 20);
  } catch {
    if (token === serial) error.value = true;
  } finally {
    if (token === serial) loading.value = false;
  }
}
function visible() {
  serial++;
  loading.value = false;
  rows.value = [];
  if (!document.hidden) void read();
}
function view(id: string) {
  window.dispatchEvent(
    new CustomEvent("deck-go", { detail: { page: "sessions", id } }),
  );
}
onMounted(() => {
  document.addEventListener("visibilitychange", visible);
  void read();
});
onBeforeUnmount(() => {
  serial++;
  document.removeEventListener("visibilitychange", visible);
});
</script>
<template>
  <p v-if="error" class="empty-note" role="status">
    {{ t("旁观会话暂不完整。", "Some observed sessions are unavailable.") }}
    <button class="text" :disabled="loading" @click="read">
      {{ t("重试", "Retry") }}
    </button>
  </p>
  <p v-else-if="empty && !loading && !rows.length" class="empty-note">
    {{
      t(
        "创建第一个任务后，可以在这里继续会话。",
        "Create your first task to continue sessions here.",
      )
    }}
  </p>
  <button class="row" v-for="r of rows" :key="r.ref" @click="view(r.ref)">
    <span class="symbol ocean"><MessagesSquare /></span
    ><span class="name"
      ><strong>{{ r.title || r.ref }}</strong>
      <small>{{
        [r.project, r.agent].filter(Boolean).join(" · ")
      }}</small></span
    >
    <span>{{
      [t("只读", "View only"), r.state].filter(Boolean).join(" · ")
    }}</span>
    <span class="time" :title="time((r.time ?? 0) * 1000)">{{
      ago((r.time ?? 0) * 1000)
    }}</span><ChevronRight />
  </button>
</template>
