<script setup lang="ts">
import { tr, displayMessage } from "./messages";
import Feedback from "./Feedback.vue";
import { nextTick, onMounted, onUnmounted, ref, watch } from "vue";
import { invoke } from "@tauri-apps/api/core";
const props = defineProps<{ cursor: number[]; hidden?: () => boolean }>();
const hidden = () => props.hidden?.();
type View = {
  key: string;
  ticket: string;
  description: string;
  automatic: boolean;
  phase: string;
  reason?: string;
};
const actions = ref<HTMLElement>();
const job = ref<View | null>(null),
  message = ref(""),
  checking = ref(false),
  busy = ref(false);
let timer: ReturnType<typeof setTimeout>,
  version = 0,
  active = true;
async function run(action = "read", background = false) {
  const n = ++version;
  clearTimeout(timer);
  busy.value = true;
  checking.value = !background;
  if (!background) message.value = "";
  try {
    const next = await invoke<View | null>("checkout_removal", {
      cursor: props.cursor,
      action,
      key: job.value?.key ?? "",
    });
    if (n === version) {
      job.value = next;
      message.value = next?.reason ?? "";
    }
  } catch (e) {
    if (n === version) message.value = String(e);
  } finally {
    if (n === version && active) {
      busy.value = checking.value = false;
      if (!hidden() && !document.hidden)
        timer = setTimeout(() => void run("read", true), 15000);
      if (!hidden() && !background && action !== "read") {
        await nextTick();
        if (n === version && !document.hidden && !document.querySelector("dialog[open]") &&
            (document.activeElement === document.body || actions.value?.contains(document.activeElement)))
          actions.value?.scrollIntoView?.({ block: "nearest" });
      }
    }
  }
}
function visibilityChanged() {
  clearTimeout(timer);
  if (!hidden() && !document.hidden && !busy.value) void run();
}
watch(hidden, visibilityChanged);
onMounted(() => {
  document.addEventListener("visibilitychange", visibilityChanged);
  visibilityChanged();
});
onUnmounted(() => {
  document.removeEventListener("visibilitychange", visibilityChanged);
  active = false;
  version++;
  clearTimeout(timer);
});
</script>
<template>
  <section v-if="job || message" class="checkout">
    <h3>{{ tr('完工后的工作树') }}<template v-if="job"> · {{ job.ticket }}</template></h3>
    <template v-if="job">
      <p class="target">
        {{ displayMessage(job.description) }}
      </p>
      <template v-if="job.phase === 'ready'">
        <label
          ><input
            type="checkbox"
            :checked="job.automatic"
            :disabled="busy && !job.automatic"
            @click.prevent="run(job.automatic ? 'disable' : 'enable')"
          />{{ tr('完成后自动删除工作树') }}</label
        >
        <p>{{ tr('仅限本次委托。删除工作树和 Git 登记，保留分支。') }}</p>
        <p>{{ tr('手动删除前会联网核对 Hub 和 GitHub。开启自动删除后，主窗口可见时每分钟核对一次。无法确认完工或合并时保留目录。') }}</p>
      </template>
      <p v-else-if="job.phase === 'removed'" role="status">{{ tr(' 已删除工作树和 Git 登记，分支已保留。 ') }}</p>
      <p v-else-if="job.phase === 'protected'">{{ tr(' 无法核实建树记录或目录受保护，已保留。 ') }}</p>
      <p v-else>{{ tr('删除中断或尚未核实。请检查目录与 Git 登记，不会自动重试。') }}</p>
    </template>
    <Feedback v-if="message" tone="warning" :title="displayMessage(message)" />
    <div ref="actions" class="actions">
      <button v-if="job?.phase === 'ready'" class="outline" :disabled="busy" @click="run('manual')">{{ tr('核对交付并删除…') }}</button>
      <button class="wu-link" :disabled="busy" @click="run()">{{ tr('刷新登记') }}</button>
      <span v-if="checking" role="status">{{ tr('正在核对…') }}</span>
    </div>
  </section>
</template>
<style scoped>
.checkout { margin-top: 12px; overflow-wrap: anywhere; }
h3 { margin: 0; font-size: 16px; }
p { margin: 6px 0; line-height: 1.55; color: #625a73; font-size: 14px; }
.target { white-space: pre-line; }
label { margin: 12px 0 6px; }
.actions { scroll-margin-bottom: 16px; display: flex; flex-wrap: wrap; align-items: center; gap: 8px; margin-top: 12px; }
</style>
