<script setup lang="ts">
import { computed, ref, watch, nextTick, onBeforeUnmount } from "vue";
import {
  CheckCheck,
  History,
  ChevronRight,
  Monitor,
  ShieldCheck,
} from "@lucide/vue";
import { invoke } from "@tauri-apps/api/core";
import { DeckButton as Btn, DeckDialog, DeckNotice } from "./design";
import { useInventory } from "./inventory";
import type { Proposal } from "./Proposal.vue";
import { useDiscovery, t, time, useRelativeTime } from "./discoveryState";

const props = defineProps<{ online: boolean; stale?: boolean }>();
const emit = defineEmits<{ pending: [boolean] }>();
const { state: s } = useDiscovery();
const inventory = useInventory();
import { entries, unreadable, type Row } from "./discoveryRequests";
const unavailable = computed(
  () => props.stale || inventory.stale || unreadable(inventory.state),
);
const rows = computed(() =>
  props.online && !unavailable.value ? entries(inventory.state) : [],
);
const selected = computed(
  () =>
    rows.value.find((r) => r.card.request === s.selectedRequest) ??
    rows.value[0],
);
const card = computed(() => selected.value?.card);
const ago = useRelativeTime();
const expired = ref(true);
watch(
  () => card.value?.preview?.expires,
  (expires, _, cleanup) => {
    const left = (expires ?? 0) * 1000 - Date.now();
    expired.value = !Number.isSafeInteger(left) || left <= 0;
    if (!expired.value) {
      const timer = window.setTimeout(
        () => (expired.value = true),
        Math.min(left, 2147483647),
      );
      cleanup(() => window.clearTimeout(timer));
    }
  },
  { immediate: true },
);
const retrying = ref(false);
async function retry() {
  if (retrying.value || waiting.value || !props.online) return;
  retrying.value = true;
  error.value = "";
  try {
    await inventory.refresh(true);
  } finally {
    retrying.value = false;
  }
}
const waiting = ref(false),
  error = ref(""),
  review = ref(""),
  details = ref(false),
  queue = ref<HTMLElement>(),
  history = ref<HTMLButtonElement>();
const invalid = () =>
  t(
    "请求或授权已变化，请刷新并重新核对。",
    "Request or approval changed. Refresh and review again.",
  );
const origin = (c: Proposal) =>
  "Hub" +
  (c.preview?.device ? " · " + t("设备 ", "Device ") + c.preview.device : "");
const tool = (c: Proposal) =>
  c.codex ? "Codex" : c.agy ? "Antigravity CLI" : c.dsh_api ? "DSH API" : "DSH";
const title = (c: Proposal) =>
  [
    c.ticket,
    c.phase === "change_review"
      ? t("核对文件修改", "Review file change")
      : c.text_task
        ? t("文本任务", "Text task")
        : t("验证请求", "Verification"),
    tool(c),
  ]
    .filter(Boolean)
    .join(" · ");
const change = (c: Proposal) => c.phase === "change_review";
const present = (value: unknown) =>
  typeof value === "string" && value.trim().length > 0;
const valid = (c: Proposal, at: number) =>
  !!(
    present(c.request) &&
    c.preview &&
    present(c.preview.proof) &&
    Number.isSafeInteger(c.preview.expires) &&
    c.preview.expires * 1000 > at
  );
function known(row: Row) {
  const c = row.card;
  if (
    typeof c.native !== "boolean" ||
    typeof c.codex !== "boolean" ||
    (c.codex && (c.agy || c.dsh_api)) ||
    (c.agy && c.dsh_api) ||
    !present(c.ticket) ||
    !present(c.project) ||
    !present(c.preview?.device) ||
    !present(c.preview?.version) ||
    !present(c.preview?.epoch)
  )
    return false;
  if (change(c))
    return !row.batch && c.codex && !c.native && !c.text_task && !c.prompt;
  if (!c.native && (c.agy || c.dsh_api)) return false;
  if (c.text_task || c.prompt)
    return !!(c.native && c.text_task && present(c.execution) && present(c.prompt));
  return true;
}
function headline(c: Proposal) {
  if (change(c)) return t("修改一处过滤条件", "Change one filter");
  if (c.native) return t("向模型发送一次任务", "Send one prompt to the model");
  if (c.codex)
    return t("向 Codex 发送一道编程题", "Send one exercise to Codex");
  return t("运行一次本机验证", "Run one local check");
}
function summary(c: Proposal) {
  if (change(c))
    return t("仅修改任务分支，不推送。", "Task branch only. No push.");
  if (c.native || c.codex)
    return t(
      "不授权修改文件，可能消耗额度。",
      "No file edits authorized. Usage may incur costs.",
    );
  return t(
    "使用临时目录，不改动项目文件。",
    "Temporary directory only. Project files stay intact.",
  );
}
function scope(c: Proposal) {
  if (change(c))
    return t(
      "仅修改 desktop/core/src/store.rs 中的过滤条件",
      "Only update the filter in desktop/core/src/store.rs",
    );
  if (c.native)
    return t(
      "用本机登录向模型发送一次任务，不授权修改文件",
      "Send one prompt using local credentials. No file edits authorized.",
    );
  return c.codex
    ? t(
        "向 Codex 发送一次固定的 Rust 编程题",
        "Send one fixed Rust exercise to Codex",
      )
    : t("临时目录内执行一次本机验证", "Verify once in a temporary directory");
}
function retain(c: Proposal) {
  if (change(c))
    return t(
      "只改任务分支，保留其余文件，不推送。",
      "Only the task branch changes. Other files are retained. No push.",
    );
  if (c.native || c.codex)
    return t(
      "工具可能拥有当前用户的文件和网络权限，可能消耗额度。写入需另行确认。",
      "The tool may have user-level file and network access and incur costs. Writes need separate approval.",
    );
  return t(
    "使用合成身份和本机模型，不改动项目文件。",
    "Uses a synthetic identity and local model. Project files stay unchanged.",
  );
}
function stamp(row?: Row) {
  if (!row) return "";
  const c = row.card;
  return JSON.stringify([
    row.batch,
    c.request,
    c.project,
    c.ticket,
    c.revision,
    c.execution,
    c.native,
    c.text_task,
    c.prompt,
    c.phase,
    c.codex,
    c.dsh_api,
    c.agy,
    c.preview,
  ]);
}
watch(
  rows,
  (list) => {
    emit("pending", list.length > 0);
    if (list.length) {
      s.queueSeen = true;
      if (!list.some((r) => r.card.request === s.selectedRequest))
        s.selectedRequest = list[0].card.request;
    }
  },
  { immediate: true },
);
// A late response from a previous connection must not affect a new queue.
let connection = 0;
onBeforeUnmount(() => { connection++; });
watch(
  () => props.online,
  (online) => {
    if (!online) {
      connection++;
      waiting.value = false;
      error.value = "";
      review.value = "";
      details.value = false;
      s.selectedRequest = "";
      s.queueSeen = false;
      s.decisions = [];
      if (s.remoteReceipt) {
        s.receipt = "";
        s.remoteReceipt = false;
      }
      if (s.panel === "requestHistory") s.panel = undefined;
    } else void inventory.refresh(true);
  },
);
const checked = computed(
  () =>
    !!card.value &&
    !expired.value &&
    valid(card.value, Date.now()) &&
    !inventory.state.paused,
);
watch([() => stamp(selected.value), checked], () => {
  if (
    review.value &&
    (!checked.value || review.value !== stamp(selected.value))
  ) {
    review.value = "";
    if (!waiting.value) error.value = invalid();
  }
  details.value = false;
});
async function decide(approved: boolean) {
  const row = selected.value,
    token = review.value;
  if (
    !token ||
    !row ||
    waiting.value ||
    document.hidden ||
    !checked.value ||
    token !== stamp(row) ||
    (approved && !known(row))
  )
    return;
  const c = row.card;
  const start = connection;
  error.value = "";
  waiting.value = true;
  const record = {
    id: c.request + ":" + c.phase,
    title: title(c),
    source: origin(c),
    project: c.project,
    approved,
  };
  try {
    const snapshot = await invoke<typeof inventory.state>("snapshot");
    if (
      start !== connection ||
      !props.online ||
      unavailable.value ||
      document.hidden ||
      !valid(c, Date.now()) ||
      review.value !== token ||
      snapshot.paused ||
      unreadable(snapshot) ||
      snapshot.sequence < inventory.state.sequence ||
      stamp(entries(snapshot).find((r) => r.card.request === c.request)) !==
        token
    )
      throw Error();
    const action = approved
      ? change(c)
        ? "apply_filter_change"
        : "approve_proposal"
      : "stop_proposal";
    const payload = { request: c.request, proof: c.preview!.proof };
    const ok = await invoke<boolean>(
      row.batch ? "batch_action" : action,
      row.batch ? { ...payload, action } : payload,
    );
    if (start !== connection) return;
    if (ok !== true || !props.online) throw Error();
    review.value = "";
    s.decisions = [record, ...s.decisions.filter((r) => r.id !== record.id)];
    s.receipt =
      (approved ? t("已允许一次", "Allowed once") : t("已拒绝", "Declined")) +
      " · " +
      record.title;
    s.remoteReceipt = true;
  } catch {
    if (start !== connection) return;
    review.value = "";
    error.value = invalid();
  } finally {
    if (start === connection) await refreshAfterDecision(start);
  }
}
async function refreshAfterDecision(start: number) {
  await inventory.refresh(true);
  if (start !== connection) return;
  waiting.value = false;
  await nextTick();
  if (start !== connection) return;
  const next = queue.value?.querySelector<HTMLElement>('[aria-pressed="true"]');
  (next ?? history.value)?.focus();
}
</script>
<template>
  <section
    v-if="online && (unavailable || rows.length || s.queueSeen || error)"
    class="paper hub"
  >
    <div class="hub-heading between">
      <h2 v-if="unavailable">
        {{ t("远端请求暂不可读", "Requests are unavailable") }}
      </h2>
      <h2 v-else-if="rows.length">
        {{ t("需要你处理", "Needs your attention") }}
        <span class="qty">{{ rows.length }}</span>
      </h2>
      <h2 v-else>
        <CheckCheck />{{ t("所有请求已处理", "All requests handled") }}
      </h2>
      <button ref="history" class="text" @click="s.panel = 'requestHistory'">
        <History />{{ t("处理记录", "Decision history")
        }}<span v-if="s.decisions.length">{{ s.decisions.length }}</span>
      </button>
    </div>
    <p v-if="error || unavailable" role="alert">
      {{ error }}
      <button class="text" :disabled="retrying || waiting" @click="retry">
        {{ t("重新获取", "Refresh") }}
      </button>
    </p>
    <div v-if="card && selected" class="queue">
      <div
        class="requests"
        role="group"
        :aria-label="t('待处理请求', 'Pending requests')"
        ref="queue"
      >
        <button
          v-for="r in rows"
          :key="r.card.request"
          :aria-pressed="r.card.request === card.request"
          :disabled="waiting"
          @click="
            s.selectedRequest = r.card.request;
            error = '';
          "
        >
          <strong :title="title(r.card)">{{ title(r.card) }}</strong>
          <small
            :title="
              r.card.project +
              ' · ' +
              time(r.card.activity?.at(-1)?.at_ms ?? undefined)
            "
          >
            <bdi>{{ r.card.project }}</bdi><span>
              · {{ ago(r.card.activity?.at(-1)?.at_ms ?? undefined) }}</span
            >
          </small>
        </button>
      </div>
      <div class="request">
        <h3>{{ headline(card) }}</h3>
        <p>{{ summary(card) }}</p>
        <div class="source">
          <Monitor /><bdi :title="origin(card)">{{ origin(card) }}</bdi
          ><span>·</span><bdi :title="card.project">{{ card.project }}</bdi>
        </div>
        <p v-if="!checked">{{ invalid() }}</p>
        <div class="flow">
          <Btn
            class="priority"
            kind="primary"
            :disabled="waiting || !checked"
            @click="review = stamp(selected)"
            ><ShieldCheck />{{ t("核对并决定", "Review and decide") }}</Btn
          >
          <Btn kind="quiet" @click="details = true"
            >{{ t("查看项目", "View project") }}<ChevronRight
          /></Btn>
        </div>
      </div>
      <DeckDialog
        v-if="details"
        drawer
        :title="t('项目详情', 'Project details')"
        @dismiss="details = false"
      >
        <div class="stack">
          <h3>{{ card.project }}</h3>
          <p>{{ origin(card) }}</p>
          <p>{{ card.ticket }} · v{{ card.revision }}</p>
          <code>{{ card.request }}</code>
          <p>{{ scope(card) }}</p>
          <p>{{ retain(card) }}</p>
        </div>
      </DeckDialog>
      <DeckDialog
        v-if="review"
        :title="t('核对并决定', 'Review and decide')"
        @dismiss="!waiting && (review = '')"
      >
        <div class="stack">
          <div>
            <h3>{{ title(card) }}</h3>
            <p>
              {{
                (card.text_task && !card.prompt?.trim()
                  ? t(
                      "任务内容不可用，无法核对。",
                      "Task text unavailable for review.",
                    )
                  : card.prompt) ||
                (change(card)
                  ? t(
                      "拒绝含空字符的过滤词。",
                      "Reject filters containing null characters.",
                    )
                  : card.native
                    ? t(
                        "发送一次 6 × 7 的算术题。",
                        "Send a 6 × 7 arithmetic question.",
                      )
                    : scope(card))
              }}
            </p>
            <p class="muted">
              {{ card.project }} · {{ origin(card) }} · {{ card.request }} ·
              {{ tool(card) }} {{ card.preview?.version }} ·
              {{ t("有效至", "Expires") }}
              {{ time((card.preview?.expires ?? 0) * 1000) }}
            </p>
          </div>
          <code>{{
            change(card)
              ? "codex/assistant-056-codex-turn · desktop/core/src/store.rs"
              : t(
                  "不指定项目文件路径，不授权写入",
                  "No project file path or write authorization",
                )
          }}</code>
          <div>
            <h3>{{ t("仅这一次", "This time only") }}</h3>
            <p>{{ scope(card) }}。{{ retain(card) }}</p>
          </div>
          <p v-if="card.dsh_api">
            {{
              t(
                "仅本次向 DSH 传入本机 DEEPSEEK_API_KEY，使用 api.deepseek.com。Hub 不接收密钥。",
                "DSH receives the local DEEPSEEK_API_KEY once for api.deepseek.com. Hub does not receive the key.",
              )
            }}
          </p>
          <div>
            <h3>{{ t("结果去向", "Results") }}</h3>
            <p>
              {{
                card.native
                  ? t(
                      "完整答案按当前 Windows 用户加密保存在本机，Hub 只接收状态。",
                      "The answer is encrypted for this Windows user. Hub receives status only.",
                    )
                  : t(
                      "结果留在本机，Hub 仅接收执行状态与回执。",
                      "Results stay local. Hub receives only status and receipts.",
                    )
              }}
            </p>
          </div>
          <DeckNotice v-if="!known(selected)">{{
            t(
              "范围或结果去向未核实，不能允许。",
              "Scope or recipient is unverified. Approval is blocked.",
            )
          }}</DeckNotice>
        </div>
        <template #actions>
          <Btn data-initial :disabled="waiting" @click="review = ''">{{
            t("稍后处理", "Later")
          }}</Btn>
          <Btn kind="danger" :disabled="waiting" @click="decide(false)">{{
            t("拒绝", "Decline")
          }}</Btn>
          <Btn
            kind="primary"
            :busy="waiting"
            :disabled="!checked || !known(selected)"
            @click="decide(true)"
            >{{ t("仅允许本次", "Allow once") }}</Btn
          >
        </template>
      </DeckDialog>
    </div>
  </section>
</template>
<style scoped>
.requests small {
  display: flex;
  gap: 4px;
}
.requests small bdi {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
}
.requests small span {
  flex: none;
}

.requests strong,
.requests small,
.source bdi {
  min-width: 0;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.requests {
  min-width: 0;
  max-height: 300px;
  overflow: auto;
}
.requests button {
  flex-shrink: 0;
  grid-template-columns: minmax(0, 1fr);
}
.source {
  flex-wrap: nowrap;
}
.source svg {
  flex-shrink: 0;
}
.source bdi {
  max-width: 48%;
}
.request .flow {
  flex-wrap: wrap;
}

.requests button,
.request,
.stack {
  overflow-wrap: anywhere;
  min-width: 0;
}
.stack p {
  white-space: pre-wrap;
}
</style>
