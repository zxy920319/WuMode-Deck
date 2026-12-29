<script setup lang="ts">
import { tr, displayMessage, language } from "./messages";
import { computed, ref, onBeforeUnmount } from "vue";
import { invoke } from "@tauri-apps/api/core";
import LocalSource from "./LocalSource.vue";
const once = ref(""), expanded = ref(false);
const ready = ref(false);
const labels = {
  evidence: "原文依据",
  issues: "问题",
  impact: "影响",
  suggestions: "建议",
  unverified: "尚未验证",
};
type Review = {
  review: string;
  version: string;
  model: string;
  at: number;
  report: Record<keyof typeof labels, string[]>;
};
const input = ref(""),
  items = ref<Review[]>([]),
  busy = ref(false),
  error = ref("");
const t = (zh: string, en: string) => language() === "en-US" ? en : zh;
const example = '{"reviewId":"demo_1","version":"v1","snapshot":{"Ticket":{"Title":"Preview export","Definition":{"Description":"Show a preview","Acceptance":[{"ID":"AC1","Text":"Preview opens","Required":true}]}}}}';
const inputHint = computed(() => {
  if (!input.value.trim()) return "";
  try {
    const job = JSON.parse(input.value);
    const ticket = job?.snapshot?.Ticket;
    const validID = (v: unknown) => typeof v === "string" && /^[a-zA-Z0-9_-]{1,100}$/.test(v);
    const missing = [
      !validID(job?.reviewId) && "reviewId",
      !validID(job?.version) && "version",
      !ticket && "snapshot.Ticket",
      ticket && !ticket.Title?.trim() && "Ticket.Title",
      ticket && typeof ticket.Definition?.Description !== "string" && "Definition.Description",
      ticket && !(Array.isArray(ticket.Definition?.Acceptance) && ticket.Definition.Acceptance.length) && "Definition.Acceptance",
    ].filter(Boolean);
    return missing.length ? t("请核对字段", "Check fields") + " · " + missing.join(", ") : "";
  } catch {
    return t("请检查 JSON 格式及标题类型。", "Check JSON syntax and title type.");
  }
});
function setupModel() {
  const panel = document.querySelector<HTMLDetailsElement>("[data-review-settings]");
  if (!panel) return;
  panel.open = true;
  panel.querySelector("summary")?.focus();
  panel.scrollIntoView?.({ block: "nearest" });
}
let generation = 0,
  opened = false;
function stop() {
  once.value = "";
  generation++;
  input.value = "";
  items.value = [];
  error.value = "";
  busy.value = false;
  if (opened) void Promise.resolve(invoke("close_explanation")).catch(() => {});
  opened = false;
}
async function run(history = false) {
  if (busy.value || (!history && (!ready.value || !input.value.trim() || inputHint.value))) return;
  opened = true;
  busy.value = true;
  items.value = [];
  error.value = "";
  const current = ++generation;
  try {
    const result = await invoke<Review[]>("ticket_review", {
      input: history ? null : input.value,
      ...(!history && once.value ? {choice:once.value} : {}),
    });
    if (current === generation) {
      items.value = result;
      input.value = "";
      if (!result.length) error.value = "暂无已保存的报告";
    }
  } catch (e) {
    if (current === generation) error.value = String(e);
  } finally {
    if (current === generation) {
      busy.value = false;
      if (!history) once.value = "";
    }
  }
}
function hide() {
  if (document.hidden) {
    ready.value = false;
    stop();
  }
  else if (expanded.value) reload.value++;
}
const reload = ref(0);
function toggle(e: Event) {
  expanded.value = (e.currentTarget as HTMLDetailsElement).open;
  if (!expanded.value) {
    ready.value = false;
    stop();
  }
}
document.addEventListener("visibilitychange", hide);
onBeforeUnmount(() => {
  document.removeEventListener("visibilitychange", hide);
  stop();
});
</script>
<template>
  <details
    data-ticket-review data-ux="ticket-review"
    @toggle="toggle"
  >
    <summary>{{ tr('本机工单审核') }}</summary>
    <p>{{ tr(' 粘贴含 reviewId、version 和 snapshot.Ticket 的审核任务。开始审核时只发送标题、说明、范围和验收条件。结果保存在本机。 ') }}</p>
    <LocalSource v-if="expanded" :key="reload" purpose="review" v-model="once" :busy="busy" @ready="ready = $event" />
    <details>
      <summary>{{ t("查看脱敏 JSON 示例","View redacted JSON example") }}</summary>
      <code>{{ example }}</code>
    </details>
    <button v-if="!ready" type="button" class="wu-link" @click="setupModel">{{ tr('本机审核模型设置') }} →</button>
    <textarea
      v-model="input"
      :disabled="busy"
      :aria-label="tr('审核任务 JSON')"
      maxlength="65536"
      spellcheck="false"
    />
    <p v-if="inputHint" role="status">{{ inputHint }}</p>
    <p>{{ t("仅点击开始审核才向上方模型发送。清空将丢弃本次输入并停止接收本次结果，已保存报告不受影响。","Only Start review submits data to the selected model. Clear removes this input and stops listening for this result. Saved reports are unchanged.") }}</p>
    <div class="tools">
      <button data-review :disabled="busy || !input.trim() || !ready || !!inputHint" @click="run()">{{ tr(' 开始审核 ') }}</button>
      <button data-review-history :disabled="busy" @click="run(true)">{{ tr(' 读取本机历史 ') }}</button>
      <button data-stop-review @click="stop()">{{ tr('清空并停止接收') }}</button>
    </div>
    <p role="status">{{ displayMessage(error) || (busy ? tr('正在核对…') : "") }}</p>
    <article v-for="r in items" :key="r.review">
      <h3>{{ r.review }} · {{ r.model }}</h3>
      <p>{{ tr(' 版本 {0} · {1} · 仅本机保存 · 未提交 Hub ', r.version, new Date(r.at * 1000).toLocaleString(language())) }}</p>
      <template v-for="(label, key) in labels" :key="key"
        ><b>{{ displayMessage(label) }}</b>
        <ul>
          <li v-for="(v, i) in r.report[key]" :key="i">{{ v }}</li>
          <li v-if="!r.report[key].length">{{ tr('无') }}</li>
        </ul></template
      >
    </article>
  </details>
</template>
<style scoped>
details {
  padding: 10px 0;
  overflow-wrap: anywhere;
}
summary {
  cursor: pointer;
  color: #543794;
  font-weight: 600;
}
textarea {
  width: 100%;
  min-height: 110px;
}
</style>
