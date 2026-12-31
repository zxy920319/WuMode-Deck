<script setup lang="ts">
import RelatedFeatures from "./RelatedFeatures.vue";
import { tr, displayMessage, language } from "./messages";
import { computed, ref, onBeforeUnmount, watch, nextTick } from "vue";
import { invoke } from "@tauri-apps/api/core";
import LocalSource from "./LocalSource.vue";
const once = ref(""),
  expanded = ref(false);
const ready = ref(false);
const draft = ref<{ input: string; choice: string; target: string }>();
const confirmButton = ref<HTMLButtonElement>();
const startButton = ref<HTMLButtonElement>();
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
const t = (zh: string, en: string) => (language() === "en-US" ? en : zh);
const example =
  '{"reviewId":"demo_1","version":"v1","snapshot":{"Ticket":{"Title":"Preview export","Definition":{"Description":"Show a preview","Acceptance":[{"id":"AC1","text":"Preview opens","required":true}]}}}}';
const inputHint = computed(() => {
  if (!input.value.trim()) return "";
  try {
    const job = JSON.parse(input.value);
    const ticket = job?.snapshot?.Ticket;
    const validID = (v: unknown) =>
      typeof v === "string" && /^[a-zA-Z0-9_-]{1,100}$/.test(v);
    const missing = [
      !validID(job?.reviewId) && "reviewId",
      !validID(job?.version) && "version",
      !ticket && "snapshot.Ticket",
      ticket && !ticket.Title?.trim() && "Ticket.Title",
      ticket &&
        typeof ticket.Definition?.Description !== "string" &&
        "Definition.Description",
      ticket &&
        !(
          Array.isArray(ticket.Definition?.Acceptance) &&
          ticket.Definition.Acceptance.length
        ) &&
        "Definition.Acceptance",
    ].filter(Boolean);
    return missing.length
      ? t("请核对字段", "Check fields") + " · " + missing.join(", ")
      : "";
  } catch {
    return t(
      "请检查 JSON 格式及标题类型。",
      "Check JSON syntax and title type.",
    );
  }
});
// Resolve the displayed destination without sending ticket content.
async function destination(choice: string) {
  const sources = await invoke<{
    config: { name: string; endpoint: { port: number; protocol: string } };
    models: { id: string; name: string }[];
  } | null>("local_analysis_sources", { purpose: "review", refresh: !!choice });
  const endpoint = sources?.config?.endpoint;
  const model = choice
    ? sources?.models?.find((m) => m.id === choice)?.name
    : sources?.config?.name;
  if (
    !endpoint ||
    !Number.isInteger(endpoint.port) ||
    endpoint.port < 1 ||
    endpoint.port > 65535 ||
    !model
  )
    throw Error();
  return [model, endpoint.protocol, "127.0.0.1:" + endpoint.port]
    .filter(Boolean)
    .join(" · ");
}
watch(
  [input, once, ready],
  () => {
    draft.value = undefined;
  },
  { flush: "sync" },
);
async function prepare() {
  if (
    !expanded.value ||
    !ready.value ||
    document.hidden ||
    busy.value ||
    draft.value ||
    !input.value.trim() ||
    inputHint.value
  )
    return;
  const current = ++generation,
    raw = input.value,
    choice = once.value;
  busy.value = true;
  error.value = "";
  try {
    const target = await destination(choice);
    if (
      current === generation &&
      ready.value &&
      expanded.value &&
      !document.hidden &&
      raw === input.value &&
      choice === once.value
    ) {
      draft.value = { input: raw, choice, target };
      await nextTick();
      confirmButton.value?.focus();
    }
  } catch {
    if (current === generation) {
      ready.value = false;
      error.value = t(
        "审核目标不可用，请重新读取模型设置。",
        "Review destination unavailable. Reload model settings.",
      );
    }
  } finally {
    if (current === generation) busy.value = false;
  }
}
function cancel() {
  draft.value = undefined;
  once.value = "";
  nextTick(() => startButton.value?.focus());
}
function back() {
  cancel();
  window.dispatchEvent(new CustomEvent("deck-go", { detail: "tasks" }));
}
function setupModel() {
  const panel = document.querySelector<HTMLDetailsElement>(
    "[data-review-settings]",
  );
  if (!panel) return;
  panel.open = true;
  panel.querySelector("summary")?.focus();
  panel.scrollIntoView?.({ block: "nearest" });
}
let generation = 0,
  opened = false;
function stop() {
  draft.value = undefined;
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
  const approval = draft.value;
  if (
    busy.value ||
    document.hidden ||
    !expanded.value ||
    (!history &&
      (!approval ||
        !ready.value ||
        input.value !== approval.input ||
        once.value !== approval.choice ||
        inputHint.value))
  )
    return;
  draft.value = undefined;
  busy.value = true;
  items.value = [];
  error.value = "";
  const current = ++generation;
  try {
    if (!history && approval) {
      let currentTarget = "";
      try {
        currentTarget = await destination(approval.choice);
      } catch {
        /* Treat unreadable permissions as revoked. */
      }
      if (current !== generation || document.hidden || !expanded.value) return;
      if (
        !ready.value ||
        currentTarget !== approval.target ||
        input.value !== approval.input ||
        once.value !== approval.choice
      ) {
        ready.value = false;
        error.value = t(
          "审核目标或权限已变化，请重新读取设置，未发送数据。",
          "Target or permissions changed. Reload settings. Nothing was sent.",
        );
        return;
      }
    }
    opened = true;
    const result = await invoke<Review[]>("ticket_review", {
      input: history ? null : input.value,
      ...(!history && once.value ? { choice: once.value } : {}),
    });
    if (current === generation) {
      if (!Array.isArray(result)) throw Error();
      items.value = result;
      if (!history && result.length) input.value = "";
      if (!result.length)
        error.value = history
          ? "暂无已保存的报告"
          : t(
              "未收到审核结果，已保留输入。",
              "No review result. Input retained.",
            );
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
  } else if (expanded.value) reload.value++;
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
  <details data-ticket-review data-ux="ticket-review" @toggle="toggle">
    <summary>{{ tr("本机工单审核") }}</summary>
    <p>
      {{
        tr(
          " 粘贴含 reviewId、version 和 snapshot.Ticket 的审核任务。开始审核时只发送标题、说明、范围和验收条件。结果保存在本机。 ",
        )
      }}
    </p>
    <details data-review-source>
      <summary>{{ t("在哪里取得审核快照？","Where do I get a review snapshot?") }}</summary>
      <p>{{ t("回到发起审核的工单，打开对应版本的审核任务。如果来源提供 JSON 复制或导出，取出同一任务的 reviewId、version 和 snapshot.Ticket。普通工单链接或截图不能代替快照。","Open the matching review task in the source ticket. If JSON copy or export is available, take reviewId, version and snapshot.Ticket from that same task. Links and screenshots do not contain this snapshot.") }}</p>
      <p>{{ t("没有结构化导出时，请向发起方索取这份 JSON。请勿粘贴密钥、私有评论或附件。下方示例只说明格式。","If export is unavailable, request the JSON from the requester. Omit keys, private comments and attachments. The example only shows the format.") }}</p>
    </details>
    <LocalSource
      v-if="expanded"
      :key="reload"
      purpose="review"
      v-model="once"
      :busy="busy"
      @ready="ready = $event"
    />
    <details>
      <summary>
        {{ t("查看脱敏 JSON 示例", "View redacted JSON example") }}
      </summary>
      <code>{{ example }}</code>
    </details>
    <button v-if="!ready" type="button" class="wu-link" @click="setupModel">
      {{ tr("本机审核模型设置") }} →
    </button>
    <textarea
      v-model="input"
      :disabled="busy"
      :aria-label="tr('审核任务 JSON')"
      maxlength="65536"
      spellcheck="false"
    />
    <p v-if="inputHint" role="status">{{ inputHint }}</p>
    <p v-if="inputHint.includes('version')" data-version-help>{{t("在最外层与 reviewId 并列填写来源的 version，保留其余字段。用双引号包住 1 至 100 个英文字母、数字、下划线或连字符，不要套用示例版本。","Keep other fields and enter the source version alongside reviewId. Use a quoted string of 1–100 letters, digits, underscores or hyphens. Do not copy the example version.")}}</p>
    <p>
      {{
        t(
          "输入来自粘贴的工单 JSON。先核对目标，仅确认发送后才提交给模型。清空将停止接收并丢弃输入，保留已保存报告。",
          "Source: pasted ticket JSON. Review the destination, then confirm to send. Clear discards the input and stops listening. Saved reports are retained.",
        )
      }}
    </p>
    <section
      v-if="draft"
      class="review-confirm"
      @keydown.esc.prevent.stop="cancel"
    >
      <strong
        >{{ t("仅本次发送至", "Send once to") }} {{ draft.target }}</strong
      >
      <p>
        {{
          t(
            "发送标题、说明、范围、范围外事项和验收条件。回环服务可能转发给其他提供商。本机保存结果，不提交 Hub。",
            "Sends the title, description, scope, exclusions and acceptance criteria. The loopback service may forward content. Results are saved locally, not submitted to Hub.",
          )
        }}
      </p>
      <button
        ref="confirmButton"
        type="button"
        data-review-cancel
        @click="cancel"
      >
        {{ t("取消", "Cancel") }}
      </button>
      <button type="button" data-review-confirm @click="run()">
        {{ t("确认发送", "Confirm and send") }}
      </button>
    </section>
    <div class="tools">
      <button
        ref="startButton"
        data-review
        :disabled="busy || !!draft || !input.trim() || !ready || !!inputHint"
        @click="prepare"
      >
        {{ tr(" 开始审核 ") }}
      </button>
      <button
        data-review-history
        :disabled="busy || !!draft"
        @click="run(true)"
      >
        {{ tr(" 读取本机历史 ") }}
      </button>
      <button data-stop-review @click="stop()">
        {{ tr("清空并停止接收") }}
      </button>
    </div>
    <button class="wu-link" v-if="error" @click="back">
      {{ t("返回本机任务", "Return to local tasks") }}
    </button>
    <p role="status">
      {{ displayMessage(error) || (busy ? tr("正在核对…") : "") }}
    </p>
    <article v-for="r in items" :key="r.review">
      <h3>{{ r.review }} · {{ r.model }}</h3>
      <p>
        {{
          tr(
            " 版本 {0} · {1} · 仅本机保存 · 未提交 Hub ",
            r.version,
            new Date(r.at * 1000).toLocaleString(language()),
          )
        }}
      </p>
      <template v-for="(label, key) in labels" :key="key"
        ><b>{{ displayMessage(label) }}</b>
        <ul>
          <li v-for="(v, i) in r.report[key]" :key="i">{{ v }}</li>
          <li v-if="!r.report[key].length">{{ tr("无") }}</li>
        </ul></template
      >
    </article>
    <RelatedFeatures page="reviewTicket" />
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
.review-confirm {
  padding: 14px;
  border: 1px solid var(--wu-divider);
  border-radius: 8px;
  overflow-wrap: anywhere;
}
textarea {
  width: 100%;
  min-height: 110px;
}
</style>
